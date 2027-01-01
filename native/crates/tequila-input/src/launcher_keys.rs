//! The launcher's keys (`truekeys.ini` in the game's folder) at work: which of them count now, and how the game gets what they ask for.
//!
//! With the file every key does here what it does in the launcher's other renderer. `bindings.ini` then only says how the mouse feels. An action
//! is done only while the game itself has it active, so a key with an action on foot and one in a car does the one of the two that there is.
//! It gets to the game in one of three ways. If the pad's button for it does nothing else that has a key of its own, that button is pressed;
//! otherwise the action is worked by a source of its own ([`crate::native_actions`]), and where it has none it is held by its name
//! ([`crate::hold`]). A controller goes its own way beside all this.
//!
//! Without the file, or with `LARP_TRUEKEYS=0`, nothing here counts and `bindings.ini` is as it was.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant, SystemTime};

use crate::native_actions::{self, Active, Slots, TriggerContext, joaat};
use crate::pad::{LEFT_STICK, PadState, RIGHT_STICK};
use crate::truekeys_map::{LT, Map, Now, Place, Player, RT, Wants};
use crate::vehicle::Seat;

fn lock<T>(of: &Mutex<T>) -> MutexGuard<'_, T> {
    of.lock().unwrap_or_else(PoisonError::into_inner)
}

static MAP: RwLock<Option<Arc<Map>>> = RwLock::new(None);
/// Counts the maps, so that what is made from one can be kept until the next.
static TURN: AtomicU64 = AtomicU64::new(0);

fn path() -> Option<PathBuf> {
    if std::env::var_os("HUATWENI_ROOT").is_none() || std::env::var("LARP_TRUEKEYS").as_deref() == Ok("0") {
        return None;
    }
    std::env::var_os("LARP_GAME_DIR").map(|dir| PathBuf::from(dir).join("truekeys.ini"))
}

/// The four ways in the game's own menus: the phone's, a tuning shop's. With a source of ours beside the pad's button such a menu can take only a
/// long press of either (left and right on the phone, up and down in a tuning shop), and that of the pad as well. These stay as they are and go
/// by the pad's button.
const SIDES: [u32; 20] = [
    // The map's filter column also reads the physical D-pad. A second source can mask the initial press.
    joaat("INPUT_MAP_MENU_LEFT"), joaat("INPUT_MAP_MENU_RIGHT"), joaat("INPUT_MAP_MENU_UP"), joaat("INPUT_MAP_MENU_DOWN"),
    joaat("INPUT_FRONTEND_MAP_NAV_LEFT"), joaat("INPUT_FRONTEND_MAP_NAV_RIGHT"), joaat("INPUT_FRONTEND_MAP_NAV_UP"), joaat("INPUT_FRONTEND_MAP_NAV_DOWN"),
    joaat("INPUT_FRONTEND_LEFT"), joaat("INPUT_FRONTEND_RIGHT"), joaat("INPUT_FRONTEND_UP"), joaat("INPUT_FRONTEND_DOWN"),
    joaat("INPUT_GAME_MENU_LEFT"), joaat("INPUT_GAME_MENU_RIGHT"), joaat("INPUT_GAME_MENU_LEFT_ALT"), joaat("INPUT_GAME_MENU_RIGHT_ALT"),
    joaat("INPUT_GAME_MENU_UP"), joaat("INPUT_GAME_MENU_DOWN"), joaat("INPUT_GAME_MENU_UP_ALT"), joaat("INPUT_GAME_MENU_DOWN_ALT"),
];

// These controls are sampled as physical button edges or analog values. A
// parallel keyboard source can remain at zero while the pad is pressed.
const NATIVE_BUTTONS: &[u32] = &[
    joaat("INPUT_GAME_MENU_ACCEPT"), joaat("INPUT_MAP_MENU_ACCEPT"), joaat("INPUT_FRONTEND_ACCEPT"),
    joaat("INPUT_SCRIPT_RDOWN"), joaat("INPUT_SCRIPT_LT"), joaat("INPUT_SCRIPT_RT"),
    joaat("INPUT_POI_CARD_CONTEXTUAL"), joaat("INPUT_POI_CARD_SWAP"), joaat("INPUT_MAP_POI"),
    joaat("INPUT_MINIGAME_LEFT_ACTION"), joaat("INPUT_MINIGAME_RIGHT_ACTION"),
];

/// Asks for a source of its own for every action of the file that can have one.
fn want(map: &Map) {
    native_actions::want(map.kinds.iter().filter(|(action, kind)| kind.axis.is_none() && !SIDES.contains(action) && !NATIVE_BUTTONS.contains(action)).map(|(action, _)| *action));
}

fn take(text: &str) -> bool {
    let map = Map::read(text);
    if map.is_empty() {
        tracing::warn!("launcher keys: truekeys.ini has no keys");
        return false;
    }
    tracing::info!(actions = map.actions(), not_understood = map.wrong.len(), "launcher keys: truekeys.ini rules the keyboard and the mouse");
    for word in map.wrong.iter().take(20) {
        tracing::warn!(%word, "launcher keys: not understood");
    }
    want(&map);
    *MAP.write().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(map));
    TURN.fetch_add(1, Relaxed);
    true
}

/// Reads the file the first time anybody asks, and again whenever it was changed.
fn begin() {
    static BEGUN: OnceLock<()> = OnceLock::new();
    BEGUN.get_or_init(|| {
        let Some(path) = path() else { return };
        let written = |path: &PathBuf| std::fs::metadata(path).and_then(|about| about.modified()).ok();
        let mut before: Option<SystemTime> = written(&path);
        match larp_core::text::read(&path) {
            Ok(text) => drop(take(&text)),
            Err(why) => tracing::warn!(%why, "launcher keys: no truekeys.ini, bindings.ini counts"),
        }
        // (Only looked at, never written.)
        let watch = std::thread::Builder::new().name("input: truekeys.ini".into()).spawn(move || {
            loop {
                std::thread::sleep(Duration::from_secs(1));
                let now = written(&path);
                if now.is_none() || now == before {
                    continue;
                }
                match larp_core::text::read(&path) {
                    Ok(text) if take(&text) => {
                        before = now;
                        crate::mnk::launcher_changed();
                    }
                    _ => {}
                }
            }
        });
        if let Err(why) = watch {
            tracing::warn!(%why, "launcher keys: a change counts from the next start");
        }
    });
}

