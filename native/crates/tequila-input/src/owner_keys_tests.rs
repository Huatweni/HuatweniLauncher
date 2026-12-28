//! Context changes with shared physical keys. Keep the fixture independent of installed files.
use super::*;
use crate::truekeys_map::{action_id, key};

const FILE: &str = r#"
[options]
hold_ms = 220
aim_key = Mouse2
[native]
Esc = FRONTEND_PAUSE
LCtrl = FRONTEND_CANCEL
Space = FRONTEND_ACCEPT
Mouse1 = ATTACK
Mouse2 = AIM
R = RELOAD FRONTEND_X
V = VEH_HORN
G = QUICK_THROW
E = FRONTEND_RB
Up = FRONTEND_UP
F13 = FRONTEND_LB
F14 = SPECIAL_ABILITY
F16 = SWITCH_SHOULDER
F17 = SNIPER_ZOOM_IN_SECONDARY
F18 = SNIPER_ZOOM_OUT_SECONDARY
F19 = ACCURATE_AIM
F20 = NEXT_CAMERA
F21 = PICKUP
F22 = LOOT
F23 = MELEE_ATTACK
F24 = LOOK_BEHIND
[common]
P = key:Esc
V = key:F20
CapsLock = key:F14
[foot]
C = key:F24
W = LOCKPICK_LEFT_UD*-1 MOVE_UD*-1
S = LOCKPICK_LEFT_UD MOVE_UD
A = LOCKPICK_LEFT_LR*-1
D = LOCKPICK_LEFT_LR
E = short(0-80):key:F21 short(115-195):key:F22 hold:key:F22
K = key:F23
R = key:F23
G = INTERACT_POS
WheelUp = weapon:prev
[aim : -]
WheelUp = key:F17 tap:key:F19
WheelDown = key:F18
V = key:F19
X = key:F16
[melee : -]
Mouse1 = key:F23
R =
[wheel : -]
E = tap:HUD_QUICK_SELECT_NEXT_ITEM
Mouse1 = tap:HUD_QUICK_SELECT_QUICK_USE_RDOWN
[vehicle]
G = key:F20
V =
W = LOCKPICK_LEFT_UD*-1 VEH_ACCELERATE*level
S = LOCKPICK_LEFT_UD
Num8 = pad:LS_UP
Q = toggle:key:F15 toggle:layer:radio
E = key:F22 layer:talk
[car : vehicle]
Num8 = VEH_ARTICULATED_ARM_MOVE_UD*-1
[motorbike : vehicle]
[bicycle : vehicle]
W = VEH_PUSHBIKE_PEDAL
Q = VEH_PUSHBIKE_REAR_BRAKE
[boat : vehicle]
A = VEH_BOAT_TURN_LR*-1
D = VEH_BOAT_TURN_LR
[heli : vehicle]
Num8 = VEH_FLY_PITCH_UD*-1
[plane : vehicle]
Num8 = VEH_PLANE_PITCH_UD*-1
[passenger : vehicle]
G = INTERACT_POS
V = key:F20
[radio : -]
WheelUp = HUD_QUICK_SELECT_AUDIO_SELECTION_PREV
Mouse1 = tap:HUD_QUICK_SELECT_QUICK_USE_RDOWN
[talk : -]
Mouse1 = tap:INTERACT_POS
Mouse2 = tap:INTERACT_NEG
[menu : -]
Q = key:F13
Esc = key:LCtrl
Enter = key:Space
WheelUp = key:Up
[map : -]
WheelUp =
Mouse3 = key:R
Mouse4 = key:F13
Mouse5 = key:E
[pool_ball : -]
W = MINIGAME_POOL_REPOSITION_CUE_BALL_UD*-1 MINIGAME_POOL_REPOSITION_CUE_BALL_LR*0.01
[pool_cue : -]
W =
S =
[minigame : -]
W = LOCKPICK_LEFT_UD*-1
"#;

fn press(map: &Map, at: Now, keys: &[&str]) -> Wants {
    let mut player = Player::default();
    let mut held = Vec::new();
    let mut frame = player.step(map, 0, |_| false, at);
    for (i, name) in keys.iter().enumerate() {
        held.push(key(name).unwrap());
        frame = player.step(map, i as u64 + 1, |vk| held.contains(&vk), at);
    }
    frame
}

