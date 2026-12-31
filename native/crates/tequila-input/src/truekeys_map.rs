//! The launcher's `truekeys.ini`, all of it: which of the game's own actions every key does, in every state.
//!
//! The renderer that runs the console's libraries has a plug-in that binds the keys to the game's actions. Here the same file is read, and
//! [`Player`] says in each frame which actions the held keys want, by the file's own rules: a layer first, then the state's section, then its
//! parents, and beside them the keys that the game reads itself (`[native]`). [`crate::actions`] then has the game do them.
//!
//! The file's format is told in its own first lines. Nothing here writes to it.

use std::collections::HashMap;

use crate::native_actions::joaat;
use crate::pad::{A, B, DOWN, LEFT, LEFT_SHOULDER, LEFT_STICK, MENU, RIGHT, RIGHT_SHOULDER, RIGHT_STICK, UP, VIEW, X, Y};

/// The triggers beside the buttons, in a mask of what a pad presses.
pub(crate) const LT: u32 = 1 << 14;
pub(crate) const RT: u32 = 1 << 15;

pub(crate) const WHEEL_UP: u8 = 0x0E;
pub(crate) const WHEEL_DOWN: u8 = 0x0F;
/// The key that opens the vehicle and radio menu. The file has no actions for it: it stands for D-pad left, held.
const F15: u8 = 0x7E;

/// The number of a key by its name in the file; more than `bindings.ini` knows, because the file uses keys that no keyboard has.
pub(crate) fn key(name: &str) -> Option<u8> {
    let name = name.trim();
    if let Some(n) = name.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u8>().ok()).filter(|n| (13..=24).contains(n)) {
        return Some(0x7C + n - 13);
    }
    crate::mnk::key(name)
}

/// When a word of a line counts, in milliseconds from the press or, of a short press, from its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum When {
    Held,
    Tap(u32, u32),
    Short(u32, u32),
    Long,
    Toggle,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum What {
    /// One of the game's actions (the hash of its name), and how far.
    Action(u32, f32),
    /// As another key of `[native]`.
    Key(u8),
    Layer(String),
    /// A weapon's slot; 0 and -1: the next and the previous weapon.
    Weapon(i8),
    /// The pad's left stick: to the side, and up.
    Stick(f32, f32),
    Pad(u32),
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Word {
    pub when: When,
    pub what: What,
}

#[derive(Debug, Default)]
struct Section {
    parent: Option<String>,
    /// In the order of the file. A key without words does nothing, and its parents are not asked.
    lines: Vec<(u8, Vec<Word>)>,
}

impl Section {
    fn line(&self, vk: u8) -> Option<&[Word]> {
        self.lines.iter().find(|(key, _)| *key == vk).map(|(_, words)| &words[..])
    }
}

/// What is known of an action by its name alone.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Kind {
    /// What a pad presses for it in a menu.
    pub menu: u32,
    /// The game takes it from its pad only, or from a pad as well as from its name: the button is pressed whatever else it does.
    pub button: bool,
    /// How much sooner than others its key is shown on the picture of their button.
    pub rank: u8,
    /// Its axis is the left stick's (x, y) or the right stick's (x, y), and which way.
    pub axis: Option<(u8, i8)>,
}

/// The actions whose names nobody knows, which the file calls by their place in the game's list of all actions (`ID_34B`), and the hashes that
/// stand there (build 1.0.2.1).
const UNNAMED: [(u16, u32); 22] = [
    (0x2a5, 0xf2bb_78bb), (0x2a6, 0x4dad_d5c3), (0x2a7, 0x71d6_0860), (0x2a8, 0xf4d1_b1f8), (0x2a9, 0x841e_f93b), (0x2aa, 0x1126_3883),
    (0x2ab, 0xa9f2_f468), (0x2ac, 0x37d1_e1cc), (0x2af, 0xb233_6a91), (0x2b0, 0x60d3_9471), (0x2b1, 0x0d1c_ac3e), (0x2b2, 0xce43_2e49),
    (0x2b3, 0xd2c9_5f49), (0x2b4, 0x7e29_e406), (0x2b5, 0xb3fa_ec5a), (0x2b6, 0x4749_6305), (0x2b7, 0x28ca_46bf), (0x2b8, 0xc231_bb0f),
    (0x2d1, 0x6951_805b), (0x2d2, 0x3c99_ca5c), (0x2d3, 0x23b3_bdba), (0x34b, 0xb81a_7688),
];

/// The hash of an action of the file.
pub(crate) fn action_id(name: &str) -> u32 {
    let unnamed = name.strip_prefix("ID_").and_then(|place| u16::from_str_radix(place, 16).ok());
    unnamed.and_then(|place| UNNAMED.iter().find(|(known, _)| *known == place)).map_or_else(|| joaat(&format!("INPUT_{name}")), |(_, hash)| *hash)
}