pub(crate) fn map() -> Option<Arc<Map>> {
    begin();
    MAP.read().unwrap_or_else(PoisonError::into_inner).clone()
}

/// The launcher's private shortcuts give way to the player's own controls.
pub fn launcher_hotkey(stock: u8) -> Option<u8> {
    let Some(map) = map() else { return Some(stock) };
    shortcut(&map, stock)
}

fn shortcut(map: &Map, stock: u8) -> Option<u8> {
    let vk = map.shortcuts.get(&stock).copied().unwrap_or(stock);
    (vk != 0 && !map.uses_key(vk) && map.pressure_key != Some(vk)).then_some(vk)
}

#[test]
fn shortcuts_yield_to_game_actions_and_allow_off() {
    let map = Map::read("[options]\nfirst_person_key=F2\ncursor_key=off\n[native]\nF3=JUMP\n");
    assert_eq!(shortcut(&map, 0x72), None);
    assert_eq!(shortcut(&map, 0x75), None);
    assert_eq!(shortcut(&map, 0x76), Some(0x71));
    assert_eq!(shortcut(&map, 0x77), Some(0x77));
}

pub(crate) fn name(action: u32) -> String {
    map().map(|map| map.name(action).to_owned()).unwrap_or_default()
}

pub(crate) fn turn() -> u64 {
    TURN.load(Relaxed)
}

/// Whether the launcher's file rules the keys.
pub fn truekeys_active() -> bool {
    map().is_some()
}

/// The key for `action` in a section of the file ("foot", "aim", "car", "heli", "menu" ...): the action's name without `INPUT_`, or
/// `weapon:3`. A key that only stands for another one is followed to the one on the keyboard.
pub fn truekeys_key(section: &str, action: &str) -> Option<u8> {
    map()?.key_of(section, action)
}

/// Every key of [`truekeys_key`]'s for that action, the one to show first.
pub fn truekeys_keys(section: &str, action: &str) -> Vec<u8> {
    map().map(|map| map.keys_of(section, action)).unwrap_or_default()
}

static SPEED: AtomicU32 = AtomicU32::new(1f32.to_bits());

/// What the launcher sends of its other choices for the mouse and the keys. They count only where its file does not rule.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Sent {
    /// Of the speed that `bindings.ini` has.
    speed: Option<f32>,
    aim: Option<f32>,
    pub invert_y: Option<bool>,
    pub keyboard_driving: Option<bool>,
    pub auto_center: Option<crate::vehicle::AutoCenterMode>,
    pub walk: Option<String>,
    pub walk_scale: Option<f32>,
    /// With empty hands a left click hits.
    pub fists: bool,
}

impl Sent {
    fn of(var: impl Fn(&str) -> Option<String>) -> Self {
        let number = |name: &str, from: f32, to: f32| var(name)?.trim().parse::<f32>().ok().filter(|n| (from..=to).contains(n));
        let on = |name: &str| match var(name)?.trim().to_ascii_lowercase().as_str() {
            "1" | "on" | "true" | "yes" => Some(true),
            "0" | "off" | "false" | "no" => Some(false),
            _ => None,
        };
        Self {
            speed: number("LARP_MOUSE_SENS", 0.01, 100.0),
            aim: number("LARP_ADS_SENS", 0.01, 100.0),
            invert_y: on("LARP_MOUSE_INVERT_Y"),
            keyboard_driving: on("LARP_KEYBOARD_DRIVING"),
            auto_center: var("LARP_VEHICLE_AUTO_CENTER").and_then(|mode| crate::vehicle::AutoCenterMode::parse(&mode)),
            walk: var("LARP_WALK_KEY").filter(|keys| !keys.trim().is_empty()),
            walk_scale: number("LARP_WALK_SCALE", 0.05, 1.0),
            fists: on("LARP_LMB_MELEE") == Some(true),
        }
    }
}

/// [`Sent`] of this start; `None` where the file rules.
pub(crate) fn sent() -> Option<&'static Sent> {
    static SENT: OnceLock<Sent> = OnceLock::new();
    map().is_none().then(|| {
        SENT.get_or_init(|| if std::env::var_os("HUATWENI_ROOT").is_some() { Sent::of(|name| std::env::var(name).ok()) } else { Sent::default() })
    })
}

/// How fast the mouse turns the view, by what the player does.
pub(crate) fn update(aim: bool, vehicle: bool) {
    let mouse = match (map(), sent()) {
        (Some(map), _) => map.mouse,
        (None, Some(sent)) => crate::truekeys_map::Mouse { speed: sent.speed, aim: sent.aim.filter(|_| !vehicle), ..Default::default() },
        (None, None) => Default::default(),
    };
    let speed = mouse.speed.unwrap_or(1.0) * if aim { mouse.aim.unwrap_or(1.0) } else { 1.0 }
        * if vehicle { mouse.vehicle.unwrap_or(1.0) } else { 1.0 };
    SPEED.store(speed.to_bits(), Relaxed);
}

pub(crate) fn speed() -> f32 {
    f32::from_bits(SPEED.load(Relaxed))
}

/// Up and down against left and right.
pub(crate) fn vertical() -> f32 {
    static KEPT: Mutex<(u64, f32)> = Mutex::new((u64::MAX, 1.0));
    let mut kept = lock(&KEPT);
    if kept.0 != turn() {
        *kept = (turn(), map().and_then(|map| map.mouse.vertical).unwrap_or(1.0));
    }
    kept.1
}