#[test]
fn actions_and_prompt_keys_follow_the_same_state() {
    use Place::*;
    let map = Map::read(FILE);
    assert!(map.wrong.is_empty(), "{:?}", map.wrong);
    assert!(press(&map, Now::default(), &["P"]).has(action_id("FRONTEND_PAUSE")));
    assert_eq!(map.key_of("foot", "FRONTEND_PAUSE"), key("Esc"));
    for (place, modifier, physical, action) in [
        (Foot, "", "C", "LOOK_BEHIND"),
        (Foot, "", "CapsLock", "SPECIAL_ABILITY"),
        (Foot, "", "G", "QUICK_THROW"),
        (Foot, "", "G", "INTERACT_POS"),
        (Foot, "", "K", "MELEE_ATTACK"),
        (Foot, "", "V", "NEXT_CAMERA"),
        (Foot, "Mouse2", "V", "ACCURATE_AIM"),
        (Foot, "Mouse2", "X", "SWITCH_SHOULDER"),
        (Foot, "Mouse2", "WheelUp", "SNIPER_ZOOM_IN_SECONDARY"),
        (Foot, "Mouse2", "WheelDown", "SNIPER_ZOOM_OUT_SECONDARY"),
        (Foot, "melee", "Mouse1", "MELEE_ATTACK"),
        (Foot, "wheel", "E", "HUD_QUICK_SELECT_NEXT_ITEM"),
        (Car, "", "V", "VEH_HORN"),
        (Car, "", "G", "NEXT_CAMERA"),
        (Motorbike, "", "W", "VEH_ACCELERATE"),
        (Bicycle, "", "Q", "VEH_PUSHBIKE_REAR_BRAKE"),
        (Bicycle, "", "W", "VEH_PUSHBIKE_PEDAL"),
        (Boat, "", "D", "VEH_BOAT_TURN_LR"),
        (Heli, "", "G", "NEXT_CAMERA"),
        (Plane, "", "G", "NEXT_CAMERA"),
        (Passenger, "", "G", "INTERACT_POS"),
        (Passenger, "", "V", "NEXT_CAMERA"),
        (Car, "Q", "WheelUp", "HUD_QUICK_SELECT_AUDIO_SELECTION_PREV"),
        (Car, "E", "Mouse1", "INTERACT_POS"),
        (Car, "E", "Mouse2", "INTERACT_NEG"),
    ] {
        let at = Now { place, wheel: modifier == "wheel", fists: modifier == "melee", ..Now::default() };
        let keys = [modifier, physical];
        let first = usize::from(matches!(modifier, "" | "wheel" | "melee"));
        let wants = press(&map, at, &keys[first..]);
        let id = action_id(action);
        let vk = key(physical).unwrap();
        assert!(wants.actions.contains(&(id, 1.0, vk)), "{place:?} {modifier} {physical} -> {action}");
        assert_eq!(map.shown(&wants.front, place, id), Some(vk), "{place:?} {modifier} {action}");
    }
}

#[test]
fn child_bindings_stop_parent_actions_but_leave_native_keys() {
    use Place::*;
    let map = Map::read(FILE);
    let at = Now { fists: true, ..Now::default() };
    let r = press(&map, at, &["R"]);
    assert!(r.has(action_id("RELOAD")));
    assert!(!r.has(action_id("MELEE_ATTACK")));
    for (place, physical, blocked) in [(Car, "V", "NEXT_CAMERA"), (Passenger, "G", "NEXT_CAMERA"), (Bicycle, "W", "VEH_ACCELERATE")] {
        assert!(!press(&map, Now { place, ..Now::default() }, &[physical]).has(action_id(blocked)));
    }
    for (place, action) in [(Car, "VEH_ARTICULATED_ARM_MOVE_UD"), (Heli, "VEH_FLY_PITCH_UD"), (Plane, "VEH_PLANE_PITCH_UD")] {
        let wants = press(&map, Now { place, ..Now::default() }, &["Num8"]);
        assert_eq!(wants.stick, [0.0; 2]);
        assert!(wants.actions.contains(&(action_id(action), -1.0, 0x68)));
        assert_eq!(map.key_of(place.section(), &format!("{action}*-1")), Some(0x68));
    }
}