fn kind(name: &str) -> Kind {
    // (Its key is on no picture, and nothing holds it by a name.)
    if name.starts_with("ID_") {
        return Kind { button: true, ..Kind::default() };
    }
    let is = |names: &[&str]| names.contains(&name);
    let begins = |names: &[&str]| names.iter().any(|n| name.starts_with(n));
    let menu = if is(&["FRONTEND_ACCEPT", "FRONTEND_RDOWN", "GAME_MENU_ACCEPT", "SKIP_CUTSCENE", "MAP_MENU_ACCEPT"]) {
        A
    } else if is(&["FRONTEND_CANCEL", "FRONTEND_RRIGHT", "GAME_MENU_CANCEL", "MAP_MENU_CANCEL"]) {
        B
    } else if is(&["FRONTEND_X", "FRONTEND_RLEFT", "GAME_MENU_OPTION", "MAP_MENU_OPTION", "FRONTEND_DELETE", "FRONTEND_PHOTO_MODE", "POI_CARD_SWAP"]) {
        X
    } else if is(&["FRONTEND_Y", "FRONTEND_RUP", "GAME_MENU_EXTRA_OPTION", "MAP_MENU_EXTRA_OPTION", "MAP_POI", "POI_CARD_CONTEXTUAL"]) {
        Y
    } else if is(&["FRONTEND_LB", "GAME_MENU_TAB_LEFT", "GAME_MENU_TAB_LEFT_ALT"]) {
        LEFT_SHOULDER
    } else if is(&["FRONTEND_RB", "GAME_MENU_TAB_RIGHT", "GAME_MENU_TAB_RIGHT_ALT"]) {
        RIGHT_SHOULDER
    } else if is(&["FRONTEND_LT", "GAME_MENU_TAB_LEFT_SECONDARY"]) {
        LT
    } else if is(&["FRONTEND_RT", "GAME_MENU_TAB_RIGHT_SECONDARY"]) {
        RT
    } else if is(&["FRONTEND_LS", "GAME_MENU_LS", "MAP_MENU_LS"]) {
        LEFT_STICK
    } else if is(&["FRONTEND_RS", "GAME_MENU_RS", "MAP_MENU_RS"]) {
        RIGHT_STICK
    } else if is(&["FRONTEND_PAUSE"]) {
        MENU
    } else if is(&["MAP", "FRONTEND_SELECT", "GAME_MENU_SELECT", "MAP_MENU_SELECT"]) {
        VIEW
    } else if is(&["FRONTEND_UP", "GAME_MENU_UP", "FRONTEND_MAP_NAV_UP", "GAME_MENU_UP_ALT", "MAP_MENU_UP"]) {
        UP
    } else if is(&["FRONTEND_DOWN", "GAME_MENU_DOWN", "FRONTEND_MAP_NAV_DOWN", "GAME_MENU_DOWN_ALT", "MAP_MENU_DOWN"]) {
        DOWN
    } else if is(&["FRONTEND_LEFT", "GAME_MENU_LEFT", "FRONTEND_MAP_NAV_LEFT", "GAME_MENU_LEFT_ALT", "MAP_MENU_LEFT"]) {
        LEFT
    } else if is(&["FRONTEND_RIGHT", "GAME_MENU_RIGHT", "FRONTEND_MAP_NAV_RIGHT", "GAME_MENU_RIGHT_ALT", "MAP_MENU_RIGHT"]) {
        RIGHT
    } else {
        0
    };
    // The game reads these from a device, or has them in its interface, where nothing set by name arrives.
    let button = menu != 0
        || begins(&["FRONTEND_", "GAME_MENU_", "MAP_MENU_", "SHOP_", "FEED_", "HUD_QUICK_SELECT_", "RADIAL_MENU_", "SNIPER_ZOOM_"])
        || is(&[
            "OPEN_WHEEL_MENU", "TOGGLE_HOLSTER", "ATTACK", "AIM", "SPECIAL_ABILITY", "SWITCH_SHOULDER", "SWITCH_CHARACTER", "ACCURATE_AIM",
            "VEH_ATTACK", "VEH_CAR_ATTACK", "VEH_BOAT_ATTACK", "VEH_FLY_ATTACK", "VEH_PLANE_ATTACK", "VEH_PASSENGER_ATTACK", "VEH_PASSENGER_AIM",
        ]);
    let rank = if begins(&["INTERACT_LOCKON", "INTERACT_POS", "INTERACT_NEG"]) {
        5
    } else if begins(&["CONTEXT", "SCRIPT_", "MINIGAME_", "LOOT", "TALK", "ROBBERY_", "GAME_MENU_", "SHOP_", "HUD_QUICK_SELECT_", "REVIVE", "CATCH", "DYNAMIC_"]) {
        4
    } else if begins(&["PICKUP", "FRONTEND_", "MAP_MENU_", "PHONE_", "FEED_"]) {
        3
    } else if is(&["JUMP", "DUCK", "RELOAD", "ENTER", "COVER", "SPRINT", "OPEN_WHEEL_MENU", "VEH_EXIT", "VEH_HORN", "VEH_HANDBRAKE", "LOOK_BEHIND"]) {
        2
    } else {
        1
    };
    Kind { menu, button, rank, axis: axis(name) }
}