/// The sections of the file for where the player sits. `kind`: the vehicle's.
pub(crate) fn place(seat: Seat, kind: Option<u32>) -> Place {
    match (seat, kind) {
        (Seat::None, _) => Place::Foot,
        (Seat::Passenger, _) => Place::Passenger,
        (Seat::BoatDriver, _) => Place::Boat,
        (Seat::AircraftPilot, Some(1)) => Place::Plane,
        (Seat::AircraftPilot, _) => Place::Heli,
        (Seat::Driver, Some(7)) => Place::Motorbike,
        (Seat::Driver, Some(8)) => Place::Bicycle,
        (Seat::Driver, _) => Place::Car,
    }
}

/// How an action gets to the game while its key is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    /// A source of its own ([`native_actions::want`]).
    Slot(usize),
    Buttons(u32),
    Name,
}

/// What the launcher's keys do in a frame.
#[derive(Debug, Default)]
pub(crate) struct Done {
    pub buttons: u32,
    pub left_stick: [f32; 2],
    pub right_stick: [f32; 2],
    /// How far the left stick goes for the walking keys, with the walk key down.
    pub walk: Option<f32>,
    /// The mouse's buttons that a layer has.
    pub quiet: Vec<u8>,
    pub meter: bool,
    pub cue: bool,
    pub pressure: [Option<f32>; 2],
    pub nitrous: bool,
    /// The next or the previous weapon, for [`crate::weapon`].
    pub weapon: Option<u8>,
}

#[derive(Default)]
struct Hand {
    meter: crate::pressure::Meter,
    sets: Sets,
    digital_pair: bool,
    phone: (u64, bool),
    camera_down: crate::keys::Keys,
    camera_exit: Option<(u8, u64)>,
    in_camera: bool,
    camera_release: crate::keys::Keys,
    player: Player,
    ways: HashMap<u32, Way>,
    /// What was told of in the log ([`tell`]).
    told: std::collections::HashSet<(u8, u32)>,
    /// Whether the next and the previous weapon were wanted a moment ago (one weapon a notch).
    cycled: [bool; 2],
}

/// What [`crate::weapon`] knows as the next weapon; the previous one is after it.
const NEXT_WEAPON: u8 = 10;

/// `LARP_KEYS_LOG=1`: every press is told with what it does; else each key's first of an action.
pub(crate) fn tell_all() -> bool {
    static ALL: OnceLock<bool> = OnceLock::new();
    *ALL.get_or_init(|| std::env::var("LARP_KEYS_LOG").as_deref() == Ok("1"))
}

static SETS_NOTE: AtomicBool = AtomicBool::new(false);

/// Taken by the panel thread: a set in the gym was let go of too early.
pub fn sets_note() -> Option<&'static str> {
    SETS_NOTE.swap(false, Relaxed).then_some("Hold both mouse buttons until the move is done")
}

/// Both mouse buttons in a workout. Let go of early they end the move, and nothing on the screen says so.
#[derive(Default)]
struct Sets {
    since: Option<u64>,
    told: bool,
}

impl Sets {
    /// Whether the player let go too early, told once.
    fn short(&mut self, now: u64, workout: bool, both: bool) -> bool {
        if !workout {
            self.since = None;
            return false;
        }
        if both {
            self.since.get_or_insert(now);
            return false;
        }
        let early = self.since.take().is_some_and(|since| now.saturating_sub(since) < 1_500);
        early && !std::mem::replace(&mut self.told, true)
    }
}

static HAND: Mutex<Option<Hand>> = Mutex::new(None);

/// Forgets which keys are down and what they do: the window lost the player.
pub(crate) fn reset_hand() {
    *lock(&HAND) = None;
    crate::pressure::hide();
}

/// Where the player's keys were asked last.
#[derive(Clone, Debug, Default)]
struct Asked {
    menu: bool,
    place: Place,
    front: Vec<&'static str>,
}

static ASKED: Mutex<Option<Asked>> = Mutex::new(None);

/// The key that does this action of the game's now. `None`: the file has none for it here, or it does not rule.
pub(crate) fn key_for_action(action: u32) -> Option<u8> {
    let map = map()?;
    let asked = lock(&ASKED).clone()?;
    key_in(&map, &asked, action)
}

fn key_in(map: &Map, asked: &Asked, action: u32) -> Option<u8> {
    map.kinds.get(&action).filter(|kind| kind.axis.is_none())?;
    if asked.menu { map.shown_in_menu(&asked.front, action) } else { map.shown(&asked.front, asked.place, action) }
}
/// The game's active actions were read once: from then on the file rules in the world too.
static KNOWN: AtomicBool = AtomicBool::new(false);

/// Actions that [`crate::mnk`] does for a driver or a pilot from the file's keys, with the feel it has for them.
const DRIVING: &[&str] = &[
    "VEH_ACCELERATE", "VEH_CAR_ACCELERATE", "VEH_BOAT_ACCELERATE", "VEH_OAR_DRIVEN_BOAT_ACCELERATE", "VEH_PUSHBIKE_PEDAL", "VEH_PUSHBIKE_PEDAL_ALT",
    "VEH_BRAKE", "VEH_CAR_BRAKE", "VEH_BOAT_BRAKE", "VEH_PUSHBIKE_FRONT_BRAKE", "VEH_HORN",
];
const FLYING: &[&str] = &[
    "VEH_FLY_THROTTLE_UP", "VEH_FLY_THROTTLE_DOWN", "VEH_PLANE_THROTTLE_UP", "VEH_PLANE_THROTTLE_DOWN",
    "VEH_FLY_YAW_LEFT", "VEH_FLY_YAW_RIGHT", "VEH_PLANE_YAW_LEFT", "VEH_PLANE_YAW_RIGHT",
];

