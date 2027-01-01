//! Hotkeys page: a full keyboard and mouse to see and change which key does what in the game.
//!
//! The bindings live in the game folder's `truekeys.ini` (truekeys reads it again within a
//! second, so a change applies in a running game). Only its `[native]` section is edited: each
//! line there is `Key = ACTION ACTION ...`, the game's own actions on a real key. Keys F13-F24
//! are truekeys' helper keys (other sections press them with `key:F21` and the like), so they are
//! never shown, moved or written.
use super::kit;
use super::paint::{AMBER, CYAN, DARK, LINE, PANEL, SUB, WHITE, boxy, fit};
use super::*;

pub(crate) const HK_GROUP: u32 = 1050;
pub(crate) const HK_PREV: u32 = 1060;
pub(crate) const HK_NEXT: u32 = 1061;
pub(crate) const HK_RESET: u32 = 1062;
pub(crate) const HK_CLEAR: u32 = 1063;
pub(crate) const HK_SAVE: u32 = 1064;
pub(crate) const HK_IMPORT: u32 = 1065;
pub(crate) const HK_EXPORT: u32 = 1066;
pub(crate) const HK_MORE: u32 = 1067;
/// Cycles the keyboard layouts: the built-in [`LAYOUTS`], then each file Save made.
pub(crate) const HK_LAYOUT: u32 = 1068;
/// The mouse strip: a pair of steppers (down, up) per entry of [`MOUSE`], then invert Y.
pub(crate) const HK_MOUSE: u32 = 1080;
pub(crate) const HK_INVERT: u32 = HK_MOUSE + 2 * MOUSE.len() as u32;
pub(crate) const HK_ACT: u32 = 1100;
pub(crate) const HK_KEY: u32 = 1200;
const PER_PAGE: usize = 21;
const PER_COLUMN: usize = 7;
/// Where saved keybinds go, in the launcher's folder.
const SAVED_DIR: &str = "keybinds";
/// truekeys' `[mouse]` speeds shown on the page: (key, label). truekeys reads them live.
pub(crate) const MOUSE: [(&str, &str); 3] =
    [("sensitivity", "Look"), ("aim_sensitivity", "Aiming"), ("vehicle_sensitivity", "Vehicle")];
const SENS_STEP: f32 = 0.05;
const SENS_RANGE: (f32, f32) = (0.05, 5.0);
const FILE: &str = "truekeys.ini";
const BACKUP: &str = "truekeys.ini.before-hotkeys";

pub(crate) const GROUPS: [&str; 4] = ["On foot", "Vehicle", "Menus & map", "All actions"];

/// The actions worth a name, by group: (label, the `[native]` actions that move together).
const CURATED: &[(u8, &str, &[&str])] = &[
    (0, "Jump", &["JUMP"]),
    (0, "Drop carried item", &["DROP"]),
    (0, "Sprint", &["SPRINT", "VEH_PUSHBIKE_SPRINT_ALT"]),
    (0, "Crouch / dive", &["DUCK", "DIVE"]),
    (0, "Enter vehicle", &["ENTER", "QUICK_SWAP_WEAPON", "PARACHUTE_DETACH"]),
    (0, "Take cover", &["COVER"]),
    (0, "Reload", &["RELOAD"]),
    (0, "Grab person", &["MELEE_FIRE", "MELEE_FIRE_HOLD_ON", "MELEE_GRAPPLE", "MELEE_GRAPPLE_HOLD_ON", "MELEE_GRAPPLE_AUTO_GRAB", "MELEE_GRAPPLE_RELEASE"]),
    (0, "Pick up (prompt)", &["CONTEXT_X"]),
    (0, "Shoot", &["ATTACK", "DRAW_WEAPON"]),
    (0, "Aim", &["AIM", "INTERACT_LOCKON", "MELEE_STRAFE"]),
    (0, "Weapon wheel", &["OPEN_WHEEL_MENU", "ID_34B"]),
    (0, "Quick throw", &["QUICK_THROW", "QUICK_THROW_AIM"]),
    (0, "Detonate", &["DETONATE"]),
    (0, "Special ability", &["SPECIAL_ABILITY"]),
    (0, "Look behind", &["LOOK_BEHIND"]),
    (0, "Drop weapon", &["DROP_WEAPON"]),
    (0, "Rest", &["DYNAMIC_REST_SCENARIO"]),
    (0, "Switch character", &["SWITCH_CHARACTER"]),
    (0, "Emote wheel", &["OPEN_EMOTE_WHEEL"]),
    (0, "Surrender", &["SURRENDER"]),
    (0, "Conceal weapon", &["CONCEAL_WEAPON"]),
    (0, "Photo mode", &["OPEN_PHOTO_MODE"]),
    (0, "Pocket menu", &["OPEN_POCKET_MENU"]),
    (0, "Player menu", &["PLAYER_MENU"]),
    (1, "Horn", &["VEH_HORN"]),
    (1, "Exit vehicle", &["VEH_EXIT"]),
    (1, "Brake / reverse", &["VEH_BRAKE", "VEH_CAR_BRAKE", "VEH_BOAT_BRAKE"]),
    (1, "Handbrake", &["VEH_HANDBRAKE", "VEH_HANDBRAKE_ALT"]),
    (1, "Headlights", &["VEH_HEADLIGHT_NEXT"]),
    (1, "Boost", &["VEH_CAR_BOOST"]),
    (1, "Duck in seat", &["VEH_DUCK"]),
    (1, "Auto-drive", &["VEH_AUTODRIVE_TOGGLE"]),
    (1, "Flip vehicle", &["VEHICLE_RESET"]),
    (1, "Vehicle weapon", &["VEH_ATTACK", "VEH_CAR_ATTACK", "VEH_PASSENGER_ATTACK", "VEH_FLY_ATTACK", "VEH_PLANE_ATTACK", "VEH_BOAT_ATTACK"]),
    (1, "Aim from vehicle", &["VEH_AIM", "VEH_CAR_AIM", "VEH_PASSENGER_AIM", "VEH_BOAT_AIM", "VEH_PLANE_AIM"]),
    (1, "Vehicle ability", &["VEH_QUICK_ABILITY_TAP", "VEH_QUICK_ABILITY_HOLD", "VEH_QUICK_ABILITY_HOLD_DELAYED", "VEH_QUICK_ABILITY_HOLD_TRIGGER"]),
    (1, "Radio on / off", &["VEH_RADIO_ON_OFF"]),
    (1, "Left indicator", &["VEH_INDICATOR_LEFT"]),
    (1, "Right indicator", &["VEH_INDICATOR_RIGHT"]),
    (1, "Roof", &["VEH_ROOF"]),
    (1, "Smash window", &["VEH_SMASH_WINDOW"]),
    (1, "Vehicle melee", &["VEHICLE_MELEE"]),
    (1, "Vehicle reload", &["VEH_RELOAD"]),
    (1, "Bicycle rear brake", &["VEH_PUSHBIKE_REAR_BRAKE"]),
    (1, "Vehicle jump", &["VEH_JUMP"]),
    (1, "Aircraft nose down", &["@PITCH_DOWN"]),
    (1, "Aircraft nose up", &["@PITCH_UP"]),
    (1, "Aircraft roll left", &["@ROLL_LEFT"]),
    (1, "Aircraft roll right", &["@ROLL_RIGHT"]),
    (1, "Aircraft power up", &["VEH_FLY_THROTTLE_UP", "VEH_PLANE_THROTTLE_UP"]),
    (1, "Aircraft power down", &["VEH_FLY_THROTTLE_DOWN", "VEH_PLANE_THROTTLE_DOWN"]),
    (1, "Aircraft rudder left", &["VEH_FLY_YAW_LEFT", "VEH_PLANE_YAW_LEFT"]),
    (1, "Aircraft rudder right", &["VEH_FLY_YAW_RIGHT", "VEH_PLANE_YAW_RIGHT"]),
    (1, "Vehicle dialogue", &["INTERACT_LOCKON_VEH"]),
    (1, "Weapon wheel", &["OPEN_WHEEL_MENU", "ID_34B"]),
    (2, "Map", &["MAP"]),
    (2, "Phone", &["PHONE"]),
    (2, "Radar / minimap", &["SELECT_RADAR_MODE", "MAINTAIN_RADAR_MODE", "REVEAL_HUD"]),
    (2, "Ping", &["PING"]),
    (2, "Pause", &["FRONTEND_PAUSE"]),
    (2, "Cinematic camera", &["CINEMATIC_CAM"]),
    (2, "Accept", &["FRONTEND_ACCEPT", "GAME_MENU_ACCEPT", "FRONTEND_RDOWN", "SKIP_CUTSCENE", "MAP_MENU_ACCEPT"]),
    (2, "Back", &["FRONTEND_CANCEL", "GAME_MENU_CANCEL", "FRONTEND_RRIGHT", "MAP_MENU_CANCEL"]),
    (2, "Delete", &["FRONTEND_DELETE"]),
    (2, "Next tab", &["GAME_MENU_TAB_RIGHT", "FRONTEND_RB", "GAME_MENU_TAB_RIGHT_ALT"]),
    (2, "Prev. page", &["FRONTEND_LT", "GAME_MENU_TAB_LEFT_SECONDARY"]),
    (2, "Next page", &["FRONTEND_RT", "GAME_MENU_TAB_RIGHT_SECONDARY"]),
    (2, "Invite partner (hold)", &["POI_CARD_CONTEXTUAL"]),
    (2, "Map card swap", &["POI_CARD_SWAP"]),
    (2, "Extra option", &["MAP_POI", "MAP_MENU_EXTRA_OPTION", "GAME_MENU_EXTRA_OPTION", "FRONTEND_Y", "FRONTEND_RUP"]),
    (2, "Task log", &["PLAYER_TASKLOG"]),
    (2, "Answer phone", &["PHONE_RESPOND"]),
    (2, "Option 1", &["INTERACT_OPTION1"]),
    (2, "Option 2", &["INTERACT_OPTION2"]),
    (2, "Map marker", &["FRONTEND_X", "FRONTEND_RLEFT", "GAME_MENU_OPTION", "MAP_MENU_OPTION"]),
    (2, "Menu photo mode", &["FRONTEND_PHOTO_MODE"]),
    (2, "Menu up", &["FRONTEND_UP", "FRONTEND_MAP_NAV_UP", "GAME_MENU_UP", "GAME_MENU_UP_ALT"]),
    (2, "Menu down", &["FRONTEND_DOWN", "FRONTEND_MAP_NAV_DOWN", "GAME_MENU_DOWN", "GAME_MENU_DOWN_ALT"]),
    (2, "Menu left", &["FRONTEND_LEFT", "FRONTEND_MAP_NAV_LEFT", "MAP_MENU_LEFT", "GAME_MENU_LEFT", "GAME_MENU_LEFT_ALT"]),
    (2, "Menu right", &["FRONTEND_RIGHT", "FRONTEND_MAP_NAV_RIGHT", "MAP_MENU_RIGHT", "GAME_MENU_RIGHT", "GAME_MENU_RIGHT_ALT"]),
];