/// Which stick an action is of. (The lockpicks' too: on or off, as a button is, both ends of theirs would be the same.)
fn axis(name: &str) -> Option<(u8, i8)> {
    let right = name.contains("RIGHT_AXIS") || name.starts_with("HUD_QUICK_SELECT_STICK") || name.starts_with("LOCKPICK_RIGHT_");
    let of = |vertical: bool, sign| Some((u8::from(right) * 2 + u8::from(vertical), sign));
    let ends = |ends: &[&str]| ends.iter().any(|end| name.ends_with(end));
    if ends(&["_LR", "_AXIS_X", "_STICK_X"]) {
        of(false, 1)
    } else if ends(&["_UD", "_AXIS_Y", "_STICK_Y"]) {
        of(true, 1)
    } else if ends(&["_UP_ONLY", "_STICK_UP", "NAV_UP"]) && !name.contains("MAP_NAV") {
        of(true, -1)
    } else if ends(&["_DOWN_ONLY", "_STICK_DOWN", "NAV_DOWN"]) && !name.contains("MAP_NAV") {
        of(true, 1)
    } else if ends(&["_LEFT_ONLY", "_STICK_LEFT", "NAV_LEFT"]) && !name.contains("MAP_NAV") {
        of(false, -1)
    } else if ends(&["_RIGHT_ONLY", "_STICK_RIGHT", "NAV_RIGHT"]) && !name.contains("MAP_NAV") {
        of(false, 1)
    } else {
        None
    }
}

/// Everything the file says.
#[derive(Debug, Default)]
pub(crate) struct Map {
    sections: HashMap<String, Section>,
    native: Vec<(u8, u32)>,
    pub kinds: HashMap<u32, Kind>,
    names: HashMap<u32, String>,
    /// Every key that has a line, each once.
    keys: Vec<u8>,
    aim_key: u8,
    tap: u32,
    long: u32,
    pub mouse: Mouse,
    pub shortcuts: HashMap<u8, u8>,
    pub pressure_note: bool,
    pub pressure_key: Option<u8>,
    pub pressure_counts: Option<f32>,
    pub pressure_actions: Vec<u32>,
    pub levels: Vec<u32>,
    /// Words nobody understood.
    pub wrong: Vec<String>,
}

/// `[mouse]`: what is said there and is of use here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Mouse {
    pub speed: Option<f32>,
    pub aim: Option<f32>,
    pub vehicle: Option<f32>,
    pub wheel: Option<f32>,
    pub vertical: Option<f32>,
    pub invert_y: Option<bool>,
    pub auto_center: Option<crate::vehicle::AutoCenterMode>,
}

/// Where the player is, for the sections of the file.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) enum Place {
    #[default]
    Foot,
    Car,
    Motorbike,
    Bicycle,
    Boat,
    Heli,
    Plane,
    Passenger,
}

impl Place {
    pub(crate) const fn section(self) -> &'static str {
        match self {
            Self::Foot => "foot",
            Self::Car => "car",
            Self::Motorbike => "motorbike",
            Self::Bicycle => "bicycle",
            Self::Boat => "boat",
            Self::Heli => "heli",
            Self::Plane => "plane",
            Self::Passenger => "passenger",
        }
    }

    pub(crate) const fn drives(self) -> bool {
        matches!(self, Self::Car | Self::Motorbike | Self::Bicycle | Self::Boat)
    }

    pub(crate) const fn flies(self) -> bool {
        matches!(self, Self::Heli | Self::Plane)
    }
}

fn number(text: &str) -> Option<f32> {
    text.trim().parse::<f32>().ok().filter(|v| v.is_finite())
}

fn switch(text: &str) -> Option<bool> {
    match text.trim().to_ascii_lowercase().as_str() {
        "1" | "on" | "true" | "yes" => Some(true),
        "0" | "off" | "false" | "no" => Some(false),
        _ => None,
    }
}

/// `tap`, `tap(100-200)` and so on: when, by the file's two usual times.
fn when(word: &str, tap: u32) -> Option<When> {
    let (name, span) = match word.split_once('(') {
        None => (word, (0, tap)),
        Some((name, span)) => {
            let (from, to) = span.strip_suffix(')')?.split_once('-')?;
            (name, (from.trim().parse().ok()?, to.trim().parse().ok()?))
        }
    };
    Some(match name {
        "tap" => When::Tap(span.0, span.1),
        "short" => When::Short(span.0, span.1),
        "hold" => When::Long,
        "toggle" => When::Toggle,
        _ => return None,
    })
}