fn done_elsewhere(name: &str, place: Place) -> bool {
    (place.drives() && DRIVING.contains(&name)) || (matches!(place, Place::Car | Place::Motorbike) && name == "VEH_HANDBRAKE") || (place.flies() && FLYING.contains(&name))
}

/// The buttons for an action's sources.
fn buttons_of(sources: u16) -> u32 {
    (0..16).filter(|i| sources >> i & 1 != 0).fold(0, |all, i| all | crate::mnk::PAD_SOURCES[i as usize])
}

/// Which way `action` goes: `None` while the game does not have it.
fn way(map: &Map, action: u32, active: &Active, wants: &Wants, by_name: bool) -> Option<Way> {
    let on = active.get(action)?;
    // (Its two buttons stand in the game's list as if one of them were enough.)
    if action == FOCUS {
        return Some(Way::Buttons(LEFT_STICK | RIGHT_STICK));
    }
    let kind = map.kinds.get(&action).copied().unwrap_or_default();
    if on.single == 0 {
        return if by_name && !kind.button {
            Some(Way::Name)
        } else if on.chord != 0 {
            Some(Way::Buttons(buttons_of(on.chord)))
        } else {
            by_name.then_some(Way::Name)
        };
    }
    // (One is enough: the first that nothing else is on, or the first.)
    own_button(map, action, active, wants).or_else(|| {
        if by_name && !kind.button { Some(Way::Name) } else { sources(on.single).next().map(|source| Way::Buttons(buttons_of(source))) }
    })
}

fn sources(all: u16) -> impl Iterator<Item = u16> {
    (0..16).map(|i| 1u16 << i).filter(move |source| all & source != 0)
}

/// The button of the action if it does nothing now that the keys do not want.
fn own_button(map: &Map, action: u32, active: &Active, wants: &Wants) -> Option<Way> {
    let alone = |source: u16| !active.iter().any(|(other, on)| on.single & source != 0 && map.kinds.contains_key(&other) && !wants.has(other));
    let on = active.get(action).filter(|_| action != FOCUS)?;
    sources(on.single).find(|source| alone(*source)).map(|source| Way::Buttons(buttons_of(source)))
}

/// Whether one of these buttons does something now that has a key and that the keys do not want.
fn taken(map: &Map, buttons: u32, active: &Active, wants: &Wants) -> bool {
    active.iter().any(|(other, on)| buttons_of(on.single) & buttons != 0 && map.kinds.contains_key(&other) && !wants.has(other))
}

/// How an action that has the pad's stick pushes it: (right stick, x or y, how far to the right or up).
fn pushes(map: &Map, action: u32, value: f32) -> Option<(bool, usize, f32)> {
    let (axis, sign) = map.kinds.get(&action)?.axis?;
    let value = value * f32::from(sign);
    let vertical = axis & 1 == 1;
    // (The game's axes grow downwards, a pad's upwards.)
    Some((axis >= 2, usize::from(vertical), if vertical { -value } else { value }))
}

impl Hand {
    // The radar and camera keys may still be down when the camera takes over.
    // Wait for a new press, then swallow it through release so it cannot also pause.
    fn camera_keys(&mut self, wants: &mut Wants, place: Place, cinematic: bool, now: u64) {
        let inside = cinematic && place != Place::Foot;
        if inside != self.in_camera {
            self.camera_release = self.camera_down;
            self.in_camera = inside;
            if tell_all() {
                tracing::info!(inside, ?place, "keys: cinematic");
            }
        }
        let mut down = crate::keys::Keys::default();
        for &(action, _, vk) in &wants.actions {
            if matches!(action, RADAR | CAMERA | EXIT_CAMERA) {
                down.insert(vk);
                if inside && !self.camera_down.has(vk) {
                    // The title needs a hold (~800 ms). Stop as soon as the director changes.
                    self.camera_exit = Some((vk, now + 1500));
                }
            }
        }
        self.camera_down = down;
        self.camera_release = self.camera_release.and(down);
        let blocked = if inside { down } else { self.camera_release };
        if !blocked.is_empty() {
            wants.actions.retain(|&(_, _, vk)| !blocked.has(vk));
        }
        if let Some((vk, until)) = self.camera_exit {
            if inside && now < until {
                wants.actions.push((EXIT_CAMERA, 1., vk));
            } else {
                self.camera_exit = None;
            }
        }
    }

    fn tell(&mut self, map: &Map, vk: u8, action: u32, place: Place, way: impl FnOnce() -> String) {
        if self.told.insert((vk, action)) {
            tracing::info!(vk, action = map.name(action), ?place, way = way(), "launcher keys: does");
        }
    }