/// A keyboard layout: (a [`CURATED`] label, or `+` and raw `[native]` actions; the key).
/// Applied over the file as it is, through [`rebind`], so truekeys' comments, helper keys
/// and state sections stay; actions a layout doesn't name keep their key. Each layout
/// names every key any of them moves, so picking one after another always lands the same.
pub(crate) const LAYOUTS: &[(&str, &[(&str, &str)])] = &[
    ("Huatweni", &[
        ("Enter vehicle", "F"), ("Exit vehicle", "F"), ("Horn", "V"), ("Vehicle ability", "V"),
        ("+INTERACT_LOCKON_VEH VEH_FLY_VERTICAL_FLIGHT_MODE", "E"),
        ("Quick throw", "G"), ("Detonate", "T"), ("Phone", "N"), ("Ping", "B"), ("Pocket menu", "Right"),
    ]),
    // The usual PC keys: horn on E, the camera on V, the phone on Up, sticky bombs on G.
    ("GTA V", &[
        ("Enter vehicle", "F"), ("Exit vehicle", "F"), ("Horn", "E"), ("Vehicle ability", "E"),
        ("+INTERACT_LOCKON_VEH VEH_FLY_VERTICAL_FLIGHT_MODE", "J"),
        ("Quick throw", "T"), ("Detonate", "G"), ("Phone", "Up"), ("Ping", "B"), ("Pocket menu", "Right"),
    ]),
    // Red Dead Redemption 2's PC keys: E mounts / enters and leaves, B opens the satchel.
    ("RDR2", &[
        ("Enter vehicle", "E"), ("Exit vehicle", "E"), ("Horn", "V"), ("Vehicle ability", "V"),
        ("+INTERACT_LOCKON_VEH VEH_FLY_VERTICAL_FLIGHT_MODE", "F"),
        ("Quick throw", "G"), ("Detonate", "T"), ("Phone", "Up"), ("Ping", "N"), ("Pocket menu", "B"),
    ]),
];

/// `text` with the layout's moves made.
pub(crate) fn apply_layout(text: &str, moves: &[(&str, &str)]) -> Result<String> {
    let mut text = text.to_string();
    for (what, key) in moves {
        let tokens: Vec<String> = match what.strip_prefix('+') {
            Some(raw) => raw.split_whitespace().map(str::to_string).collect(),
            None => CURATED
                .iter()
                .find(|(_, l, _)| l == what)
                .with_context(|| format!("no action named {what}"))?
                .2
                .iter()
                .map(|t| t.to_string())
                .collect(),
        };
        let binds = native(&text);
        if key_of(&binds, &tokens).is_none() {
            continue; // not in this truekeys.ini: never add an action it doesn't have
        }
        text = rebind(&text, &tokens, key)?;
    }
    Ok(text)
}

/// One action on the page: its name and the `[native]` actions it moves.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Act {
    pub label: String,
    pub tokens: Vec<String>,
}

#[derive(Default)]
pub(crate) struct HotkeyState {
    /// TrueKeys is installed: its keyboard page has the mouse settings, the list leaves them out.
    pub own_mouse: bool,
    pub group: usize,
    pub page: usize,
    pub selected: Option<usize>,
    pub info: Option<String>,
    /// The last change, shown in the line under the keyboard.
    pub note: Option<String>,
    pub text: Option<String>,
    pub problem: Option<String>,
    /// The layout last picked here: an index into [`LAYOUTS`] then the saved files.
    pub layout: Option<usize>,
}

/// truekeys' helper keys: pressed by other sections, never by the player.
fn helper(key: &str) -> bool {
    let k = key.to_ascii_uppercase();
    k.strip_prefix('F')
        .and_then(|n| n.parse::<u32>().ok())
        .is_some_and(|n| (13..=24).contains(&n))
}

fn section_of(line: &str) -> Option<String> {
    let s = line.trim();
    let inner = s.strip_prefix('[')?.split(']').next()?;
    Some(inner.split(':').next()?.trim().to_ascii_lowercase())
}

/// A binding line: (key, the words before any `#`, the comment from `#` on).
fn binding(line: &str) -> Option<(String, Vec<String>, String)> {
    let s = line.trim();
    if s.is_empty() || s.starts_with('#') || s.starts_with(';') {
        return None;
    }
    let (k, v) = s.split_once('=')?;
    let (code, comment) = match v.find('#') {
        Some(i) => (&v[..i], v[i..].trim().to_string()),
        None => (v, String::new()),
    };
    Some((
        match k.trim().to_ascii_uppercase().as_str() {
            "LMB" | "LEFTMOUSE" => "Mouse1",
            "RMB" | "RIGHTMOUSE" => "Mouse2",
            "MMB" => "Mouse3",
            _ => k.trim(),
        }.to_string(),
        code.split_whitespace().map(str::to_string).collect(),
        comment,
    ))
}

/// The line range of a section's body.
fn section(lines: &[&str], name: &str) -> Option<(usize, usize)> {
    let a = lines.iter().position(|l| section_of(l).as_deref() == Some(name))? + 1;
    let b = lines[a..]
        .iter()
        .position(|l| section_of(l).is_some())
        .map_or(lines.len(), |i| a + i);
    Some((a, b))
}

/// Every real key's actions in `[native]`, in file order.
pub(crate) fn native(text: &str) -> Vec<(String, Vec<String>)> {
    let lines: Vec<&str> = text.lines().collect();
    let Some((a, b)) = section(&lines, "native") else {
        return vec![];
    };
    let flight = section(&lines, "heli").or_else(|| section(&lines, "plane"));
    let axes = flight.into_iter().flat_map(|(start, end)| &lines[start..end])
        .filter_map(|l| binding(l))
        .filter(|(_, words, _)| words.iter().any(|w| flight_axis(w)));
    lines[a..b]
        .iter()
        .filter_map(|l| binding(l))
        .chain(axes)
        .filter(|(k, _, _)| !helper(k))
        .map(|(k, w, _)| (k, w))
        .collect()
}

/// The real key an action's first token is on.
/// A value of truekeys' `[mouse]` section.
pub(crate) fn mouse_value(text: &str, key: &str) -> Option<String> {
    section_value(text, "mouse", key)
}

fn section_value(text: &str, name: &str, key: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (start, end) = section(&lines, name)?;
    lines[start..end].iter().find_map(|l| {
        let body = l.split('#').next()?.trim();
        let (k, v) = body.split_once('=')?;
        k.trim().eq_ignore_ascii_case(key).then(|| v.trim().to_string())
    })
}

/// `text` with `key = value` in its `[mouse]` section (the line replaced, or added at the end).
pub(crate) fn set_mouse_value(text: &str, key: &str, value: &str) -> Result<String> {
    set_section_value(text, "mouse", key, value)
}

fn set_section_value(text: &str, name: &str, key: &str, value: &str) -> Result<String> {
    let nl = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (start, end) = section(&refs, name).with_context(|| format!("truekeys.ini has no [{name}] section"))?;
    let at = (start..end).find(|&i| {
        lines[i].split('#').next().and_then(|b| b.split_once('=')).is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
    });
    let line = format!("{key} = {value}");
    match at {
        Some(i) => lines[i] = line,
        None => {
            // After the section's last setting, before the blank lines that end it.
            let mut i = end;
            while i > start + 1 && lines[i - 1].trim().is_empty() {
                i -= 1;
            }
            lines.insert(i, line);
        }
    }
    let mut out = lines.join(nl);
    if text.ends_with('\n') {
        out.push_str(nl);
    }
    Ok(out)
}

pub(crate) fn key_of(binds: &[(String, Vec<String>)], tokens: &[String]) -> Option<String> {
    let first = tokens.first()?;
    binds
        .iter()
        .find(|(_, w)| w.iter().any(|t| t == first))
        .map(|(k, _)| k.clone())
}

/// What the engine itself keeps a key for, whatever truekeys.ini says (Settings, Interface).
fn reserved(cfg: &LmbConfig, key: &str) -> Option<&'static str> {
    let uses = ["opens the settings window", "shows the frame counter", "saves a screenshot"];
    rows::own_keys(cfg).iter().zip(uses).find(|(own, _)| own.eq_ignore_ascii_case(key)).map(|(_, use_)| use_)
}

/// The settings that are also in truekeys' `[mouse]`, which turns the camera where it is
/// installed: the row, its key there, and the values under both names (none: a number).
const SHARED: [(&str, &str, &[(&str, &str)]); 4] = [
    ("mouse_sens", "sensitivity", &[]),
    ("ads_sens", "aim_sensitivity", &[]),
    ("mouse_invert_y", "invert_y", &[("on", "true"), ("off", "false")]),
    ("vehicle_auto_center", "vehicle_auto_center", &[("1", "on"), ("auto", "auto"), ("0", "off")]),
];

fn shared_row(key: &str) -> &'static rows::Row {
    rows::ROWS.iter().find(|r| r.key == key).expect("a shared row")
}

fn same_value(a: &str, b: &str) -> bool {
    a.eq_ignore_ascii_case(b) || matches!((a.parse::<f32>(), b.parse::<f32>()), (Ok(a), Ok(b)) if (a - b).abs() < 1e-3)
}

/// `cfg` with truekeys' own values, where they differ. Whether any did.
fn mouse_from_keys(cfg: &mut LmbConfig, text: &str) -> bool {
    let mut changed = false;
    for (row, key, names) in SHARED {
        let Some(now) = mouse_value(text, key).filter(|v| !v.is_empty()) else { continue };
        let value = match names {
            [] if now.parse::<f32>().is_ok_and(f32::is_finite) => now.as_str(),
            _ => match names.iter().find(|(_, n)| n.eq_ignore_ascii_case(&now)) {
                Some((value, _)) => value,
                None => continue,
            },
        };
        let row = shared_row(row);
        if !same_value(&(row.get)(cfg), value) {
            (row.set)(cfg, value);
            changed = true;
        }
    }
    changed
}

/// `text` with the settings changed between `was` and `now`, or `None` when it has them.
fn mouse_to_keys(text: &str, was: &LmbConfig, now: &LmbConfig) -> Option<String> {
    let mut out = text.to_string();
    for (row, key, names) in SHARED {
        let row = shared_row(row);
        let value = (row.get)(now);
        if same_value(&value, &(row.get)(was)) {
            continue;
        }
        let value = names.iter().find(|(v, _)| *v == value).map_or(value, |(_, n)| (*n).to_string());
        if mouse_value(&out, key).is_none_or(|v| !same_value(&v, &value)) {
            out = set_mouse_value(&out, key, &value).ok()?;
        }
    }
    (out != text).then_some(out)
}

// DROP shares Space with jump and both pickup actions in the stock file.
// Moving it must never move those actions or displace another binding.
fn validate_drop_key(text: &str, key: &str) -> Result<()> {
    if !key.eq_ignore_ascii_case("Space") {
        ensure!(
            !native(text).iter().any(|(k, words)| {
                k.eq_ignore_ascii_case(key) && words.iter().any(|w| w != "DROP")
            }) && layered(text, key).is_empty(),
            "Choose an unused key for Drop carried item, or Space to restore the default"
        );
    }
    Ok(())
}

/// What a state section does with `key` on top of its native actions, and when: truekeys' own
/// uses, which this page does not move. An action put on such a key happens together with it.
pub(crate) fn layered(text: &str, key: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut sec = String::new();
    for l in text.lines() {
        if let Some(s) = section_of(l) {
            sec = s;
            continue;
        }
        if matches!(sec.as_str(), "native" | "options" | "mouse" | "groups") {
            continue;
        }
        if let Some((k, w, _)) = binding(l)
            && k.eq_ignore_ascii_case(key)
            && !w.is_empty()
        {
            let what = w.iter().find_map(|w| layered_use(w)).unwrap_or("more");
            let when = match sec.as_str() {
                "common" => "always",
                "foot" => "on foot",
                "aim" => "while aiming",
                "melee" => "with empty hands",
                "wheel" => "in the weapon wheel",
                "vehicle" => "driving",
                "passenger" => "as a passenger",
                "menu" => "in menus",
                "map" => "on the map",
                other => other,
            };
            let line = format!("{what} ({when})");
            if !out.contains(&line) {
                out.push(line);
            }
        }
    }
    out
}