fn pad_input(name: &str) -> Option<What> {
    Some(match name {
        "LS_UP" => What::Stick(0.0, 1.0),
        "LS_DOWN" => What::Stick(0.0, -1.0),
        "LS_LEFT" => What::Stick(-1.0, 0.0),
        "LS_RIGHT" => What::Stick(1.0, 0.0),
        _ => What::Pad(match name {
            "A" => A,
            "B" => B,
            "X" => X,
            "Y" => Y,
            "LB" => LEFT_SHOULDER,
            "RB" => RIGHT_SHOULDER,
            "LS" => LEFT_STICK,
            "RS" => RIGHT_STICK,
            "LT" => LT,
            "RT" => RT,
            "UP" => UP,
            "DOWN" => DOWN,
            "LEFT" => LEFT,
            "RIGHT" => RIGHT,
            "MENU" => MENU,
            "VIEW" => VIEW,
            _ => return None,
        }),
    })
}

impl Map {
    pub(crate) fn read(text: &str) -> Self {
        let mut map = Self { aim_key: 2, tap: 120, long: 220, ..Self::default() };
        // The times and the groups first: lines before them may use them.
        let lines = |mut each: Box<dyn FnMut(&str, &str, &str) + '_>| {
            let mut section = String::new();
            for line in text.trim_start_matches('\u{FEFF}').lines() {
                let line = line.split('#').next().unwrap_or("").trim();
                if let Some(head) = line.strip_prefix('[').and_then(|line| line.strip_suffix(']')) {
                    section = head.trim().to_owned();
                    each(&section, "", "");
                } else if let Some((key, value)) = line.split_once('=') {
                    each(&section, key.trim(), value.trim());
                }
            }
        };
        let mut groups: HashMap<String, String> = HashMap::new();
        lines(Box::new(|section, name, value| match (section, name) {
            ("options", "neural_key" | "cursor_key" | "first_person_key" | "center_key") => {
                let stock = match name {
                    "neural_key" => 0x72,
                    "cursor_key" => 0x75,
                    "first_person_key" => 0x76,
                    _ => 0x77,
                };
                if value.eq_ignore_ascii_case("off") {
                    map.shortcuts.insert(stock, 0);
                } else if let Some(vk) = key(value) {
                    map.shortcuts.insert(stock, vk);
                }
            }
            ("options", "pressure_note") => map.pressure_note = switch(value).unwrap_or(false),
            ("options", "pressure_key") => map.pressure_key = key(value),
            ("options", "pressure_counts") => map.pressure_counts = number(value).filter(|n| *n >= 1.0),
            ("options", "pressure_actions") => map.pressure_actions = value.split_whitespace().map(action_id).collect(),
            ("options", "aim_key") => map.aim_key = key(value).unwrap_or(map.aim_key),
            ("options", "tap_ms") => map.tap = value.parse().unwrap_or(map.tap),
            ("options", "hold_ms") => map.long = value.parse().unwrap_or(map.long),
            ("groups", _) if name.starts_with('@') => drop(groups.insert(name.to_owned(), value.to_owned())),
            ("mouse", _) => {
                let speed = || number(value).filter(|v| *v > 0.0).map(|v| v.clamp(0.01, 20.0));
                match name {
                    "sensitivity" => map.mouse.speed = speed(),
                    "aim_sensitivity" => map.mouse.aim = speed(),
                    "vehicle_sensitivity" => map.mouse.vehicle = speed(),
                    "wheel_sensitivity" => map.mouse.wheel = speed(),
                    "vertical_sensitivity" => map.mouse.vertical = speed(),
                    "invert_y" => map.mouse.invert_y = switch(value),
                    "vehicle_auto_center" => map.mouse.auto_center = crate::vehicle::AutoCenterMode::parse(value),
                    _ => {}
                }
            }
            _ => {}
        }));
        lines(Box::new(|section, name, value| {
            let (own, parent) = match section.split_once(':') {
                Some((own, parent)) => (own.trim(), Some(parent.trim())),
                // (Every state ends in [common], but for the menus.)
                None => (section, Some("common").filter(|_| !matches!(section, "common" | "menu"))),
            };
            if matches!(own, "" | "options" | "mouse" | "groups") {
                return;
            }
            if own != "native" {
                let of = map.sections.entry(own.to_owned()).or_default();
                of.parent = parent.filter(|p| *p != "-").map(str::to_owned);
            }
            if name.is_empty() {
                return;
            }
            let Some(vk) = key(name) else {
                map.wrong.push(format!("{own}: {name}"));
                return;
            };
            let words = map.words(value, &groups, own);
            if own == "native" {
                map.native.extend(words.into_iter().filter_map(|word| match word.what {
                    What::Action(action, _) => Some((vk, action)),
                    _ => None,
                }));
            } else if let Some(section) = map.sections.get_mut(own) {
                section.lines.retain(|(key, _)| *key != vk);
                section.lines.push((vk, words));
            }
            if !map.keys.contains(&vk) {
                map.keys.push(vk);
            }
        }));
        map
    }

    fn words(&mut self, value: &str, groups: &HashMap<String, String>, section: &str) -> Vec<Word> {
        let mut words = Vec::new();
        for said in value.split_whitespace() {
            let (at, rest) = match said.split_once(':') {
                Some((first, rest)) if when(first, self.tap).is_some() => (when(first, self.tap).unwrap_or(When::Held), rest),
                _ => (When::Held, said),
            };
            let one = |what| vec![what];
            let what = if let Some(name) = rest.strip_prefix("key:") {
                key(name).map(|vk| one(What::Key(vk)))
            } else if let Some(name) = rest.strip_prefix("layer:") {
                Some(one(What::Layer(name.to_owned())))
            } else if let Some(name) = rest.strip_prefix("pad:") {
                pad_input(name).map(one)
            } else if let Some(name) = rest.strip_prefix("weapon:") {
                match name {
                    "next" => Some(one(What::Weapon(0))),
                    "prev" => Some(one(What::Weapon(-1))),
                    n => n.parse().ok().filter(|n| (1..=9).contains(n)).map(|n| one(What::Weapon(n))),
                }
            } else if rest.starts_with('@') {
                groups.get(rest).map(|names| names.split_whitespace().filter_map(|name| self.action(name)).collect())
            } else {
                self.action(rest).map(one)
            };
            match what {
                Some(all) => words.extend(all.into_iter().map(|what| Word { when: at, what })),
                None => self.wrong.push(format!("{section}: {said}")),
            }
        }
        words
    }

    /// `ACTION`, `ACTION*-1` or `ACTION*level`.
    fn action(&mut self, said: &str) -> Option<What> {
        let (name, times) = match said.split_once('*') {
            None => (said, 1.0),
            Some((name, "level")) => {
                self.levels.push(action_id(name));
                (name, 1.0)
            }
            Some((name, times)) => (name, number(times)?),
        };
        if name.is_empty() || !name.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_') {
            return None;
        }
        let action = action_id(name);
        self.kinds.entry(action).or_insert_with(|| kind(name));
        self.names.entry(action).or_insert_with(|| name.to_owned());
        Some(What::Action(action, times))
    }

    pub(crate) fn name(&self, action: u32) -> &str {
        self.names.get(&action).map_or("?", |name| name)
    }

    pub(crate) fn has_minigame(&self) -> bool { self.sections.contains_key("minigame") }

    pub(crate) fn actions(&self) -> usize {
        self.names.len()
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }

    fn native(&self, vk: u8) -> impl Iterator<Item = u32> + '_ {
        self.native.iter().filter(move |(key, _)| *key == vk).map(|(_, action)| *action)
    }

    /// The sections of a state, itself first.
    fn chain<'a>(&'a self, name: &str, into: &mut Vec<&'a Section>) {
        let mut next = self.sections.get(name);
        for _ in 0..8 {
            let Some(section) = next else { return };
            into.push(section);
            next = section.parent.as_deref().and_then(|name| self.sections.get(name));
        }
    }

    /// The keys that do `action` with a value of that sign in a section, the one to show first. Only keys that a keyboard or a mouse has.
    pub(crate) fn keys_doing(&self, section: &str, action: u32, sign: f32) -> Vec<u8> {
        self.keys_behind(&[], section, action, sign)
    }

    /// [`Map::keys_doing`] with these sections in front, the first in front of all: a key that one of them has does only what it says there.
    fn keys_behind(&self, front: &[&str], section: &str, action: u32, sign: f32) -> Vec<u8> {
        let mut chain: Vec<(Option<&str>, &Section)> = front.iter().filter_map(|name| Some((Some(*name), self.sections.get(*name)?))).collect();
        let mut state = Vec::new();
        self.chain(section, &mut state);
        chain.extend(state.into_iter().map(|section| (None, section)));
        let real = |vk: u8| !(0x7C..=0x87).contains(&vk);
        let line = |vk: u8| chain.iter().find_map(|(name, section)| Some((*name, section.line(vk)?)));
        let mut found = Vec::new();
        let mut add = |vk: u8| {
            if !found.contains(&vk) {
                found.push(vk);
            }
        };
        // (Keys that do it as long as they are down come before those that do it for a moment.)
        let said = |in_front: bool, held: bool, add: &mut dyn FnMut(u8)| {
            for (i, (_, section)) in chain.iter().enumerate().filter(|(_, (name, _))| name.is_some() == in_front) {
                for (vk, words) in section.lines.iter().filter(|(vk, _)| real(*vk)) {
                    if chain[..i].iter().any(|(_, before)| before.line(*vk).is_some()) {
                        continue;
                    }
                    let does = words.iter().any(|word| (word.when == When::Held) == held && match &word.what {
                        What::Action(does, value) => *does == action && value * sign > 0.0,
                        What::Key(alias) => sign > 0.0 && self.native(*alias).any(|does| does == action),
                        _ => false,
                    });
                    if does {
                        add(*vk);
                    }
                }
            }
        };
        said(true, true, &mut add);
        said(true, false, &mut add);
        if sign > 0.0 {
            for (vk, _) in self.native.iter().filter(|(vk, does)| *does == action && real(*vk)) {
                // (As in [`Player::step`]: the mouse of a layer is the layer's, and in a menu a line of its own says all of a key.)
                let other = line(*vk).is_some_and(|(name, words)| layered(*vk, name) || (section == "menu" && !words.is_empty()));
                if !other {
                    add(*vk);
                }
            }
        }
        said(false, true, &mut add);
        said(false, false, &mut add);
        found
    }

    /// Whether the file says of this key what it does in a menu, if only that it does nothing there.
    pub(crate) fn menu_binds(&self, vk: u8, map_open: bool) -> bool {
        ["map", "menu"].into_iter().skip(usize::from(!map_open)).filter_map(|name| self.sections.get(name)).any(|section| section.line(vk).is_some())
    }

    /// Whether anything of the file is on this key.
    pub(crate) fn uses_key(&self, vk: u8) -> bool {
        self.keys.contains(&vk)
    }

    /// The key for a word of a section, by the action's name without `INPUT_`, or `weapon:3`, `layer:radio`, `pad:LS_UP`.
    pub(crate) fn key_of(&self, section: &str, said: &str) -> Option<u8> {
        let what = if let Some(n) = said.strip_prefix("weapon:") {
            Some(What::Weapon(match n {
                "next" => 0,
                "prev" => -1,
                n => n.parse().ok()?,
            }))
        } else if let Some(name) = said.strip_prefix("layer:") {
            Some(What::Layer(name.to_owned()))
        } else {
            said.strip_prefix("pad:").and_then(pad_input)
        };
        if let Some(what) = what {
            let mut chain = Vec::new();
            self.chain(section, &mut chain);
            return chain.iter().enumerate().flat_map(|(i, section)| section.lines.iter().map(move |line| (i, line)))
                .find(|(i, (vk, words))| words.iter().any(|word| word.what == what) && chain[..*i].iter().all(|before| before.line(*vk).is_none()))
                .map(|(_, (vk, _))| *vk);
        }
        self.keys_of(section, said).first().copied()
    }

    /// Every key for an action of a section, by its name without `INPUT_`, the one to show first; `MOVE_UD*-1` for that end of an axis.
    pub(crate) fn keys_of(&self, section: &str, said: &str) -> Vec<u8> {
        let (name, times) = said.split_once('*').map_or((said, 1.0), |(name, times)| (name, number(times).unwrap_or(1.0)));
        self.keys_doing(section, action_id(name), times)
    }

    /// The key for each of the pad's inputs in a menu (0: none), in the order of `inputs`.
    pub(crate) fn menu_keys(&self, inputs: [u32; 16]) -> [u8; 16] {
        // (The names that every menu has come before those of a few.)
        const NAMES: &[&str] = &[
            "FRONTEND_ACCEPT", "FRONTEND_CANCEL", "FRONTEND_X", "FRONTEND_Y", "FRONTEND_LB", "FRONTEND_RB", "FRONTEND_LT", "FRONTEND_RT", "FRONTEND_LS",
            "FRONTEND_RS", "FRONTEND_PAUSE", "MAP", "FRONTEND_UP", "FRONTEND_DOWN", "FRONTEND_LEFT", "FRONTEND_RIGHT", "GAME_MENU_OPTION",
            "GAME_MENU_EXTRA_OPTION", "GAME_MENU_TAB_LEFT_SECONDARY", "GAME_MENU_TAB_RIGHT_SECONDARY", "GAME_MENU_LS", "GAME_MENU_RS", "GAME_MENU_SELECT",
            "GAME_MENU_UP", "GAME_MENU_DOWN", "GAME_MENU_LEFT", "GAME_MENU_RIGHT",
        ];
        inputs.map(|input| NAMES.iter().filter(|name| kind(name).menu == input).find_map(|name| self.key_of("menu", name)).unwrap_or(0))
    }

    /// Which key does `action` now: the front of the layers first.
    pub(crate) fn shown(&self, front: &[&str], place: Place, action: u32) -> Option<u8> {
        self.keys_behind(front, place.section(), action, 1.0).first().copied()
    }

    /// Which key does `action` in the game's menus now.
    pub(crate) fn shown_in_menu(&self, front: &[&str], action: u32) -> Option<u8> {
        // (Only what [`Wants::in_menu`] presses gets to a menu.)
        self.kinds.get(&action).filter(|kind| kind.menu != 0)?;
        self.keys_behind(front, "menu", action, 1.0).first().copied()
    }
}