#[test]
fn pickup_then_loot_only_on_short_release() {
    let map = Map::read(FILE);
    for release in [219, 220, 500] {
        let mut player = Player::default();
        let mut times = [0, 219, 220, release, release + 79, release + 80, release + 115, release + 194, release + 195];
        times.sort_unstable();
        for ms in times {
            let frame = player.step(&map, ms, |vk| vk == b'E' && ms < release, Now::default());
            assert_eq!(frame.has(action_id("PICKUP")), release < 220 && (release..release + 80).contains(&ms));
            let loot = if release < 220 { (release + 115..release + 195).contains(&ms) } else { (220..release).contains(&ms) };
            assert_eq!(frame.has(action_id("LOOT")), loot, "{ms} released at {release}");
        }
    }
}

#[test]
fn suppressed_actions_are_absent_from_prompts_too() {
    let map = Map::read(FILE);
    for (place, wheel, keys, hidden) in [
        (Place::Foot, false, &["Mouse2"][..], "NEXT_CAMERA"),
        (Place::Foot, true, &["Mouse1"][..], "ATTACK"),
        (Place::Car, false, &["E", "Mouse2"][..], "AIM"),
        (Place::Car, false, &["Q", "Mouse1"][..], "ATTACK"),
    ] {
        let wants = press(&map, Now { place, wheel, ..Now::default() }, keys);
        assert!(!wants.has(action_id(hidden)));
        assert_eq!(map.shown(&wants.front, place, action_id(hidden)), None, "{keys:?}");
    }
    let taxi = press(&map, Now { place: Place::Passenger, ..Now::default() }, &["Mouse2", "E"]);
    assert!(taxi.has(action_id("AIM")));
    assert!(!taxi.has(action_id("INTERACT_NEG")));
    assert_eq!(map.key_of("bicycle", "layer:radio"), None);
    assert_eq!(map.key_of("car", "pad:LS_UP"), None);
    assert_eq!(map.key_of("motorbike", "pad:LS_UP"), key("Num8"));
}

#[test]
fn map_replaces_menu_scroll_and_adds_mouse_shortcuts() {
    let map = Map::read(FILE);
    let menu = Now { menu: true, ..Now::default() };
    let world_map = Now { map: true, ..menu };
    for (at, physical, action) in
        [(menu, "Q", "FRONTEND_LB"), (world_map, "Mouse3", "FRONTEND_X"), (world_map, "Mouse4", "FRONTEND_LB"), (world_map, "Mouse5", "FRONTEND_RB")]
    {
        let frame = press(&map, at, &[physical]);
        assert!(frame.has(action_id(action)), "{physical}");
        assert_eq!(map.shown_in_menu(&frame.front, action_id(action)), key(physical));
    }
    assert!(press(&map, menu, &["WheelUp"]).has(action_id("FRONTEND_UP")));
    assert_eq!(map.shown_in_menu(&[], action_id("FRONTEND_UP")), key("Up"));
    assert!(!press(&map, world_map, &["WheelUp"]).has(action_id("FRONTEND_UP")));
    let escape = press(&map, world_map, &["Esc"]);
    assert!(escape.has(action_id("FRONTEND_CANCEL")));
    assert!(!escape.has(action_id("FRONTEND_PAUSE")));
    assert!(press(&map, world_map, &["Enter"]).has(action_id("FRONTEND_ACCEPT")));
}

#[test]
fn signed_lockpick_inputs_and_minigame_section_lookups() {
    let map = Map::read(FILE);
    for (physical, axis, sign) in
        [("W", "LOCKPICK_LEFT_UD", -1.0), ("S", "LOCKPICK_LEFT_UD", 1.0), ("A", "LOCKPICK_LEFT_LR", -1.0), ("D", "LOCKPICK_LEFT_LR", 1.0)]
    {
        let frame = press(&map, Now::default(), &[physical]);
        assert!(frame.actions.contains(&(action_id(axis), sign, key(physical).unwrap())));
    }
    assert_eq!(map.key_of("minigame", "LOCKPICK_LEFT_UD*-1"), key("W"));
    assert_eq!(map.key_of("pool_ball", "MINIGAME_POOL_REPOSITION_CUE_BALL_UD*-1"), key("W"));
    assert_eq!(map.shown(&["pool_ball"], Place::Foot, action_id("MINIGAME_POOL_REPOSITION_CUE_BALL_LR")), key("W"));
    assert_eq!(map.shown(&["pool_cue"], Place::Foot, action_id("MOVE_UD")), None);
}