fn layered_use(word: &str) -> Option<&'static str> {
    let has = |t: &str| word.contains(t);
    Some(match () {
        _ if has("key:F23") => "hit, kick doors in",
        _ if has("key:F22") => "interact, loot",
        _ if has("key:F21") => "pick up",
        _ if has("key:F20") => "camera view",
        _ if has("key:F19") => "aim down the sight",
        _ if has("key:F17") || has("key:F18") => "zoom",
        _ if has("key:F16") => "switch shoulder",
        _ if has("key:F15") => "radio",
        _ if has("key:Tab") => "holster",
        _ if has("key:C") => "look behind",
        _ if has("key:Esc") => "pause",
        _ if has("weapon:") => "weapon slot",
        _ if has("LOCKON_POS") => "greet, yes",
        _ if has("LOCKON_NEG") => "taunt, no",
        _ if has("ACCELERATE") => "accelerate",
        _ if has("@LS_") => "walk",
        _ if has("@STEER") => "steer",
        _ => return None,
    })
}

/// Moves `tokens` to `key` in `[native]`: off every real key they are on (a line left with no
/// action goes), onto `key`'s first line (or a new line at the section's end).
fn flight_axis(word: &str) -> bool {
    matches!(word, "@PITCH_DOWN" | "@PITCH_UP" | "@ROLL_LEFT" | "@ROLL_RIGHT")
}

pub(crate) fn rebind(text: &str, tokens: &[String], key: &str) -> Result<String> {
    if let Some(option) = tokens.first().and_then(|s| s.strip_prefix("option:")) {
        ensure!(key == "off" || key.strip_prefix('F').and_then(|n| n.parse::<u8>().ok()).is_some_and(|n| (2..=12).contains(&n) && n != 4),
            "Use a free function key, or click the current key again to turn it off");
        if key != "off" {
            ensure!(!native(text).iter().any(|(k, _)| k.eq_ignore_ascii_case(key)) && layered(text, key).is_empty(),
                "{key} has a game action");
            for (name, _, default) in SHORTCUTS {
                if name != option && section_value(text, "options", name).as_deref().unwrap_or(default).eq_ignore_ascii_case(key) {
                    anyhow::bail!("{key} already has a shortcut");
                }
            }
        }
        return set_section_value(text, "options", option, key);
    }
    if let Some((name, sequence)) = tokens.first().and_then(|s| s.strip_prefix('#')).and_then(|s| s.split_once(':')) {
        let lines: Vec<_> = text.lines().collect();
        let (a, b) = section(&lines, name).context("Missing shortcut section")?;
        let words: Vec<_> = sequence.split_whitespace().map(str::to_owned).collect();
        let mut source = None;
        for i in a..b {
            if let Some((k, row, _)) = binding(lines[i]) {
                ensure!(!k.eq_ignore_ascii_case(key), "{key} is already used in {name}");
                if row == words {
                    ensure!(source.is_none(), "This shortcut has several keys in {name}");
                    source = Some(i);
                }
            }
        }
        ensure!(!helper(key), "Choose a physical key");
        let i = source.context("Shortcut has changed")?;
        let mut out: Vec<_> = text.split_inclusive('\n').map(str::to_owned).collect();
        let (_, right) = out[i].split_once('=').context("Missing shortcut")?;
        out[i] = format!("{key} ={right}");
        return Ok(out.concat());
    }
    if tokens.len() == 1 && flight_axis(&tokens[0]) {
        let mut result = text.to_owned();
        for name in ["heli", "plane"] {
            if section(&result.lines().collect::<Vec<_>>(), name).is_some() {
                result = rebind_section(&result, tokens, key, name)?;
            }
        }
        return Ok(result);
    }
    let moved = rebind_section(text, tokens, key, "native")?;
    let Some(action) = tokens.first().map(String::as_str) else { return Ok(moved) };
    // Menu shortcuts are aliases of physical keys. Keep them on their action through swaps.
    let aliases: &[&str] = match action {
        "FRONTEND_ACCEPT" => &["Enter", "Mouse1"],
        "FRONTEND_CANCEL" => &["Esc", "Backspace", "Mouse2"],
        "GAME_MENU_TAB_RIGHT" => &["Mouse5"],
        "MAP_POI" => &["Tab"],
        "FRONTEND_X" => &["Mouse3"],
        "FRONTEND_UP" => &["WheelUp"],
        "FRONTEND_DOWN" => &["WheelDown"],
        "AIM" | "OPEN_WHEEL_MENU" => &[],
        _ => return Ok(moved),
    };
    if action == "AIM" && !moved.lines().any(|line| binding(line).is_some_and(|(k, ..)| k == "aim_key")) {
        let newline = if moved.contains("\r\n") { "\r\n" } else { "\n" };
        if let Some(header) = moved.lines().find(|line| section_of(line).as_deref() == Some("options")) {
            return Ok(moved.replacen(header, &format!("{header}{newline}aim_key = {key}"), 1));
        }
        return Ok(format!("[options]{newline}aim_key = {key}{newline}{moved}"));
    }
    let old = key_of(&native(text), tokens).unwrap_or_default();
    let mut section = String::new();
    let mut out = String::new();
    for line in moved.split_inclusive('\n') {
        if let Some(name) = section_of(line) {
            section = name;
        } else if let Some((name, words, comment)) = binding(line) {
            let option = section == "options" && action == "AIM" && name == "aim_key";
            let alias = matches!(section.as_str(), "menu" | "map")
                && aliases.iter().any(|a| a.eq_ignore_ascii_case(&name))
                && words == [format!("key:{old}")];
            let holster = section == "foot" && action == "OPEN_WHEEL_MENU" && words == [format!("tap:key:{old}")];
            if option || alias || holster {
                let value = if option { key.to_owned() } else if holster { format!("tap:key:{key}") } else { format!("key:{key}") };
                out.push_str(&format_line(&name, &[value], &comment));
                out.push_str(&line[line.trim_end_matches(['\r', '\n']).len()..]);
                continue;
            }
        }
        out.push_str(line);
    }
    Ok(out)
}

fn rebind_section(text: &str, tokens: &[String], key: &str, name: &str) -> Result<String> {
    let eol = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let (a, b) = section(&refs, name).context("truekeys.ini has no such section")?;
    ensure!(!helper(key), "{key} is one of truekeys' helper keys");
    let mut drop = vec![];
    for i in a..b {
        let Some((k, words, comment)) = binding(&lines[i]) else {
            continue;
        };
        if helper(&k) || !words.iter().any(|w| tokens.contains(w)) {
            continue;
        }
        let kept: Vec<String> = words.into_iter().filter(|w| !tokens.contains(w)).collect();
        if kept.is_empty() {
            drop.push(i);
        } else {
            lines[i] = format_line(&k, &kept, &comment);
        }
    }
    let target = (a..b).find(|&i| {
        !drop.contains(&i)
            && binding(&lines[i]).is_some_and(|(k, _, _)| k.eq_ignore_ascii_case(key))
    });
    match target {
        Some(i) => {
            let (k, mut words, comment) = binding(&lines[i]).unwrap();
            for t in tokens {
                if !words.contains(t) {
                    words.push(t.clone())
                }
            }
            lines[i] = format_line(&k, &words, &comment);
        }
        None => {
            let mut at = b;
            while at > a && lines[at - 1].trim().is_empty() {
                at -= 1;
            }
            lines.insert(
                at,
                format_line(key, tokens, "# set in Huatweni Launcher"),
            );
        }
    }
    for i in drop.into_iter().rev() {
        lines.remove(i);
    }
    let mut out = lines.join(eol);
    if text.ends_with('\n') {
        out.push_str(eol)
    }
    Ok(out)
}

fn format_line(key: &str, words: &[String], comment: &str) -> String {
    let mut s = format!("{key} = {}", words.join(" "));
    if !comment.is_empty() {
        s.push_str("   ");
        s.push_str(comment);
    }
    s
}

fn pretty(token: &str) -> String {
    let (head, rest) = [
        ("VEH_", "Vehicle: "),
        ("VEHICLE_", "Vehicle: "),
        ("FRONTEND_", "Menu: "),
        ("GAME_MENU_", "In-game menu: "),
        ("MAP_MENU_", "Map: "),
        ("MINIGAME_", "Minigame: "),
        ("MELEE_", "Melee: "),
        ("PARACHUTE_", "Parachute: "),
        ("INTERACT_", "Interact: "),
        ("PHONE_", "Phone: "),
        ("SHOP_", "Shop: "),
    ]
    .iter()
    .find_map(|(p, n)| token.strip_prefix(p).map(|r| (*n, r)))
    .unwrap_or(("", token));
    let mut s = rest.replace('_', " ").to_ascii_lowercase();
    if let Some(c) = s.get(0..1) {
        let up = c.to_ascii_uppercase();
        s.replace_range(0..1, &up);
    }
    format!("{head}{s}")
}

/// The actions of a group, with every curated action that is in the file.
pub(crate) fn actions(binds: &[(String, Vec<String>)], group: usize) -> Vec<Act> {
    let present = |t: &str| binds.iter().any(|(_, w)| w.iter().any(|x| x == t));
    if group < 3 {
        return CURATED
            .iter()
            .filter(|(g, _, t)| *g as usize == group && present(t[0]))
            .map(|(_, l, t)| Act {
                label: l.to_string(),
                tokens: t.iter().map(|s| s.to_string()).collect(),
            })
            .collect();
    }
    let mut all: Vec<String> = binds.iter().flat_map(|(_, w)| w.clone()).collect();
    all.sort();
    all.dedup();
    all.into_iter()
        .filter(|t| !t.contains('*') && !t.starts_with('@') && !t.contains(':'))
        .map(|t| Act {
            label: pretty(&t),
            tokens: vec![t],
        })
        .collect()
}

const SHORTCUTS: [(&str, &str, &str); 4] = [
    ("neural_key", "Neural rendering", "F3"),
    ("cursor_key", "Release mouse", "F6"),
    ("first_person_key", "First person", "F7"),
    ("center_key", "Camera auto-center", "F8"),
];