/// What the player's keys are asked in a frame.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Now {
    pub place: Place,
    /// A menu of the game's, its map, a film: its buttons are pressed and nothing of the world's.
    pub menu: bool,
    /// The menu is the map.
    pub map: bool,
    /// One of the game's wheels is up.
    pub wheel: bool,
    /// No firearm in hand.
    pub fists: bool,
}

/// What the held keys want.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Wants {
    /// Actions, how far, and the key that wants each.
    pub actions: Vec<(u32, f32, u8)>,
    pub buttons: u32,
    pub stick: [f32; 2],
    /// Pressed in this frame ([`What::Weapon`]).
    pub weapon: Option<i8>,
    /// The next and the previous weapon, as long as the key for it is down.
    pub cycle: [bool; 2],
    /// Buttons of the mouse that a layer has: they neither shoot nor aim.
    pub quiet: Vec<u8>,
    /// The layers and wheels in front, the first in front of all.
    pub front: Vec<&'static str>,
}

struct Run {
    vk: u8,
    words: Vec<Word>,
    pressed: u64,
    released: Option<u64>,
}

struct Kept {
    vk: u8,
    words: Vec<What>,
    since: u64,
    /// A wheel of the game's was up since.
    opened: bool,
}

/// The keys of one player, from one frame to the next.
#[derive(Default)]
pub(crate) struct Player {
    pub activity: Option<&'static str>,
    down: HashMap<u8, u64>,
    /// Down since before the state changed: nothing until let go.
    stale: Vec<u8>,
    runs: Vec<Run>,
    kept: Vec<Kept>,
    state: Option<(Place, bool)>,
}