    fn world(&mut self, map: &Map, wants: &Wants, place: Place, active: &Active, by_name: bool, slots: &Slots) -> (Done, Vec<u32>, Slots) {
        let mut done = Done { buttons: wants.buttons, left_stick: wants.stick, quiet: wants.quiet.clone(), ..Done::default() };
        let (mut names, mut fed) = (Vec::new(), Slots::NONE);
        for slot in 0..2 {
            let before = std::mem::replace(&mut self.cycled[slot], wants.cycle[slot]);
            if wants.cycle[slot] && !before {
                // (The game's own next / previous weapon does nothing on this build: the player is given the weapon, as by the number keys.)
                done.weapon = Some(NEXT_WEAPON + slot as u8);
                self.tell(map, 0, slot as u32, place, || format!("weapon {}", ["next", "previous"][slot]));
            }
        }
        let wanted = |action| wants.has(action) || STATIONS.iter().zip(BESIDE).any(|(station, beside)| *station == action && wants.has(beside));
        self.ways.retain(|action, way| wanted(*action) && match way {
            Way::Slot(slot) => slots.has(*slot),
            // (The wheel's button is held for as long as its key, whatever it does in the wheel.) A button that is another action's by now is let go.
            Way::Buttons(buttons) => *action == WHEEL || active.get(*action).is_some() || !taken(map, *buttons, active, wants),
            Way::Name => true,
        });
        if tell_all() {
            self.told.retain(|&(vk, action)| if vk == 0 { wants.cycle[action as usize] } else { wanted(action) });
        }
        // The key of the weapon wheel works the pad's button: the wheel opens by nothing else.
        let wheel = wants.actions.iter().find(|(action, ..)| *action == WHEEL).map(|(.., vk)| *vk);
        // In the radio's menu the keys on both sides of the bar take the station before and after, as a notch of the wheel does.
        let radio = wants.front.contains(&"radio") && active.get(STATIONS[1]).is_some();
        // With the holster action also sent by name, the game equips a pistol
        // instead of keeping LB down for the wheel. Let the physical button
        // handle both tap and hold. Other keys and the radio retain their actions.
        let exclusive = wheel.filter(|_| !radio && (active.get(WHEEL).is_some() || self.ways.contains_key(&WHEEL)));
        let beside = |action: u32| BESIDE.iter().position(|beside| radio && *beside == action);
        let sides = wants.actions.iter().filter_map(|&(action, value, vk)| Some((STATIONS[beside(action)?], value, vk))).collect::<Vec<_>>();
        let rest = wants.actions.iter().filter(|(.., vk)| sides.iter().all(|(.., side)| side != vk));
        for &(action, value, vk) in rest.chain(&sides) {
            if value == 0.0 || (exclusive == Some(vk) && action != WHEEL) {
                continue;
            }
            if let Some((right, axis, how_far)) = pushes(map, action, value) {
                // Walking, steering and flying are mnk's; what is left for the stick in a vehicle is to lean, and the arm of a digger.
                if !right && map.name(action).starts_with("MINIGAME_POOL_") && wants.front.iter().any(|n| n.starts_with("pool_")) {
                    done.left_stick[axis] += how_far;
                } else if !right && map.name(action).starts_with("LOCKPICK_LEFT_") && wants.front.contains(&"minigame") && map.has_minigame() {
                    done.left_stick[axis] += how_far;
                } else if place == Place::Foot && !right && wants.front.contains(&"walk") {
                    done.walk = Some(done.walk.unwrap_or(0.0).max(how_far.abs()));
                } else if right {
                    done.right_stick[axis] += how_far;
                } else if place.drives() && axis == 1 && map.name(action).starts_with("VEH_") {
                    done.left_stick[1] = (done.left_stick[1] + how_far).clamp(-1.0, 1.0);
                }
                continue;
            }
            if map.levels.contains(&action) && matches!(place, Place::Car | Place::Motorbike) {
                done.pressure[1] = Some(self.meter.level[1]);
                continue;
            }
            // Workouts count full clicks. Do not inherit a drill's partial
            // pressure, or let another binding on the same trigger overwrite it.
            if self.digital_pair && matches!(map.name(action), "SCRIPT_LT" | "SCRIPT_RT" | "CONTEXT_LT" | "CONTEXT_RT") {
                if active.get(action).is_some() && map.name(action).starts_with("SCRIPT_") {
                    done.pressure[usize::from(map.name(action) == "SCRIPT_RT")] = Some(1.);
                }
                continue;
            }
            if map.pressure_actions.contains(&action) && active.get(action).is_some_and(|on| on.single & ((1 << 9) | (1 << 12)) != 0) {
                // Script and context triggers can stay active in a car. Their pressure
                // would overwrite the driver's gas or brake after W/S were sampled.
                if matches!(vk, 1 | 2) && (place.drives() || place.flies()) {
                    if tell_all() {
                        self.tell(map, vk, action, place, || "skip mouse pressure while driving".to_owned());
                    }
                    continue;
                }
                let i = usize::from(map.name(action).ends_with("_RT"));
                done.pressure[i] = Some(self.meter.level[i]);
                continue;
            }
            if done_elsewhere(map.name(action), place) {
                continue;
            }
            if NATIVE_BUTTONS.contains(&action) && let Some(on) = active.get(action) {
                let bits = sources(on.single).next().unwrap_or(on.chord);
                let buttons = buttons_of(bits);
                if buttons != 0 {
                    if matches!(vk, 1 | 2) && (place.drives() || place.flies()) && buttons & (LT | RT) != 0 {
                        continue;
                    }
                    self.tell(map, vk, action, place, || format!("physical {buttons:#x}"));
                    done.buttons |= buttons;
                    continue;
                }
            }
            // The patched actions have a source of their own, which no button of the pad is. (Two are the pad's two sticks at once.)
            // The triggers of a drill or a workout are pulled by mnk, slowly.
            let pulled = vk <= 2 && matches!(place, Place::Foot | Place::Passenger) && native_actions::trigger_context() != TriggerContext::Idle;
            let slot = native_actions::slot_for_hash(action).filter(|slot| action != FOCUS && !pulled && (wheel != Some(vk) || STATIONS.contains(&action)) && slots.has(*slot));
            let way = match self.ways.get(&action) {
                Some(way) => *way,
                None => {
                    // A button that does nothing else is the surest.
                    let button = own_button(map, action, active, wants);
                    let Some(way) = button.or(slot.map(Way::Slot)).or_else(|| way(map, action, active, wants, by_name)) else { continue };
                    if active.get(action).is_some() {
                        self.ways.insert(action, way);
                    }
                    self.tell(map, vk, action, place, || match way {
                        Way::Slot(slot) => format!("slot {slot}"),
                        Way::Buttons(buttons) => format!("button {buttons:#x}"),
                        Way::Name => "name".to_owned(),
                    });
                    way
                }
            };
            match way {
                Way::Slot(slot) => fed.add(slot),
                Way::Buttons(mut buttons) => {
                    // The mouse's triggers are mnk's, which can also pull them slowly.
                    if vk <= 2 && matches!(place, Place::Foot | Place::Passenger) {
                        buttons &= !(LT | RT);
                    }
                    done.buttons |= buttons;
                }
                Way::Name if !names.contains(&action) => names.push(action),
                Way::Name => {}
            }
            done.nitrous |= action == BOOST;
        }
        (done, names, fed)
    }
}