// A timed sequence must move as one binding, with its timing and section intact.
// These tokens exist only in the editor. The helper keys stay in [native].
fn contextual(text: &str, binds: &mut Vec<(String, Vec<String>)>, acts: &mut Vec<Act>) {
    for (name, label, default) in SHORTCUTS {
        let token = format!("option:{name}");
        let key = section_value(text, "options", name).unwrap_or_else(|| default.to_owned());
        binds.push((key, vec![token.clone()]));
        acts.push(Act { label: label.to_owned(), tokens: vec![token] });
    }
    let mut section = String::new();
    for line in text.lines() {
        if let Some(name) = section_of(line) {
            section = name;
            continue;
        }
        let Some((key, words, _)) = binding(line) else { continue };
        let Some(first) = words.first() else { continue };
        let action = match (section.as_str(), first.as_str()) {
            ("foot", "@LS_UP") => "Walk forward",
            ("foot", "@LS_DOWN") => "Walk backward",
            ("foot", "@LS_LEFT") => "Walk left",
            ("foot", "@LS_RIGHT") => "Walk right",
            ("foot", "weapon:prev") => "Previous weapon slot",
            ("foot", "weapon:next") => "Next weapon slot",
            ("foot", "weapon:1") => "Weapon slot 1",
            ("foot", "weapon:2") => "Weapon slot 2",
            ("foot", "weapon:3") => "Weapon slot 3",
            ("foot", "weapon:4") => "Weapon slot 4",
            ("foot", "weapon:5") => "Weapon slot 5",
            ("foot", "weapon:6") => "Weapon slot 6",
            ("foot", "weapon:7") => "Weapon slot 7",
            ("foot", "weapon:8") => "Weapon slot 8",
            ("foot", "weapon:9") => "Weapon slot 9",
            ("foot", "INTERACT_LOCKON_POS") => "Positive reply",
            ("foot", "INTERACT_LOCKON_NEG") => "Negative reply",
            ("talk", "tap:INTERACT_LOCKON_POS") => "Vehicle positive reply",
            ("talk", "tap:INTERACT_LOCKON_NEG") => "Vehicle negative reply",
            ("vehicle", "@STEER_LEFT") => "Steer left",
            ("vehicle", "@STEER_RIGHT") => "Steer right",
            ("vehicle", _) if words.iter().any(|w| w.starts_with("VEH_CAR_ACCELERATE")) => "Vehicle accelerator",
            ("vehicle", "VEH_SELECT_PREV_WEAPON") => "Vehicle previous weapon",
            ("vehicle", "VEH_SELECT_NEXT_WEAPON") => "Vehicle next weapon",
            ("bicycle", "VEH_PUSHBIKE_PEDAL") => "Bicycle pedal",
            ("car", "VEH_ARTICULATED_ARM_MOVE_UD*-1") => "Vehicle arm up",
            ("car", "VEH_ARTICULATED_ARM_MOVE_UD") => "Vehicle arm down",
            ("boat", "LOCKPICK_LEFT_LR*-1") => "Boat steer left",
            ("boat", "LOCKPICK_LEFT_LR") => "Boat steer right",
            ("pool_ball", "MINIGAME_POOL_REPOSITION_CUE_BALL_UD*-1") => "Pool ball up",
            ("pool_ball", "MINIGAME_POOL_REPOSITION_CUE_BALL_UD") => "Pool ball down",
            ("pool_ball", "MINIGAME_POOL_REPOSITION_CUE_BALL_LR*-1") => "Pool ball left",
            ("pool_ball", "MINIGAME_POOL_REPOSITION_CUE_BALL_LR") => "Pool ball right",
            ("foot", _) if words.iter().any(|w| w.ends_with("key:F21")) => "Pick up / interact",
            ("foot", "key:F22") => "Interact",
            ("aim", "key:F16") => "Switch shoulder",
            ("aim", "key:F17") => "Scope zoom in",
            ("aim", "key:F18") => "Scope zoom out",
            ("aim", "key:F19") => "Aim down sight",
            ("common", "key:F14") => "Focus",
            ("menu", "key:F13") => "Previous menu tab",
            ("wheel", "tap:HUD_QUICK_SELECT_PREV_ITEM") => "Wheel previous item",
            ("wheel", "tap:HUD_QUICK_SELECT_NEXT_ITEM") => "Wheel next item",
            ("wheel", "tap:HUD_QUICK_SELECT_QUICK_USE_RDOWN") => "Wheel equip / modify",
            ("wheel", "tap:HUD_QUICK_SELECT_QUICK_USE_PRIMARY") => "Wheel primary use",
            ("wheel", "tap:HUD_QUICK_SELECT_QUICK_USE_SECONDARY") => "Wheel secondary use",
            ("wheel", "tap:HUD_QUICK_SELECT_NEXT_WHEEL") => "Wheel next page",
            ("vehicle", "toggle:key:F15") => "Vehicle radio",
            ("radio", "HUD_QUICK_SELECT_AUDIO_SELECTION_PREV") => "Radio previous station",
            ("radio", "HUD_QUICK_SELECT_AUDIO_SELECTION_NEXT") => "Radio next station",
            ("radio", "tap:HUD_QUICK_SELECT_QUICK_USE_RDOWN") => "Radio on / off",
            ("radio", "tap:HUD_QUICK_SELECT_QUICK_USE_PRIMARY") => "Radio episodes",
            ("radio", "layer:radio_tabs") => "Radio tabs",
            _ => continue,
        };
        let token = format!("#{}:{}", section, words.join(" "));
        if acts.iter().any(|a| a.tokens.first() == Some(&token)) { continue }
        binds.push((key, vec![token.clone()]));
        acts.push(Act { label: action.into(), tokens: vec![token] });
    }
}

// A plane can share keys with a car. Moving its throttle must never move the brake.
fn same_context(a: &Act, b: &Act) -> bool {
    let flight = |act: &Act| act.label.starts_with("Aircraft ");
    let menu = |act: &Act| act.tokens.iter().any(|t| t.starts_with("GAME_MENU_")
        || t.starts_with("POI_CARD_") || t.starts_with("MAP_MENU_") || (t.starts_with("FRONTEND_") && t != "FRONTEND_PAUSE"));
    flight(a) == flight(b) && menu(a) == menu(b)
}