/// A key that keeps something open lets go of it if the game does not show it by then.
const OPENS_WITHIN: u64 = 900;

/// The names of the layers live as long as the program.
const LAYERS: [&str; 8] = ["radio", "radio_tabs", "radio_episodes", "talk", "wheel", "aim", "melee", "walk"];

fn layer_name(name: &str) -> Option<&'static str> {
    LAYERS.iter().copied().find(|known| *known == name)
}

fn is_mouse(vk: u8) -> bool {
    matches!(vk, 1 | 2 | 4..=6 | WHEEL_UP | WHEEL_DOWN)
}

/// Whether a key's line in this section in front takes the key from the game. (The mouse of a layer is the layer's, but for [aim] and [melee],
/// which are the player's own hands.)
fn layered(vk: u8, front: Option<&str>) -> bool {
    is_mouse(vk) && front.is_some_and(|name| !matches!(name, "aim" | "melee"))
}

impl Player {
    pub(crate) fn step(&mut self, map: &Map, now: u64, held: impl Fn(u8) -> bool, at: Now) -> Wants {
        let state = (at.place, at.menu);
        if self.state.replace(state).is_some_and(|before| before != state) {
            self.stale = map.keys.iter().copied().filter(|&vk| held(vk) && self.down.contains_key(&vk)).collect();
            self.runs.clear();
            self.kept.clear();
        }
        self.stale.retain(|&vk| held(vk));
        let down = |vk: u8| held(vk) && !self.stale.contains(&vk);
        // What was opened with a key and is closed again in the game.
        self.kept.retain_mut(|kept| {
            kept.opened |= at.wheel;
            at.wheel || (!kept.opened && now.saturating_sub(kept.since) < OPENS_WITHIN)
        });

        let mut layers: Vec<&'static str> = Vec::new();
        let mut front = Vec::new();
        let mut chain = Vec::new();
        // (A key of a layer can open another one.)
        for _ in 0..3 {
            let mut names: Vec<&'static str> = layers.iter().rev().copied().collect();
            if at.menu {
                if at.map {
                    names.push("map");
                }
            } else {
                if at.wheel && !layers.iter().any(|name| name.starts_with("radio")) {
                    names.push("wheel");
                } else if at.place == Place::Foot && !at.wheel {
                    if layers.is_empty() && at.fists {
                        names.push("melee");
                    }
                    if down(map.aim_key) {
                        names.insert(layers.len(), "aim");
                    }
                }
            }
            if !at.menu && !at.wheel && let Some(activity) = self.activity {
                names.insert(0, activity);
            }
            chain.clear();
            chain.extend(names.iter().filter_map(|name| map.sections.get(*name)));
            front = names;
            map.chain(if at.menu { "menu" } else { at.place.section() }, &mut chain);
            let mut next: Vec<&'static str> = Vec::new();
            let mut add = |name: &str| {
                if let Some(name) = layer_name(name).filter(|name| !next.contains(name)) {
                    next.push(name);
                }
            };
            self.kept.iter().flat_map(|kept| &kept.words).for_each(|what| if let What::Layer(name) = what { add(name) });
            // (A button of the mouse that was down before is left alone by [talk]: in a taxi the right one shows the driver's options.)
            let since = |vk: u8| self.down.get(&vk).copied().unwrap_or(now);
            let busy = |vk: u8| [1, 2].into_iter().any(|mouse| down(mouse) && since(mouse) < since(vk));
            for &vk in map.keys.iter().filter(|&&vk| down(vk)) {
                let words = chain.iter().find_map(|section| section.line(vk)).unwrap_or(&[]);
                words.iter().for_each(|word| match (word.when, &word.what) {
                    (When::Held, What::Layer(name)) if name != "talk" || !busy(vk) => add(name),
                    _ => {}
                });
            }
            if next == layers {
                break;
            }
            layers = next;
        }

        let mut wants = Wants { front: front.clone(), ..Wants::default() };
        // (Not every layer has a section in every file.)
        let sections: Vec<&'static str> = front.iter().copied().filter(|name| map.sections.contains_key(*name)).collect();
        for &vk in &map.keys {
            let is_down = down(vk);
            let pressed = is_down && !self.down.contains_key(&vk);
            let since = if is_down { *self.down.entry(vk).or_insert(now) } else { now };
            if !is_down && self.down.remove(&vk).is_some() {
                self.runs.iter_mut().filter(|run| run.vk == vk && run.released.is_none()).for_each(|run| run.released = Some(now));
            }
            if !is_down {
                continue;
            }
            let found = chain.iter().enumerate().find_map(|(i, section)| section.line(vk).map(|words| (i, words)));
            let words = found.map_or(&[][..], |(_, words)| words);
            let layered = found.is_some_and(|(i, _)| layered(vk, sections.get(i).copied()));
            if layered {
                wants.quiet.push(vk);
            }
            if pressed {
                if words.iter().any(|word| matches!(word.when, When::Tap(..) | When::Short(..))) {
                    let words = words.iter().filter(|word| matches!(word.when, When::Tap(..) | When::Short(..))).cloned().collect();
                    self.runs.push(Run { vk, words, pressed: now, released: None });
                }
                let toggles: Vec<What> = words.iter().filter(|word| word.when == When::Toggle).map(|word| word.what.clone()).collect();
                if !toggles.is_empty() {
                    if let Some(open) = self.kept.iter().position(|kept| kept.vk == vk) {
                        self.kept.remove(open);
                    } else {
                        self.kept.push(Kept { vk, words: toggles, since: now, opened: false });
                    }
                }
                for word in words {
                    if let What::Weapon(slot @ 1..) = word.what {
                        wants.weapon = Some(slot);
                    }
                }
            }
            // What the game reads of the key itself. In a menu a line of its own says all of it (Esc: back, and not both back and pause).
            if !layered && !(at.menu && !words.is_empty()) {
                map.native(vk).for_each(|action| wants.actions.push((action, 1.0, vk)));
            }
            for word in words {
                match word.when {
                    When::Held => wants.add(map, &word.what, vk),
                    When::Long if now.saturating_sub(since) >= u64::from(map.long) => wants.add(map, &word.what, vk),
                    _ => {}
                }
            }
        }
        self.runs.retain(|run| {
            let mut left = false;
            for word in &run.words {
                let (begun, (from, to)) = match (word.when, run.released) {
                    (When::Tap(from, to), _) => (run.pressed, (from, to)),
                    (When::Short(..), None) => {
                        left = true;
                        continue;
                    }
                    (When::Short(from, to), Some(released)) if released - run.pressed < u64::from(map.long) => (released, (from, to)),
                    _ => continue,
                };
                let passed = now.saturating_sub(begun);
                left |= passed < u64::from(to);
                if (u64::from(from)..u64::from(to)).contains(&passed) {
                    wants.add(map, &word.what, run.vk);
                }
            }
            left
        });
        for kept in &self.kept {
            kept.words.iter().for_each(|what| wants.add(map, what, kept.vk));
        }
        wants
    }
}

impl Wants {
    fn add(&mut self, map: &Map, what: &What, vk: u8) {
        match what {
            What::Action(action, value) => self.actions.push((*action, *value, vk)),
            What::Key(F15) => self.buttons |= LEFT,
            What::Key(alias) => map.native(*alias).for_each(|action| self.actions.push((action, 1.0, vk))),
            What::Weapon(slot @ (0 | -1)) => self.cycle[usize::from(*slot != 0)] = true,
            What::Pad(buttons) => self.buttons |= buttons,
            What::Stick(x, y) => self.stick = [self.stick[0] + x, self.stick[1] + y],
            What::Weapon(_) | What::Layer(_) => {}
        }
    }

    /// Whether one of the wanted actions is `action`.
    pub(crate) fn has(&self, action: u32) -> bool {
        self.actions.iter().any(|(wanted, ..)| *wanted == action)
    }

    /// What a pad presses in a menu for these keys.
    pub(crate) fn in_menu(&self, map: &Map) -> u32 {
        self.actions.iter().filter_map(|(action, ..)| map.kinds.get(action)).fold(self.buttons, |all, kind| all | kind.menu)
    }
}

#[cfg(test)]
#[path = "truekeys_tests.rs"]
pub(crate) mod tests;