const CAMERA: u32 = joaat("INPUT_CINEMATIC_CAM");
const EXIT_CAMERA: u32 = joaat("INPUT_CINEMATIC_CAM_EXIT");
const RADAR: u32 = joaat("INPUT_MAINTAIN_RADAR_MODE");
const WHEEL: u32 = joaat("INPUT_OPEN_WHEEL_MENU");
/// The station before and after, and what the file has on the keys that the radio's menu shows for them.
const STATIONS: [u32; 2] = [joaat("INPUT_HUD_QUICK_SELECT_AUDIO_SELECTION_PREV"), joaat("INPUT_HUD_QUICK_SELECT_AUDIO_SELECTION_NEXT")];
const BESIDE: [u32; 2] = [joaat("INPUT_HUD_QUICK_SELECT_AUDIO_VOLUME_DECREASE"), joaat("INPUT_HUD_QUICK_SELECT_AUDIO_TRACK_SKIP")];
const FOCUS: u32 = joaat("INPUT_SPECIAL_ABILITY");
const BOOST: u32 = joaat("INPUT_VEH_CAR_BOOST");

// The map draws a partner symbol without a key. Give one hint when
// the player opens its list, using the same lookup as the action icons.
static INVITE_KEY: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn map_invite_note() -> Option<String> {
    let key = INVITE_KEY.swap(0, Relaxed);
    (key != 0).then(|| format!("Hold {} to invite a partner on eligible missions", crate::mnk::vk_name(key)))
}

/// The left stick for the keys that a menu has on it.
fn menu_stick(map: &Map, wants: &Wants) -> [f32; 2] {
    let mut stick = [0.0; 2];
    for (right, axis, how_far) in wants.actions.iter().filter_map(|&(action, value, _)| pushes(map, action, value)) {
        if !right {
            stick[axis] += how_far;
        }
    }
    stick.map(|way: f32| way.clamp(-1.0, 1.0))
}

/// What mnk knows of the frame.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Around {
    pub place: Place,
    /// The game is played, with no menu, map or film over it.
    pub world: bool,
    pub cinematic: bool,
    pub wheel: bool,
}

/// Whether the file rules in this frame.
pub(crate) fn rules(world: bool) -> bool {
    map().is_some() && (!world || KNOWN.load(Relaxed) || {
        let known = !native_actions::active().is_empty();
        if known {
            KNOWN.store(true, Relaxed);
        }
        known
    })
}

// The phone remains visible during calls. Reserve only the arrows so walking
// and steering keep their normal lateral inputs in every seat.
const PHONE_KEYS: [u8; 2] = [0x25, 0x27];

fn phone_buttons(done: &mut Done, keys: [u8; 2], held: impl Fn(u8) -> bool) {
    done.quiet.extend(keys);
    if held(keys[0]) { done.buttons |= crate::pad::LEFT; }
    if held(keys[1]) { done.buttons |= crate::pad::RIGHT; }
}

#[test]
fn phone_navigation_leaves_walking_and_driving_keys_free() {
    for (key, button) in [(0x25, crate::pad::LEFT), (0x27, crate::pad::RIGHT)] {
        let mut done = Done::default();
        phone_buttons(&mut done, PHONE_KEYS, |k| k == key || b"WASD".contains(&k));
        assert_eq!(done.buttons, button);
        assert_eq!(done.quiet.as_slice(), &[0x25, 0x27]);
    }
    let mut walking = Done::default();
    phone_buttons(&mut walking, PHONE_KEYS, |k| b"AD".contains(&k));
    assert_eq!(walking.buttons, 0);
}