/// A key on the drawing: its name in truekeys.ini, its cap, and where it is (key units).
pub(crate) struct Cap {
    pub name: &'static str,
    pub cap: &'static str,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

pub(crate) fn layout() -> Vec<Cap> {
    let mut v = vec![];
    let mut row = |y: f32, x0: f32, keys: &[(&'static str, &'static str, f32)]| {
        let mut x = x0;
        for &(name, cap, w) in keys {
            if !name.is_empty() {
                v.push(Cap { name, cap, x, y, w, h: 1. });
            }
            x += w;
        }
    };
    row(0., 0., &[
        ("Esc", "Esc", 1.), ("", "", 1.),
        ("F1", "F1", 1.), ("F2", "F2", 1.), ("F3", "F3", 1.), ("F4", "F4", 1.), ("", "", 0.5),
        ("F5", "F5", 1.), ("F6", "F6", 1.), ("F7", "F7", 1.), ("F8", "F8", 1.), ("", "", 0.5),
        ("F9", "F9", 1.), ("F10", "F10", 1.), ("F11", "F11", 1.), ("F12", "F12", 1.),
    ]);
    let y = 1.25;
    row(y, 0., &[
        ("Grave", "`", 1.), ("1", "1", 1.), ("2", "2", 1.), ("3", "3", 1.), ("4", "4", 1.),
        ("5", "5", 1.), ("6", "6", 1.), ("7", "7", 1.), ("8", "8", 1.), ("9", "9", 1.),
        ("0", "0", 1.), ("Minus", "-", 1.), ("Equals", "=", 1.), ("Backspace", "Backspace", 2.),
    ]);
    row(y + 1., 0., &[
        ("Tab", "Tab", 1.5), ("Q", "Q", 1.), ("W", "W", 1.), ("E", "E", 1.), ("R", "R", 1.),
        ("T", "T", 1.), ("Y", "Y", 1.), ("U", "U", 1.), ("I", "I", 1.), ("O", "O", 1.),
        ("P", "P", 1.), ("LBracket", "[", 1.), ("RBracket", "]", 1.), ("Backslash", "\\", 1.5),
    ]);
    row(y + 2., 0., &[
        ("CapsLock", "Caps", 1.75), ("A", "A", 1.), ("S", "S", 1.), ("D", "D", 1.),
        ("F", "F", 1.), ("G", "G", 1.), ("H", "H", 1.), ("J", "J", 1.), ("K", "K", 1.),
        ("L", "L", 1.), ("Semicolon", ";", 1.), ("Quote", "'", 1.), ("Enter", "Enter", 2.25),
    ]);
    row(y + 3., 0., &[
        ("LShift", "Shift", 2.25), ("Z", "Z", 1.), ("X", "X", 1.), ("C", "C", 1.),
        ("V", "V", 1.), ("B", "B", 1.), ("N", "N", 1.), ("M", "M", 1.), ("Comma", ",", 1.),
        ("Period", ".", 1.), ("Slash", "/", 1.), ("RShift", "Shift", 2.75),
    ]);
    row(y + 4., 0., &[
        ("LCtrl", "Ctrl", 1.5), ("", "", 1.25), ("LAlt", "Alt", 1.25), ("Space", "Space", 6.),
        ("RAlt", "Alt", 1.25), ("", "", 1.25), ("RCtrl", "Ctrl", 1.5),
    ]);
    // Navigation cluster and arrows.
    let nx = 15.25;
    row(0., nx, &[("Pause", "Pause", 1.25)]);
    row(y, nx, &[("Insert", "Ins", 1.), ("Home", "Home", 1.12), ("PageUp", "PgUp", 1.)]);
    row(y + 1., nx, &[("Delete", "Del", 1.), ("End", "End", 1.12), ("PageDown", "PgDn", 1.)]);
    row(y + 3., nx + 1.06, &[("Up", "↑", 1.)]);
    row(y + 4., nx, &[("Left", "←", 1.), ("Down", "↓", 1.12), ("Right", "→", 1.)]);
    // Number pad.
    let px = 18.5;
    row(y, px + 1., &[("NumDiv", "/", 1.), ("NumMul", "*", 1.), ("NumSub", "-", 1.)]);
    row(y + 1., px, &[("Num7", "7", 1.), ("Num8", "8", 1.), ("Num9", "9", 1.)]);
    row(y + 2., px, &[("Num4", "4", 1.), ("Num5", "5", 1.), ("Num6", "6", 1.)]);
    row(y + 3., px, &[("Num1", "1", 1.), ("Num2", "2", 1.), ("Num3", "3", 1.)]);
    row(y + 4., px, &[("Num0", "0", 2.), ("NumDecimal", ".", 1.)]);
    // Mouse.
    let mx = 23.;
    row(y, mx, &[("Mouse1", "\u{e001}", 1.25), ("Mouse3", "\u{e003}", 1.), ("Mouse2", "\u{e002}", 1.25)]);
    row(y + 1., mx, &[("WheelUp", "Wheel ↑", 3.5)]);
    row(y + 2., mx, &[("WheelDown", "Wheel ↓", 3.5)]);
    row(y + 3., mx, &[("Mouse4", "Back", 1.75), ("Mouse5", "Fwd", 1.75)]);
    v.push(Cap { name: "NumAdd", cap: "+", x: px + 3., y: y + 1., w: 1., h: 2. });
    v
}

/// The name truekeys gives a pressed key: it goes by what the key types, like Windows, and tells
/// the left and right Shift, Ctrl and Alt apart. `scan` and `ext` are the message's. Esc has none
/// here: it lets go of the picked action.
pub(crate) fn key_name(vk: u32, scan: u8, ext: bool) -> Option<&'static str> {
    let names: (u32, &[&'static str]) = match vk {
        0x30..=0x39 => (0x30, &["0", "1", "2", "3", "4", "5", "6", "7", "8", "9"]),
        0x41..=0x5a => (0x41, &["A", "B", "C", "D", "E", "F", "G", "H", "I", "J", "K", "L", "M", "N", "O", "P", "Q", "R",
            "S", "T", "U", "V", "W", "X", "Y", "Z"]),
        0x60..=0x6f => (0x60, &["Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9", "NumMul",
            "NumAdd", "", "NumSub", "NumDecimal", "NumDiv"]),
        0x70..=0x7b => (0x70, &["F1", "F2", "F3", "F4", "F5", "F6", "F7", "F8", "F9", "F10", "F11", "F12"]),
        0x20..=0x28 => (0x20, &["Space", "PageUp", "PageDown", "End", "Home", "Left", "Up", "Right", "Down"]),
        0xba..=0xc0 => (0xba, &["Semicolon", "Equals", "Comma", "Minus", "Period", "Slash", "Grave"]),
        0xdb..=0xde => (0xdb, &["LBracket", "Backslash", "RBracket", "Quote"]),
        0x08 => (0x08, &["Backspace"]),
        0x09 => (0x09, &["Tab"]),
        0x0d if !ext => (0x0d, &["Enter"]),
        0x10 => (0x10, if scan == 0x36 { &["RShift"] } else { &["LShift"] }),
        0x11 => (0x11, if ext { &["RCtrl"] } else { &["LCtrl"] }),
        0x12 => (0x12, if ext { &["RAlt"] } else { &["LAlt"] }),
        0x13 => (0x13, &["Pause"]),
        0x14 => (0x14, &["CapsLock"]),
        0x2d => (0x2d, &["Insert"]),
        0x2e => (0x2e, &["Delete"]),
        _ => return None,
    };
    names.1.get((vk - names.0) as usize).copied().filter(|n| !n.is_empty())
}

impl AppState {
    /// An action is picked and the next key pressed is for it.
    pub(crate) fn waits_for_key(&self) -> bool {
        self.page == Page::Hotkeys && self.hk.selected.is_some() && self.search.is_none() && self.menu.is_none()
    }
    /// The key pressed for the picked action: the same as a click on that key.
    pub(crate) fn hk_bind(&mut self, name: &str) -> Result<()> {
        if !self.waits_for_key() {
            return Ok(());
        }
        match layout().iter().position(|c| c.name == name) {
            Some(i) => self.hk_activate(HK_KEY + i as u32),
            None => Ok(()),
        }
    }
    fn hk_dir(&self) -> Option<PathBuf> {
        self.game.as_ref()?.parent().map(Path::to_path_buf)
    }
    pub(crate) fn hk_load(&mut self) {
        self.hk.problem = None;
        self.hk.text = None;
        let Some(dir) = self.hk_dir() else {
            self.hk.problem = Some("Choose your game folder first (Settings, Tools).".into());
            return;
        };
        match std::fs::read_to_string(dir.join(FILE)) {
            Ok(t) => self.hk.text = Some(t),
            Err(_) => {
                self.hk.problem =
                    Some("truekeys isn't installed in the game folder, so keys can't be changed here.".into())
            }
        }
    }
    fn hk_write(&mut self, text: String) -> Result<()> {
        let dir = self.hk_dir().context("No game folder")?;
        let path = dir.join(FILE);
        let backup = dir.join(BACKUP);
        if !backup.exists() {
            std::fs::copy(&path, &backup).context("Could not back up truekeys.ini")?;
        }
        let text = larp_launcher::truekeys::settle(&text).unwrap_or(text);
        std::fs::write(&path, &text).context("Could not save truekeys.ini")?;
        self.hk.text = Some(text);
        self.mouse_settings_from_keys();
        Ok(())
    }
    /// truekeys' file, where it is installed and not switched off.
    pub(super) fn keys_file(&self) -> Option<PathBuf> {
        let off = self.cfg.overrides.get("LARP_TRUEKEYS").is_some_and(|v| v.trim() == "0");
        let dir = self.hk_dir().filter(|dir| !off && dir.join("amd_fidelityfx_loader_xbox_original.dll").is_file())?;
        Some(dir.join(FILE)).filter(|path| path.is_file())
    }
    /// The mouse settings truekeys has go into ours: the Hotkeys page, the game and the player
    /// change its file, and it is what the camera follows. Not over an edit that is not saved.
    pub(crate) fn mouse_settings_from_keys(&mut self) {
        if !self.writable() || self.launch.is_some() || self.pending.is_some() || self.cfg != self.saved {
            return;
        }
        let Some(text) = self.keys_file().and_then(|path| std::fs::read_to_string(path).ok()) else { return };
        let mut cfg = self.cfg.clone();
        if !mouse_from_keys(&mut cfg, &text) {
            return;
        }
        match store::save_lmb(&self.root, &cfg, "Mouse settings as in truekeys.ini") {
            Ok(_) => {
                self.saved = cfg.clone();
                self.cfg = cfg;
                self.stamp = file_stamp(&self.root);
            }
            Err(e) => self.log(&format!("Mouse settings of truekeys not kept: {e:#}")),
        }
    }
    /// What was changed in ours goes to truekeys.
    pub(crate) fn mouse_settings_to_keys(&mut self, was: &LmbConfig) {
        let Some(path) = self.keys_file() else { return };
        let new = std::fs::read_to_string(&path).ok().and_then(|text| mouse_to_keys(&text, was, &self.cfg));
        if let Some(new) = new
            && let Err(e) = self.hk_write(new)
        {
            self.log(&format!("truekeys.ini did not take the mouse settings: {e:#}"));
        }
    }
    /// Where Import starts: the keybinds Save put in the launcher's folder.
    pub(crate) fn keybinds_dir(&self) -> PathBuf {
        self.root.join(SAVED_DIR)
    }
    /// Puts the keybinds of `path` in the game, after checking it is a truekeys file.
    pub(crate) fn import_keys(&mut self, path: &Path) -> Result<()> {
        let text = std::fs::read_to_string(path).context("Could not read that file")?;
        let lines: Vec<&str> = text.lines().collect();
        ensure!(
            section(&lines, "native").is_some() && !native(&text).is_empty(),
            "That file has no truekeys keybinds ([native] section)"
        );
        let dir = self.hk_dir().context("No game folder")?;
        if let Some(now) = &self.hk.text {
            std::fs::write(dir.join("truekeys.ini.before-import"), now).context("Could not back up truekeys.ini")?;
        }
        self.hk_write(text)?;
        self.hk.selected = None;
        self.hk.info = None;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.hk.note = Some(format!("Imported {name} · the old keys are in truekeys.ini.before-import"));
        Ok(())
    }
    /// Writes the game's keybinds to `path`.
    pub(crate) fn export_keys(&mut self, path: &Path) -> Result<()> {
        let text = self.hk.text.clone().context("truekeys.ini not loaded")?;
        std::fs::write(path, text).context("Could not write that file")?;
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        self.hk.note = Some(format!("Exported to {name}"));
        Ok(())
    }
    /// The keybinds Save made, oldest first.
    fn saved_layouts(&self) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(self.keybinds_dir())
            .map(|d| {
                d.flatten()
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("ini")))
                    .collect()
            })
            .unwrap_or_default();
        v.sort();
        v
    }
    fn layout_name(&self, i: usize) -> String {
        match LAYOUTS.get(i) {
            Some((name, _)) => (*name).to_string(),
            None => self
                .saved_layouts()
                .get(i - LAYOUTS.len())
                .and_then(|p| p.file_stem())
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "Layout".into()),
        }
    }
    fn next_layout(&mut self) -> Result<()> {
        let saved = self.saved_layouts();
        let n = LAYOUTS.len() + saved.len();
        let i = self.hk.layout.map_or(0, |i| (i + 1) % n);
        match LAYOUTS.get(i) {
            Some((name, moves)) => {
                let text = self.hk.text.clone().context("truekeys.ini not loaded")?;
                let text = apply_layout(&text, moves)?;
                self.hk_write(text)?;
                self.hk.note = Some(format!("{name} keys on · Undo puts back the keys from before this launcher changed them"));
            }
            None => self.import_keys(&saved[i - LAYOUTS.len()])?,
        }
        self.hk.layout = Some(i);
        self.hk.selected = None;
        self.hk.info = None;
        Ok(())
    }
    fn hk_actions(&self) -> (Vec<(String, Vec<String>)>, Vec<Act>) {
        let text = self.hk.text.as_deref().unwrap_or_default();
        let mut binds = native(text);
        let mut acts = actions(&binds, self.hk.group);
        if self.hk.group == 3 {
            contextual(text, &mut binds, &mut acts);
            acts.sort_by(|a, b| a.label.cmp(&b.label));
        }
        (binds, acts)
    }
    pub(crate) fn hk_activate(&mut self, id: u32) -> Result<()> {
        match id {
            HK_GROUP..HK_PREV => {
                self.hk.group = (id - HK_GROUP) as usize;
                self.hk.page = 0;
                self.hk.selected = None;
                self.hk.info = None;
            }
            HK_PREV => self.hk.page = self.hk.page.saturating_sub(1),
            HK_NEXT => {
                let n = self.hk_actions().1.len();
                if (self.hk.page + 1) * PER_PAGE < n {
                    self.hk.page += 1
                }
            }
            HK_CLEAR => {
                self.hk.selected = None;
                self.hk.info = None;
            }
            HK_SAVE => {
                let text = self.hk.text.clone().context("truekeys.ini not loaded")?;
                let dir = self.root.join(SAVED_DIR);
                std::fs::create_dir_all(&dir).context("Could not make the keybinds folder")?;
                let stamp = time::OffsetDateTime::now_utc();
                let name = format!(
                    "keybinds-{:04}-{:02}-{:02}-{:02}{:02}{:02}.ini",
                    stamp.year(),
                    u8::from(stamp.month()),
                    stamp.day(),
                    stamp.hour(),
                    stamp.minute(),
                    stamp.second()
                );
                std::fs::write(dir.join(&name), text).context("Could not save the keybinds")?;
                self.hk.note = Some(format!("Saved as {SAVED_DIR}\\{name} · Import brings it back"));
            }
            HK_MORE => self.goto(Page::Controls),
            HK_LAYOUT => self.next_layout()?,
            HK_INVERT => {
                let text = self.hk.text.clone().context("truekeys.ini not loaded")?;
                let on = mouse_value(&text, "invert_y").is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
                let text = set_mouse_value(&text, "invert_y", if on { "false" } else { "true" })?;
                self.hk_write(text)?;
                self.hk.note = Some(format!("Saved: invert Y {}", if on { "off" } else { "on" }));
            }
            HK_MOUSE..HK_INVERT => {
                let n = (id - HK_MOUSE) as usize;
                let (key, name) = MOUSE[n / 2];
                let text = self.hk.text.clone().context("truekeys.ini not loaded")?;
                let now = mouse_value(&text, key).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
                let step = if n % 2 == 0 { -SENS_STEP } else { SENS_STEP };
                let next = ((now + step) / SENS_STEP).round() * SENS_STEP;
                let next = next.clamp(SENS_RANGE.0, SENS_RANGE.1);
                let text = set_mouse_value(&text, key, &format!("{next:.2}"))?;
                self.hk_write(text)?;
                self.hk.note = Some(format!("Saved: {name} sensitivity {next:.2}"));
            }
            HK_RESET => {
                let dir = self.hk_dir().context("No game folder")?;
                let backup = dir.join(BACKUP);
                ensure!(backup.exists(), "Nothing to undo: no key was changed here");
                std::fs::copy(&backup, dir.join(FILE)).context("Could not restore truekeys.ini")?;
                self.hk_load();
                self.hk.selected = None;
                self.hk.info = None;
                self.hk.note = Some("Keys put back as they were before this launcher changed them".into());
            }
            HK_ACT..HK_KEY => {
                let i = self.hk.page * PER_PAGE + (id - HK_ACT) as usize;
                self.hk.selected = if self.hk.selected == Some(i) { None } else { Some(i) };
                self.hk.info = None;
            }
            _ => {
                let caps = layout();
                let Some(cap) = caps.get((id - HK_KEY) as usize) else {
                    return Ok(());
                };
                let (binds, acts) = self.hk_actions();
                let Some(i) = self.hk.selected.filter(|i| *i < acts.len()) else {
                    self.hk.info = Some(cap.name.to_string());
                    return Ok(());
                };
                if let Some(use_) = reserved(&self.cfg, cap.name) {
                    anyhow::bail!("{} {use_} in the game. Choose another key", cap.cap);
                }
                let act = &acts[i];
                let old = key_of(&binds, &act.tokens);
                if act.tokens[0].starts_with("option:") {
                    let text = self.hk.text.as_deref().context("truekeys.ini not loaded")?;
                    let key = if old.as_deref() == Some(cap.name) { "off" } else { cap.name };
                    self.hk_write(rebind(text, &act.tokens, key)?)?;
                    self.hk.note = Some(format!("{} is now {key}", act.label));
                    self.hk.selected = None;
                    self.hk.info = None;
                    return Ok(());
                }
                if old.as_deref().is_some_and(|o| o.eq_ignore_ascii_case(cap.name)) {
                    self.hk.selected = None;
                    return Ok(());
                }
                let mut text = self.hk.text.clone().context("truekeys.ini not loaded")?;
                // A named action of this group already on the key trades places with this one.
                let mut swapped = vec![];
                if act.tokens.iter().any(|t| t == "DROP") {
                    validate_drop_key(&text, cap.name)?;
                } else if !cap.name.eq_ignore_ascii_case("Space")
                    && key_of(&binds, &["DROP".to_owned()]).is_some_and(|k| k.eq_ignore_ascii_case(cap.name))
                {
                    anyhow::bail!("Move Drop carried item first to keep its key separate");
                } else if self.hk.group < 3 {
                    for other in acts.iter().filter(|a| a.label != act.label && same_context(act, a) && !a.tokens.iter().any(|t| t == "DROP")) {
                        if key_of(&binds, &other.tokens)
                            .is_some_and(|k| k.eq_ignore_ascii_case(cap.name))
                            && let Some(o) = &old
                        {
                            text = rebind(&text, &other.tokens, o)?;
                            swapped.push(other.label.clone());
                        }
                    }
                }
                text = rebind(&text, &act.tokens, cap.name)?;
                // A section alias hides the entire physical key from native menu actions.
                if act.tokens.iter().any(|t| t.starts_with("GAME_MENU_") || t.starts_with("POI_CARD_") || t.starts_with("MAP_MENU_") || t.starts_with("FRONTEND_") && t != "FRONTEND_PAUSE") {
                    let mut section = String::new();
                    for line in text.lines() {
                        if let Some(name) = section_of(line) {
                            section = name;
                        } else if matches!(section.as_str(), "menu" | "map")
                            && let Some((name, words, _)) = binding(line)
                            && name.eq_ignore_ascii_case(cap.name)
                            && !words.is_empty() && words != [format!("key:{}", cap.name)]
                        {
                            anyhow::bail!("{} already has a shortcut in {section}. Choose another key", cap.cap);
                        }
                    }
                }
                self.hk_write(text)?;
                let shared: Vec<_> = acts.iter()
                    .filter(|a| a.label != act.label && !swapped.contains(&a.label))
                    .filter(|a| key_of(&binds, &a.tokens).is_some_and(|k| k.eq_ignore_ascii_case(cap.name)))
                    .map(|a| a.label.as_str()).take(3).collect();
                let mut msg = format!("{} → {}", act.label, cap.cap);
                if !swapped.is_empty() {
                    msg += &format!(" · {} → {}", swapped.join(", "), old.unwrap_or_default());
                }
                if !shared.is_empty() {
                    msg += &format!("   Also on this key: {}", shared.join(", "));
                }
                self.hk.note = Some(format!("Saved: {msg}"));
                self.hk.selected = None;
                self.hk.info = Some(cap.name.to_string());
            }
        }
        Ok(())
    }
    pub(crate) fn hotkeys(&mut self, p: &mut Painter, x: f32, y: f32) {
        let small = |size: f32| TypeToken {
            size,
            line: size * 1.35,
            semibold: true,
        };
        self.button(p, HK_MORE, Rect::new(x + 48. + 4. * 140. + 6., y + 100., 192., 34.), "Controller & options ›", false);
        for (g, name) in GROUPS.iter().enumerate() {
            let r = Rect::new(x + 48. + g as f32 * 140., y + 100., 134., 34.);
            self.button(p, HK_GROUP + g as u32, r, name, self.hk.group == g);
        }
        let file_buttons = [(HK_SAVE, "Save"), (HK_IMPORT, "Import"), (HK_EXPORT, "Export"), (HK_RESET, "Undo")];
        for (i, (id, name)) in file_buttons.iter().enumerate() {
            let r = Rect::new(x + 1232. - 4. * 104. + i as f32 * 104. + 4., y + 100., 100., 34.);
            self.button(p, *id, r, name, false);
        }
        if let Some(problem) = self.hk.problem.clone() {
            let r = Rect::new(x + 48., y + 160., 1184., 80.);
            boxy(p, r, PANEL);
            p.text_left_mid(&problem, r.x + 24., r.y + r.h / 2., kit::bold(17.), AMBER, false);
            return;
        }
        // The mouse: truekeys' speeds and invert Y, live like the keys.
        let strip = Rect::new(x + 48., y + 144., 1184., 44.);
        kit::plate(p, strip, 12., 6.);
        let cy = strip.y + strip.h / 2.;
        p.text_left_mid("SENSITIVITY", strip.x + 16., cy, kit::bold(13.), SUB.alpha(0.8), false);
        let text = self.hk.text.clone().unwrap_or_default();
        let mut mx = strip.x + 124.;
        for (i, (key, name)) in MOUSE.iter().enumerate() {
            let value = mouse_value(&text, key).and_then(|v| v.parse::<f32>().ok()).unwrap_or(1.0);
            p.text_left_mid(name, mx, cy, small(14.), WHITE, false);
            let bx = mx + 70.;
            self.button(p, HK_MOUSE + 2 * i as u32, Rect::new(bx, strip.y + 6., 32., 32.), "−", false);
            p.text_mid(&format!("{value:.2}"), bx + 66., cy, small(15.), WHITE);
            self.button(p, HK_MOUSE + 2 * i as u32 + 1, Rect::new(bx + 100., strip.y + 6., 32., 32.), "+", false);
            mx = bx + 144.;
        }
        let inverted = mouse_value(&text, "invert_y").is_some_and(|v| v.eq_ignore_ascii_case("true") || v == "1");
        let inv = if inverted { "Invert Y: On" } else { "Invert Y: Off" };
        self.button(p, HK_INVERT, Rect::new(mx, strip.y + 6., 128., 32.), inv, inverted);
        // The layouts: GTA V, RDR2, Huatweni's own, then each saved file; a click moves on.
        // Whatever room is left after Invert Y, the name shortened to fit.
        let lx = mx + 128. + 10.;
        let lw = strip.right() - 6. - lx;
        let shown = match self.hk.layout {
            Some(i) => format!("Layout: {}  ›", self.layout_name(i)),
            None => "Layout: GTA V · RDR2  ›".into(),
        };
        let shown = fit(p, &shown, lw - 24., 15.);
        self.button(p, HK_LAYOUT, Rect::new(lx, strip.y + 6., lw, 32.), &shown, self.hk.layout.is_some());
        let (binds, acts) = self.hk_actions();
        let selected = self.hk.selected.filter(|i| *i < acts.len());
        let sel_key = selected.and_then(|i| key_of(&binds, &acts[i].tokens));
        // Keys holding an action of the group shown.
        let mut used: Vec<String> = acts
            .iter()
            .filter_map(|a| key_of(&binds, &a.tokens))
            .map(|k| k.to_ascii_lowercase())
            .collect();
        used.dedup();
        let gap = 4.;
        let ux = (strip.w + gap) / 26.5; // Last mouse key ends at 26.5 units.
        let uy = 40.;
        let (kx, ky) = (x + 48., y + 198.);
        for (i, c) in layout().iter().enumerate() {
            let id = HK_KEY + i as u32;
            let r = Rect::new(kx + c.x * ux, ky + c.y * uy, c.w * ux - gap, c.h * uy - gap);
            let lower = c.name.to_ascii_lowercase();
            let is_sel = sel_key.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(c.name));
            let is_info = self.hk.info.as_deref().is_some_and(|k| k.eq_ignore_ascii_case(c.name));
            let is_used = used.contains(&lower);
            // Keycaps: a face on its base, the used ones lit, the chosen one bright.
            let h = kit::ease(self.hover_t(id));
            let down = self.press_t(id);
            let face = Rect::new(r.x + 1.5, r.y - h + 2. * down, r.w - 3., r.h - 4.);
            if is_sel || h > 0.01 {
                kit::halo(p, face, 7., kit::ACCENT.alpha(if is_sel { 0.35 } else { 0.2 * h }), 7.);
            }
            p.rect(r, kit::SURFACE_HI, 8.);
            p.rect(r, kit::SHADE.alpha(0.5), 8.);
            p.rect(face, kit::SURFACE, 7.);
            if is_sel {
                p.rect(face, CYAN, 7.);
            } else if is_used || h > 0.01 {
                p.rect(face, CYAN.alpha(if is_used { 0.22 } else { 0. } + 0.12 * h), 7.);
            }
            p.border(
                face,
                if is_info {
                    WHITE
                } else if is_used || h > 0.3 {
                    CYAN.alpha(0.65)
                } else {
                    LINE.alpha(0.7)
                },
                if is_info { 1.5 } else { 1. },
                7.,
                None,
            );
            let r = face;
            let mut size = 14.;
            while size > 12.5 && p.measure(c.cap, small(size), false) > r.w - 5. {
                size -= 0.5;
            }
            p.text_mid(
                c.cap,
                r.x + r.w * 0.5,
                r.y + r.h * 0.5,
                small(size),
                if is_sel {
                    DARK
                } else if is_used {
                    WHITE
                } else {
                    SUB
                },
            );
            p.hit(id, Part::Button, r);
            self.ring(p, id, r);
        }
        p.text_mid("MOUSE", kx + 24.75 * ux - gap / 2., ky + (uy - gap) / 2., small(13.), SUB.alpha(0.7));
        // The line under the keyboard: what is selected, or what a clicked key does.
        let info_r = Rect::new(x + 48., y + 466., 1184., 36.);
        kit::plate(p, info_r, 11., 5.);
        let info = if let Some(i) = selected.filter(|&i| acts[i].tokens[0].starts_with("option:")) {
            let key = sel_key.as_deref().unwrap_or("off");
            format!("{} ({key})   Choose a free function key. Click the current key again to turn it off.", acts[i].label)
        } else if let Some(i) = selected {
            let a = &acts[i];
            format!(
                "{} is on {} — press or click a key to move it there (Esc or Clear to cancel).",
                a.label,
                sel_key.as_deref().map(cap_of).unwrap_or("no key")
            )
        } else if let Some(k) = self.hk.info.clone() {
            let names: Vec<String> = binds
                .iter()
                .filter(|(b, _)| b.eq_ignore_ascii_case(&k))
                .flat_map(|(_, w)| w.iter())
                .map(|t| acts.iter().find(|a| a.tokens.first() == Some(t)).map(|a| a.label.clone())
                    .or_else(|| curated_name(t)).unwrap_or_else(|| pretty(t)))
                .fold(vec![], |mut v, n| {
                    if !v.contains(&n) {
                        v.push(n)
                    }
                    v
                });
            let names = match reserved(&self.cfg, &k) {
                Some(use_) => vec![format!("{use_} (built in)")],
                None => names,
            };
            let layers = self.hk.text.as_deref().map(|t| layered(t, &k)).unwrap_or_default();
            let mut s = if names.is_empty() {
                format!("{}: no game action.", cap_of(&k))
            } else {
                format!("{}: {}", cap_of(&k), names.join(", "))
            };
            if !layers.is_empty() {
                s += &format!("  ·  Also: {}", layers.join(", "));
            }
            match &self.hk.note {
                Some(n) => format!("{n}  ·  {s}"),
                None => s,
            }
        } else if let Some(n) = &self.hk.note {
            n.clone()
        } else {
            "Click a key to see everything on it. Highlighted keys hold an action from this list.".into()
        };
        // The action list's page arrows sit at the right end of this line: the tab row above
        // is full, and they used to land on top of "Controller & options".
        let pages = acts.len().div_ceil(PER_PAGE).max(1);
        let page = self.hk.page.min(pages - 1);
        let pager = if pages > 1 { 150. } else { 0. };
        let t = fit(p, &info, 1040. - pager, 15.);
        p.text_left_mid(&t, info_r.x + 18., info_r.y + info_r.h / 2., small(15.), WHITE, false);
        if selected.is_some() || self.hk.info.is_some() {
            self.button(p, HK_CLEAR, Rect::new(info_r.right() - 96. - pager, info_r.y + 3., 90., 30.), "Clear", false);
        }
        // The actions: three columns of seven.
        let (gx, gy, cw, rh) = (x + 48., y + 510., 392., 32.);
        for (slot, (i, a)) in acts.iter().enumerate().skip(page * PER_PAGE).take(PER_PAGE).enumerate() {
            let col = (slot / PER_COLUMN) as f32;
            let r = Rect::new(gx + col * (cw + 4.), gy + (slot % PER_COLUMN) as f32 * (rh + 4.), cw, rh);
            let id = HK_ACT + slot as u32;
            let on = selected == Some(i);
            let h = kit::ease(self.hover_t(id));
            p.rect(r, kit::SURFACE.alpha(0.85), 9.);
            if on || h > 0.01 {
                let a = if on { 0.45 } else { 0.28 * h };
                p.rect(r, CYAN.alpha(a * 0.5), 9.);
            }
            p.border(r, if on { CYAN } else { LINE.alpha(0.5 + 0.5 * h) }, if on { 1.5 } else { 1. }, 9., None);
            let key = key_of(&binds, &a.tokens);
            let cap = key.as_deref().map(cap_of).unwrap_or("—").to_string();
            let kw = (p.measure(&cap, small(13.), false) + 18.).max(34.);
            let name = fit(p, &a.label, cw - kw - 30., 15.);
            p.text_left_mid(&name, r.x + 12., r.y + rh / 2., small(15.), WHITE, false);
            let kr = Rect::new(r.right() - kw - 6., r.y + 4., kw, rh - 8.);
            p.rect(kr, if on { CYAN } else { kit::BG }, 6.);
            p.border(kr, LINE, 1., 6., None);
            p.text_mid(&cap, kr.x + kw * 0.5, kr.y + kr.h / 2., small(13.), if on { DARK } else { WHITE });
            p.hit(id, Part::Button, r);
            self.ring(p, id, r);
        }
        if pages > 1 {
            let by = info_r.y + 3.;
            let bx = info_r.right() - 144.;
            self.button(p, HK_PREV, Rect::new(bx, by, 36., 30.), "‹", false);
            p.text_mid(&format!("{} / {}", page + 1, pages), bx + 69., by + 15., small(14.), SUB);
            self.button(p, HK_NEXT, Rect::new(bx + 102., by, 36., 30.), "›", false);
        }
    }
}

fn curated_name(token: &str) -> Option<String> {
    CURATED
        .iter()
        .find(|(_, _, t)| t[0] == token)
        .map(|(_, l, _)| l.to_string())
}

/// A key's name on its cap ("Space", "Tab", "`").
pub(crate) fn cap_of(name: &str) -> &str {
    static CAPS: std::sync::OnceLock<Vec<Cap>> = std::sync::OnceLock::new();
    let caps = CAPS.get_or_init(layout);
    caps.iter()
        .find(|c| c.name.eq_ignore_ascii_case(name))
        .map(|c| c.cap)
        .unwrap_or(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    const INI: &str = "[options]\r\naim_key = Mouse2\r\n\r\n[native]\r\nSpace = JUMP\r\nF = ENTER QUICK_SWAP_WEAPON   # enter\r\nG = QUICK_THROW\r\nF21 = PICKUP\r\n\r\n[foot]\r\nG = INTERACT_POS\r\n";

    fn toks(t: &[&str]) -> Vec<String> {
        t.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn drop_moves_independently_across_layouts() {
        let input = INI.replace("Space = JUMP", "Space = JUMP\r\nSpace = DROP PICKUP_CARRIABLE PICKUP_CARRIABLE2 # keep");
        let act = actions(&native(&input), 0).into_iter().find(|a| a.label == "Drop carried item").unwrap();
        assert!(validate_drop_key(&input, "F").is_err());
        assert!(validate_drop_key(&input, "J").is_ok());
        assert!(validate_drop_key(&input.replace("G = INTERACT_POS", "J = INTERACT_POS"), "j").is_err());
        let moved = rebind(&input, &act.tokens, "J").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join(FILE);
        std::fs::write(&file, &moved).unwrap();
        let moved = std::fs::read_to_string(file).unwrap();
        for (_, moves) in LAYOUTS {
            let text = apply_layout(&moved, moves).unwrap();
            let b = native(&text);
            assert_eq!(key_of(&b, &act.tokens).as_deref(), Some("J"));
            for name in ["JUMP", "PICKUP_CARRIABLE", "PICKUP_CARRIABLE2"] {
                assert_eq!(key_of(&b, &toks(&[name])).as_deref(), Some("Space"));
            }
            assert!(text.contains("# keep") && text.contains("F21 = PICKUP"));
            let reset = rebind(&text, &act.tokens, "Space").unwrap();
            assert_eq!(key_of(&native(&reset), &act.tokens).as_deref(), Some("Space"));
        }
    }

    #[test]
    fn moves_an_action_to_an_empty_key() {
        let out = rebind(INI, &toks(&["JUMP"]), "J").unwrap();
        assert!(!out.contains("Space = JUMP"));
        assert!(out.contains("J = JUMP   # set in Huatweni Launcher\r\n\r\n[foot]"));
        assert!(out.ends_with("\r\n"));
    }

    #[test]
    fn joins_a_key_that_has_a_line_and_keeps_comments() {
        let out = rebind(INI, &toks(&["QUICK_THROW"]), "f").unwrap();
        assert!(out.contains("F = ENTER QUICK_SWAP_WEAPON QUICK_THROW   # enter"));
        assert!(!out.contains("G = QUICK_THROW"));
        // The state section's G is not touched.
        assert!(out.contains("[foot]\r\nG = INTERACT_POS"));
    }

    #[test]
    fn helper_keys_are_never_written_or_read() {
        assert!(rebind(INI, &toks(&["JUMP"]), "F21").is_err());
        let binds = native(INI);
        assert!(binds.iter().all(|(k, _)| k != "F21"));
        assert_eq!(key_of(&binds, &toks(&["PICKUP"])), None);
        assert_eq!(key_of(&binds, &toks(&["ENTER"])).as_deref(), Some("F"));
    }

    #[test]
    fn tap_to_holster_tracks_the_wheel_key() {
        let text = "[native]\nTab = OPEN_WHEEL_MENU\n[foot]\nX = tap:key:Tab\nZ = tap:key:G\n";
        let moved = rebind(text, &toks(&["OPEN_WHEEL_MENU"]), "I").unwrap();
        assert!(moved.contains("X = tap:key:I"));
        assert!(moved.contains("Z = tap:key:G"));
    }

    #[test]
    fn shortcut_keys_can_be_disabled_and_cannot_take_a_game_key() {
        let text = "[options]\n[native]\nF2 = JUMP\n";
        let action = toks(&["option:cursor_key"]);
        assert!(rebind(text, &action, "F2").is_err());
        assert!(rebind(text, &action, "F7").is_err());
        let off = rebind(text, &action, "off").unwrap();
        assert_eq!(section_value(&off, "options", "cursor_key").as_deref(), Some("off"));
        let moved = rebind(&off, &action, "F11").unwrap();
        assert_eq!(moved, "[options]\ncursor_key = F11\n[native]\nF2 = JUMP\n");
    }

    #[test]
    fn contextual_bindings_round_trip_in_the_installed_file() {
        let Some(file) = std::env::var_os("HOTKEY_INI") else { return };
        let text = std::fs::read_to_string(file).unwrap();
        let mut binds = native(&text);
        let mut acts = Vec::new();
        contextual(&text, &mut binds, &mut acts);
        let mut table = String::new();
        for (index, act) in acts.iter().enumerate() {
            let token = &act.tokens[0];
            if token.starts_with("option:") { continue }
            let old = key_of(&binds, &act.tokens).unwrap();
            let moved = rebind(&text, &act.tokens, "J").unwrap();
            let mut after = native(&moved);
            contextual(&moved, &mut after, &mut Vec::new());
            assert_eq!(key_of(&after, &act.tokens).as_deref(), Some("J"));
            assert_eq!(rebind(&moved, &act.tokens, &old).unwrap(), text);
            let settled = larp_launcher::truekeys::settle(&moved).unwrap_or(moved);
            let mut settled_keys = native(&settled);
            contextual(&settled, &mut settled_keys, &mut Vec::new());
            assert_eq!(key_of(&settled_keys, &act.tokens).as_deref(), Some("J"), "{}", act.label);
            if let Some(path) = std::env::var_os("HOTKEY_TABLE") {
                std::fs::write(Path::new(&path).with_extension(format!("layer{index}.ini")), &settled).unwrap();
            }
            table.push_str(&format!("{index}\t{}\t{}\t{}\n", act.label, old, token));
        }
        if let Some(path) = std::env::var_os("HOTKEY_TABLE") {
            std::fs::write(Path::new(&path).with_extension("layers"), table).unwrap();
        }
    }

    #[test]
    fn timed_shortcuts_move_together_without_copying_helper_actions() {
        let text = "[native]\r\nF21 = PICKUP\r\n[foot]\r\nE = short(0-80):key:F21 hold:key:F22 # keep\r\nK = key:F23\r\n";
        let mut binds = native(text);
        let mut acts = Vec::new();
        contextual(text, &mut binds, &mut acts);
        let tokens = &acts.iter().find(|a| a.label == "Pick up / interact").unwrap().tokens;
        assert_eq!(key_of(&binds, tokens).as_deref(), Some("E"));
        assert!(rebind(text, tokens, "K").is_err());
        assert_eq!(rebind(text, tokens, "U").unwrap(), text.replace("E =", "U ="));
    }

    #[test]
    fn layered_names_state_sections() {
        assert_eq!(layered(INI, "g").len(), 1);
        assert!(layered(INI, "g")[0].ends_with("(on foot)"));
        let text = "[native]\nJ = DUCK\n[foot]\nJ = key:F23\nK =\nE = short(0-80):key:F21 hold:key:F22\n[vehicle]\nJ = key:F20\n";
        assert_eq!(layered(text, "J"), ["hit, kick doors in (on foot)", "camera view (driving)"]);
        assert_eq!(layered(text, "E"), ["pick up (on foot)"]);
        assert!(layered(text, "K").is_empty());
        assert!(layered(INI, "Space").is_empty());
    }

    #[test]
    fn every_key_on_the_drawing_is_a_truekeys_name_and_unique() {
        let caps = layout();
        let mut names: Vec<_> = caps.iter().map(|c| c.name.to_ascii_lowercase()).collect();
        names.sort();
        let n = names.len();
        names.dedup();
        assert_eq!(n, names.len());
        assert!(caps.len() < 200);
        assert!(caps.iter().all(|c| !helper(c.name)));
    }

    #[test]
    fn layouts_move_their_keys_and_come_back() {
        let path = Path::new(r"C:\Games\Grand Theft Auto VI\game\truekeys.ini");
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let get = |t: &str, label: &str| {
            let tokens: Vec<String> = CURATED.iter().find(|(_, l, _)| *l == label).unwrap().2.iter().map(|s| s.to_string()).collect();
            key_of(&native(t), &tokens)
        };
        // (The player's own keys are no layout: from the standard one, there and back.)
        let text = apply_layout(&text, LAYOUTS[0].1).unwrap_or(text);
        let gta = apply_layout(&text, LAYOUTS[1].1).unwrap();
        assert_eq!(get(&gta, "Horn").as_deref(), Some("E"));
        assert_eq!(get(&gta, "Phone").as_deref(), Some("Up"));
        let rdr = apply_layout(&gta, LAYOUTS[2].1).unwrap();
        assert_eq!(get(&rdr, "Enter vehicle").as_deref(), Some("E"));
        assert_eq!(get(&rdr, "Pocket menu").as_deref(), Some("B"));
        let back = apply_layout(&rdr, LAYOUTS[0].1).unwrap();
        for (_, label, _) in CURATED.iter() {
            assert_eq!(get(&back, label), get(&text, label), "{label}");
        }
        // Never touches anything outside [native].
        let tail = |t: &str| t[t.find("\n[mouse]").unwrap()..].to_string();
        assert_eq!(tail(&back), tail(&text));
    }

    #[test]
    fn mouse_settings_are_the_same_on_both_pages() {
        let text = "[mouse]\nsensitivity = 1.35\naim_sensitivity = 0.7\ninvert_y = true\nvehicle_auto_center = off\n\n[foot]\n";
        let mut cfg = LmbConfig::default();
        assert!(mouse_from_keys(&mut cfg, text));
        assert_eq!((cfg.controls.sensitivity, cfg.controls.invert_y), (1.35, true));
        assert_eq!(cfg.overrides.get("LARP_ADS_SENS").map(String::as_str), Some("0.7"));
        assert_eq!((shared_row("vehicle_auto_center").get)(&cfg), "0");
        assert!(!mouse_from_keys(&mut cfg, text), "once is enough");
        let was = cfg.clone();
        assert_eq!(mouse_to_keys(text, &was, &cfg), None);
        (shared_row("mouse_invert_y").set)(&mut cfg, "off");
        (shared_row("vehicle_auto_center").set)(&mut cfg, "auto");
        let new = mouse_to_keys(text, &was, &cfg).unwrap();
        assert_eq!(new, text.replace("= true", "= false").replace("= off", "= auto"));
        // Only what was changed: a value the player has in the file stays.
        assert_eq!(mouse_value(&new, "sensitivity").as_deref(), Some("1.35"));
    }

    #[test]
    fn the_engines_own_keys_are_never_given_to_an_action() {
        let mut cfg = LmbConfig::default();
        assert!(reserved(&cfg, "F10").is_some() && reserved(&cfg, "F9").is_some() && reserved(&cfg, "Insert").is_none());
        (shared_row("panel_key").set)(&mut cfg, "F10");
        assert_eq!(rows::own_keys(&cfg), ["F9", "F10", "F11"].map(String::from), "the two trade places");
        cfg.overrides.insert("LARP_MENU_KEY".into(), "Insert".into());
        cfg.overrides.insert("LARP_PANEL_KEY".into(), "Insert".into());
        assert_eq!(rows::own_keys(&cfg), ["Insert", "F9", "F11"].map(String::from));
        assert!(reserved(&cfg, "Insert").is_some() && reserved(&cfg, "F10").is_none());
    }

    /// `LARP_KEYS_IN` (a truekeys.ini) and `LARP_KEYS_OUT` (a folder): writes the file as each
    /// layout and the split leave it, for a look at what every key then does.
    #[test]
    fn layouts_written_out_on_request() {
        let (Some(from), Some(to)) = (std::env::var_os("LARP_KEYS_IN"), std::env::var_os("LARP_KEYS_OUT")) else {
            return;
        };
        let text = std::fs::read_to_string(from).unwrap();
        let split = larp_launcher::truekeys::split(&text, true).unwrap_or_else(|| text.clone());
        let split = larp_launcher::truekeys::pickup(&split, std::env::var_os("LARP_KEYS_WEAPONS").is_some()).unwrap_or(split);
        for (name, moves) in std::iter::once(("As it is", &[][..])).chain(LAYOUTS.iter().map(|(n, m)| (*n, *m))) {
            let new = apply_layout(&split, moves).unwrap();
            let new = larp_launcher::truekeys::settle(&new).unwrap_or(new);
            assert_eq!(larp_launcher::truekeys::settle(&new), None, "{name}");
            let new = match std::env::var("LARP_KEYS_WALK") {
                Ok(key) => larp_launcher::truekeys::walk(&new, Some((&key, 0.4))).expect("walk key"),
                Err(_) => new,
            };
            std::fs::write(Path::new(&to).join(format!("{name}.ini")), new).unwrap();
        }
    }

    #[test]
    fn every_hotkey_round_trips() {
        let synthetic = CURATED.iter().filter(|(_, _, t)| !flight_axis(t[0]))
            .map(|(_, _, t)| format!("J = {}", t.join(" "))).collect::<Vec<_>>().join("\n");
        let text = std::env::var_os("HOTKEY_INI").map(|p| std::fs::read_to_string(p).unwrap())
            .unwrap_or_else(|| format!("[native]\n{synthetic}\n[heli]\nJ = @ROLL_LEFT @ROLL_RIGHT @PITCH_UP @PITCH_DOWN\n"));
        let binds = native(&text);
        let mut labels = std::collections::HashSet::new();
        let mut table = String::new();
        let mut index = 0;
        for group in 0..4 {
            for act in actions(&binds, group) {
                assert!(labels.insert((group, act.label.clone())), "{}", act.label);
                let key = key_of(&binds, &act.tokens).unwrap();
                let new = if key == "J" { "U" } else { "J" };
                let moved = rebind(&text, &act.tokens, new).unwrap();
                let after = native(&moved);
                for token in &act.tokens {
                    assert_eq!(key_of(&after, std::slice::from_ref(token)).as_deref(), Some(new), "{}", act.label);
                }
                if let Some(path) = std::env::var_os("HOTKEY_TABLE") {
                    let settled = larp_launcher::truekeys::settle(&moved).unwrap_or(moved);
                    std::fs::write(Path::new(&path).with_extension(format!("{index}.ini")), settled).unwrap();
                }
                index += 1;
                table.push_str(&format!("{group}\t{}\t{key}\t{new}\t{}\n", act.label, act.tokens.join(" ")));
            }
        }
        if let Some(path) = std::env::var_os("HOTKEY_TABLE") {
            let caps = layout().into_iter().map(|c| c.name).collect::<Vec<_>>().join("\n");
            std::fs::write(Path::new(&path).with_extension("caps"), caps).unwrap();
            std::fs::write(path, table).unwrap();
        }
    }

    #[test]
    fn switching_aircraft_keys_leaves_car_keys_alone() {
        let binds = native("[native]\nS = VEH_BRAKE VEH_FLY_THROTTLE_DOWN\nW = VEH_FLY_THROTTLE_UP");
        let rows = actions(&binds, 1);
        assert_eq!(rows.len(), 3);
        assert!(!same_context(&rows[0], &rows[1]));
        assert!(same_context(&rows[1], &rows[2]));
        for (alias, name) in [("LMB", "Mouse1"), ("RMB", "Mouse2"), ("MMB", "Mouse3")] {
            assert_eq!(binding(&format!("{alias} = AIM")).unwrap().0, name);
        }
    }

    #[test]
    fn menu_and_aim_follow_the_new_key() {
        let text = "[options]\naim_key = Mouse2\n[native]\nSpace = FRONTEND_ACCEPT MAP_MENU_ACCEPT\nMouse2 = AIM\n[menu]\nEnter = key:Space\n";
        let change = |text: &str, name: &str, key: &str| {
            let tokens = CURATED.iter().find(|(_, label, _)| *label == name).unwrap().2;
            rebind(text, &toks(tokens), key).unwrap()
        };
        let moved = change(&change(text, "Accept", "P"), "Aim", "O");
        assert!(moved.contains("aim_key = O"));
        assert!(change("[native]\nMouse2 = AIM\n", "Aim", "O").contains("aim_key = O"));
        assert!(moved.contains("Enter = key:P"));
        assert_eq!(key_of(&native(&moved), &toks(&["MAP_MENU_ACCEPT"])).as_deref(), Some("P"));
    }

    #[test]
    fn the_installed_file_parses_when_present() {
        let path = Path::new(r"C:\Games\Grand Theft Auto VI\game\truekeys.ini");
        let Ok(text) = std::fs::read_to_string(path) else {
            return;
        };
        let binds = native(&text);
        for g in 0..3 {
            for a in actions(&binds, g) {
                assert!(key_of(&binds, &a.tokens).is_some(), "{}", a.label);
            }
        }
        // A round trip through the same key leaves the file's bindings as they were.
        let jump = toks(&["JUMP"]);
        let k = key_of(&binds, &jump).unwrap();
        let out = rebind(&text, &jump, &k).unwrap();
        let flat = |b: Vec<(String, Vec<String>)>| {
            let mut v: Vec<(String, String)> = b
                .into_iter()
                .flat_map(|(k, w)| w.into_iter().map(move |t| (k.to_ascii_lowercase(), t)))
                .collect();
            v.sort();
            v
        };
        assert_eq!(flat(native(&out)), flat(binds));
    }
}

/// Every group and page of the keyboard: no control may land on another.
#[cfg(test)]
/// Every drawn key can be pressed too, but Esc (it cancels), the wheel and the left button.
#[test]
fn every_drawn_key_has_a_press() {
    let mut pressed: Vec<&str> = ["Mouse2", "Mouse3", "Mouse4", "Mouse5"].into();
    for vk in 0..=255 {
        for (scan, ext) in [(0, false), (0x36, false), (0, true)] {
            pressed.extend(key_name(vk, scan, ext));
        }
    }
    let missing: Vec<_> = layout().iter().map(|c| c.name).filter(|n| !pressed.contains(n)).collect();
    assert_eq!(missing, ["Esc", "Mouse1", "WheelUp", "WheelDown"]);
    assert!(pressed.iter().all(|n| layout().iter().any(|c| c.name == *n)));
}

#[test]
fn keyboard_controls_never_overlap() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut app = super::smoke::fixture(root, None, root.join("art"))?;
    app.save_now("Setup complete", |cfg| {
        cfg.meta.setup_done = true;
        Ok(())
    })?;
    let game = root.join("game");
    std::fs::create_dir_all(&game)?;
    let words: Vec<&str> = CURATED.iter().flat_map(|(_, _, t)| t.iter().copied()).collect();
    std::fs::write(
        game.join(FILE),
        format!("[native]\nJ = {}\n\n[mouse]\nsensitivity = 1.00\n", words.join(" ")),
    )?;
    app.game = Some(game.join("game.exe"));
    app.goto(Page::Hotkeys);
    app.hk_load();
    app.until = 0.;
    // Pressed for the picked action: the same as clicked. With none picked it does nothing.
    let jump = |app: &AppState| key_of(&app.hk_actions().0, &["JUMP".to_owned()]);
    app.input(Input::Bind("K"))?;
    assert_eq!(jump(&app).as_deref(), Some("J"));
    app.hk.selected = app.hk_actions().1.iter().position(|a| a.label == "Jump");
    assert!(app.waits_for_key());
    app.input(Input::Bind("K"))?;
    assert_eq!(jump(&app).as_deref(), Some("K"));
    assert!(!app.waits_for_key());
    for group in 0..GROUPS.len() {
        for invert in [false, true] {
            app.hk.group = group;
            app.hk.page = 0;
            app.hk.selected = Some(0);
            let pages = app.hk_actions().1.len().div_ceil(PER_PAGE).max(1);
            for page in 0..pages {
                app.hk.page = page;
                if invert != (page == 0) {
                    app.hk_activate(HK_INVERT)?;
                }
                super::smoke::frame(&mut app)?;
                let buttons: Vec<(u32, Rect)> = app
                    .hits
                    .iter()
                    .filter(|h| h.part == Part::Button)
                    .map(|h| (h.node, h.rect))
                    .collect();
                ensure!(buttons.iter().any(|b| b.0 == HK_MORE), "Controller button missing");
                ensure!((pages > 1) == buttons.iter().any(|b| b.0 == HK_NEXT), "Page arrows");
                for (i, (a, r)) in buttons.iter().enumerate() {
                    for (b, q) in &buttons[i + 1..] {
                        let w = r.right().min(q.right()) - r.x.max(q.x);
                        let h = r.bottom().min(q.bottom()) - r.y.max(q.y);
                        ensure!(a == b || w <= 0.5 || h <= 0.5, "Controls {a} and {b} overlap on group {group}");
                    }
                }
                if let Some(out) = std::env::var_os("HOTKEYS_SCREENSHOTS") {
                    larp_ui::soft::write_png(
                        &app.software(),
                        &Path::new(&out).join(format!("keys-{group}-{page}-{}.png", u8::from(invert))),
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn flight_edit_stays_in_aircraft() {
    let source = "[native]\nW = VEH_FLY_THROTTLE_UP\n[boat : vehicle]\nNum4 = STEER\n[heli : vehicle]\nNum4 = @ROLL_LEFT\n[plane : vehicle]\nNum4 = @ROLL_LEFT\n";
    let moved = rebind(source, &["@ROLL_LEFT".into()], "Num1").unwrap();
    assert_eq!(moved.matches("Num1 = @ROLL_LEFT").count(), 2);
    assert!(moved.contains("Num4 = STEER"));
    assert!(native(&moved).iter().any(|(key, words)| key == "Num1" && words == &["@ROLL_LEFT"]));
}