/// The launcher's keys in this frame; `None` while they do not rule. `held`: whether a key or a button of the mouse is down.
pub(crate) fn poll(held: impl Fn(u8) -> bool, around: Around) -> Option<Done> {
    if !rules(around.world) {
        crate::pressure::hide();
        native_actions::feed(None);
        *lock(&ASKED) = None;
        return None;
    }
    let map = map()?;
    static BEGAN: OnceLock<Instant> = OnceLock::new();
    let now = BEGAN.get_or_init(Instant::now).elapsed().as_millis() as u64;
    let mut hand = lock(&HAND);
    let hand = hand.get_or_insert_with(Hand::default);
    let fists = around.place == Place::Foot && native_actions::trigger_context() == TriggerContext::Idle && crate::vehicle::unarmed();
    let on_map = !around.world && crate::mouselook::ui_mode() == crate::menumouse::UiMode::Map;
    let active = native_actions::active();
    let trigger = native_actions::trigger_context();
    if around.world && map.pressure_note {
        crate::pressure::announce(map.pressure_key);
    }
    hand.digital_pair = trigger == TriggerContext::Digital && around.place == Place::Foot && !around.wheel;
    if hand.sets.short(now, hand.digital_pair, held(1) && held(2)) {
        SETS_NOTE.store(true, Relaxed);
    }
    let meter = &mut hand.meter;
    let delta = if meter.open { crate::mouselook::take_stick_delta() } else { [0; 2] };
    meter.step(now, map.pressure_key.filter(|_| around.world && !around.wheel).map(&held), &held,
        map.pressure_counts.unwrap_or(500.), trigger == TriggerContext::Drill, delta);
    let open = meter.open;
    if now >= hand.phone.0 {
        let visible = around.world && crate::vehicle::phone_visible();
        if visible != hand.phone.1 && tell_all() {
            tracing::info!(visible, "keys: phone");
        }
        hand.phone = (now + 50, visible);
    }
    let phone = (around.world && hand.phone.1 && !around.wheel).then_some(PHONE_KEYS);
    let activity = if around.wheel { None } else { crate::pressure::activity(&active, &held,
        native_actions::right_stick_context(crate::vehicle::seat) == native_actions::StickContext::Minigame) };
    if hand.player.activity != activity && tell_all() {
        tracing::info!(?activity, "keys: new activity");
    }
    hand.player.activity = activity;
    let blocked = |k| (open && matches!(k,14|15|0x26|0x28)) || (phone.is_some_and(|keys| keys.contains(&k)));
    let mut wants = hand.player.step(&map, now, |k| !blocked(k) && held(k), Now { place: around.place, menu: !around.world, map: on_map, wheel: around.wheel, fists });
    *lock(&ASKED) = Some(Asked { menu: !around.world, place: around.place, front: wants.front.clone() });
    if !around.world {
        hand.camera_exit = None;
        hand.ways.clear();
        crate::hold(&[]);
        native_actions::feed(Some(Slots::NONE));
        crate::prompts::directions(None);
        show(Some(map.menu_keys(crate::mnk::PAD_SOURCES)));
        let buttons = wants.in_menu(&map);
        static HINTED: AtomicBool = AtomicBool::new(false);
        if on_map && buttons & crate::pad::RIGHT != 0 && !HINTED.load(Relaxed)
            && let Some(key) = map.shown_in_menu(&wants.front, joaat("INPUT_POI_CARD_CONTEXTUAL"))
        {
            INVITE_KEY.store(key, Relaxed);
            HINTED.store(true, Relaxed);
        }
        return Some(Done { buttons, left_stick: menu_stick(&map, &wants), ..Done::default() });
    }
    hand.camera_keys(&mut wants, around.place, around.cinematic, now);
    let (mut done, names, fed) = hand.world(&map, &wants, around.place, &active, crate::controls_ready(), &native_actions::bound_slots());
    done.meter = open;
    done.cue = activity == Some("pool_cue");
    if done.cue && !open {
        done.left_stick = crate::pressure::cue(crate::mouselook::take_stick_delta(), map.mouse.wheel.unwrap_or(1.));
    }
    if open { done.quiet.extend([14,15,0x26,0x28]); }
    if let Some(keys) = phone {
        phone_buttons(&mut done, keys, &held);
    }
    if activity == Some("pool_aim") {
        done.quiet.extend(*b"AD");
    } else if matches!(activity, Some("pool_ball" | "pool_cue")) || (activity == Some("minigame") && map.has_minigame()) {
        done.quiet.extend(*b"WASD");
    }
    crate::hold(&names);
    native_actions::feed(Some(fed));
    if let Some(slot) = wants.weapon.map(|slot| slot as u8).or(done.weapon) {
        crate::weapon(slot);
    }
    crate::prompts::directions(Some(around.place));
    show(Some(pictures(&map, &wants, around.place, &active)));
    Some(done)
}

/// The key to show on the picture of each of the pad's inputs, in the game's order of them (0: as it is): the key of the action that the input has
/// now, and of several the one that prompts ask for.
fn pictures(map: &Map, wants: &Wants, place: Place, active: &Active) -> [u8; 16] {
    let mut best = [(0u8, 0u8); 16];
    // While the radar's key is held the camera is asked for on the button that reloads.
    let camera = joaat("INPUT_NEXT_CAMERA");
    let radar = wants.has(joaat("INPUT_MAINTAIN_RADAR_MODE"));
    for (action, on) in active.iter() {
        let Some(kind) = map.kinds.get(&action).filter(|kind| kind.axis.is_none()) else { continue };
        let rank = if radar && action == camera { u8::MAX } else { kind.rank };
        if (0..16).all(|i| on.single >> i & 1 == 0 || best[i].0 >= rank) {
            continue;
        }
        let Some(vk) = map.shown(&wants.front, place, action) else { continue };
        for (i, best) in best.iter_mut().enumerate() {
            if on.single >> i & 1 != 0 && rank > best.0 {
                *best = (rank, vk);
            }
        }
    }
    best.map(|(_, vk)| vk)
}

fn show(keys: Option<[u8; 16]>) {
    larp_game::prompts::show_keys(keys);
}

impl Done {
    /// `pad` with what these keys press.
    pub(crate) fn over(&self, mut pad: PadState) -> PadState {
        pad.buttons |= self.buttons & !(LT | RT);
        if self.buttons & LT != 0 {
            pad.left_trigger = 1.0;
        }
        if self.buttons & RT != 0 {
            pad.right_trigger = 1.0;
        }
        if let Some(share) = self.walk {
            (pad.left_x, pad.left_y) = (pad.left_x * share, pad.left_y * share);
        }
        let add = |to: &mut f32, more: f32| *to = (*to + more).clamp(-1.0, 1.0);
        add(&mut pad.left_x, self.left_stick[0]);
        add(&mut pad.left_y, self.left_stick[1]);
        add(&mut pad.right_x, self.right_stick[0]);
        add(&mut pad.right_y, self.right_stick[1]);
        // Nitrous is the stick's click only once the gas is down with it; sooner that would be the horn.
        static GAS: Mutex<Option<Instant>> = Mutex::new(None);
        let mut since = lock(&GAS);
        if !self.nitrous || pad.right_trigger < 0.5 {
            *since = None;
        } else if since.get_or_insert_with(Instant::now).elapsed() >= Duration::from_millis(60) && pad.buttons & RIGHT_STICK == 0 {
            pad.buttons |= LEFT_STICK;
        }
        pad
    }
}

#[cfg(test)]
#[path = "launcher_keys_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "owner_keys_tests.rs"]
mod owner_keys_tests;

#[test]
fn pressure_throttle_and_ball_use_the_file() {
    let map = Map::read(include_str!("../tests/data/truekeys.ini"));
    assert_eq!(map.pressure_key,Some(0xa4));
    assert_eq!(map.pressure_counts,Some(500.));
    let mut hand = Hand::default();
    hand.meter.level = [0.4;2];
    let active = Active::of(&[("VEH_CAR_ACCELERATE",1<<12,0)]);
    let at = Now { place: Place::Car, ..Default::default() };
    let wants = hand.player.step(&map, 10, |k| k == b'W',at);
    let (done, _, _) = hand.world(&map,&wants,Place::Car,&active,true,&Slots::NONE);
    assert_eq!(done.pressure[1],Some(0.4));
    hand.player = Player::default();
    hand.player.activity = Some("pool_ball");
    let wants = hand.player.step(&map, 20, |k| k == b'W', Now::default());
    let (done, _, _) = hand.world(&map,&wants,Place::Foot,&active,true,&Slots::NONE);
    assert_eq!(done.left_stick,[0.01,1.]);
}

#[test]
fn configured_pressure_has_independent_axes_and_zero_is_release() {
    let map = Map::read("[options]\npressure_key=LAlt\npressure_actions=SCRIPT_LT SCRIPT_RT\n[foot]\nQ=SCRIPT_LT\nE=SCRIPT_RT");
    let mut hand = Hand::default();
    hand.meter.level = [0., 0.6];
    let active = Active::of(&[("SCRIPT_LT", 1 << 9, 0), ("SCRIPT_RT", 1 << 12, 0)]);
    let wants = hand.player.step(&map, 10, |k| matches!(k, b'Q' | b'E'), Now::default());
    let (done, names, _) = hand.world(&map, &wants, Place::Foot, &active, true, &Slots::NONE);
    assert_eq!(done.pressure, [Some(0.), Some(0.6)]);
    assert_eq!(done.buttons & (LT | RT), 0);
    assert!(names.is_empty());
}

#[test]
fn minigame_overrides_walking_only_while_active() {
    let map = Map::read("[foot]\nW=MOVE_UP_ONLY\n[minigame : -]\nW=LOCKPICK_LEFT_UD*-1");
    let mut hand = Hand::default();
    for (time, activity, y) in [(0, None, 0.), (1, Some("minigame"), 1.), (2, None, 0.)] {
        hand.player.activity = activity;
        let wants = hand.player.step(&map, time, |k| k == b'W', Now::default());
        let (done, _, _) = hand.world(&map, &wants, Place::Foot, &Active::of(&[]), true, &Slots::NONE);
        assert_eq!(done.left_stick, [0., y]);
    }
}

#[test]
fn cinematic_exit_needs_a_fresh_press_and_never_opens_pause() {
    let radar = joaat("INPUT_MAINTAIN_RADAR_MODE");
    let camera = joaat("INPUT_CINEMATIC_CAM");
    let pause = joaat("INPUT_FRONTEND_PAUSE");
    let exit = joaat("INPUT_CINEMATIC_CAM_EXIT");
    let z = (radar, 1., b'Z');
    let esc = (camera, 1., 27);
    let menu = (pause, 1., 27);
    let drive = (joaat("INPUT_VEH_ACCELERATE"), 1., b'W');
    for seat in [Place::Car, Place::Passenger] {
        let mut hand = Hand::default();
        let mut frame = |cinematic, actions| {
            let mut wants = Wants { actions, ..Default::default() };
            hand.camera_keys(&mut wants, seat, cinematic, 10);
            wants.actions
        };
        assert_eq!(frame(false, vec![z, esc, menu]), [z, esc, menu]);
        assert!(frame(true, vec![z, esc, menu]).is_empty());
        assert!(frame(true, vec![]).is_empty());
        assert_eq!(frame(true, vec![drive, esc, menu]), [drive, (exit, 1., 27)]);
        assert_eq!(frame(true, vec![drive]), [drive, (exit, 1., 27)]);
        assert_eq!(frame(true, vec![drive, esc, menu]), [drive, (exit, 1., 27)]);
        assert_eq!(frame(false, vec![drive, esc, menu]), [drive]);
        frame(false, vec![]);
        assert_eq!(frame(false, vec![esc, menu]), [esc, menu]);
        frame(true, vec![]);
        assert_eq!(frame(true, vec![z]), [(exit, 1., b'Z')]);
    }
}

#[test]
fn camera_exit_respects_the_director_and_key_file() {
    let map = Map::read(include_str!("../tests/data/truekeys.ini"));
    let pause = joaat("INPUT_FRONTEND_PAUSE");
    let prompt = |action| key_in(&map, &Asked { place: Place::Car, ..Default::default() }, action);
    assert_eq!(prompt(CAMERA), Some(27));
    assert_eq!(prompt(EXIT_CAMERA), Some(0x28));
    for (place, cinematic) in [(Place::Foot, true), (Place::Car, false), (Place::Passenger, true), (Place::Car, true)] {
        for vk in [27, b'Z', 0x28] {
            let mut hand = Hand::default();
            let at = Now { place, ..Default::default() };
            let mut wants = hand.player.step(&map, 0, |key| key == vk, at);
            let original = wants.actions.clone();
            hand.camera_keys(&mut wants, place, cinematic, 0);
            if !cinematic || place == Place::Foot {
                assert_eq!(wants.actions, original);
                if vk == 27 { assert!(wants.has(pause)); }
                continue;
            }
            assert_eq!(wants.actions, [(EXIT_CAMERA, 1., vk)]);
            for (now, active) in [(810, true), (1600, false)] {
                let mut wants = Wants::default();
                hand.camera_keys(&mut wants, place, cinematic, now);
                assert_eq!(wants.has(EXIT_CAMERA), active);
            }
        }
    }
}

#[test]
fn a_set_let_go_of_early_is_told_once() {
    let mut sets = Sets::default();
    assert!(!sets.short(0, false, true));
    assert!(!sets.short(50, false, false));
    assert!(!sets.short(100, true, true));
    assert!(!sets.short(2_600, true, false), "a whole move");
    assert!(!sets.short(3_000, true, true));
    assert!(sets.short(3_300, true, false));
    assert!(!sets.short(4_000, true, true));
    assert!(!sets.short(4_100, true, false), "told once");
}
