use super::*;
use crate::pad::{A, B, DOWN, LEFT, LEFT_SHOULDER, RIGHT, RIGHT_SHOULDER, UP, X, Y};
use crate::truekeys_map::tests::FILE;

// The pad's inputs by their places in the game's list.
const S_RIGHT: u16 = 1 << 1;
const S_DOWN: u16 = 1 << 2;
const S_Y: u16 = 1 << 4;
const S_B: u16 = 1 << 5;
const S_A: u16 = 1 << 6;
const S_X: u16 = 1 << 7;
const S_LB: u16 = 1 << 8;
const S_LT: u16 = 1 << 9;
const S_LS: u16 = 1 << 10;
const S_RB: u16 = 1 << 11;
const S_RT: u16 = 1 << 12;
const S_RS: u16 = 1 << 13;

fn id(name: &str) -> u32 {
    joaat(&format!("INPUT_{name}"))
}

fn foot() -> Active {
    Active::of(&[
        ("JUMP", S_A, 0), ("DUCK", S_B, 0), ("RELOAD", S_X, 0), ("MELEE_ATTACK", S_X, 0), ("ENTER", S_Y, 0), ("LOOT", S_Y, 0), ("CONTEXT", S_RIGHT, 0),
        ("SPRINT", S_LS, 0), ("COVER", S_RB, 0), ("OPEN_WHEEL_MENU", S_LB, 0), ("TOGGLE_HOLSTER", S_LB, 0), ("PICKUP", S_LB, 0), ("AIM", S_LT, 0), ("ATTACK", S_RT, 0),
        ("LOOK_BEHIND", S_RS, 0), ("SPECIAL_ABILITY", S_LS | S_RS, 0), ("SELECT_RADAR_MODE", S_DOWN, 0), ("DROP_WEAPON", S_DOWN, 0),
    ])
}

fn drive() -> Active {
    Active::of(&[
        ("VEH_CAR_ACCELERATE", S_RT, 0), ("VEH_CAR_BRAKE", S_LT, 0), ("VEH_HORN", S_LS, 0), ("VEH_CAR_BOOST", S_LS, 0), ("VEH_EXIT", S_Y, 0), ("VEH_DUCK", S_B, 0),
        ("VEH_HEADLIGHT_NEXT", S_B, 0), ("VEH_CAR_ATTACK", S_RB, 0), ("NEXT_CAMERA", S_RS, 0), ("MAP", 1 << 14, 0),
    ])
}

fn of(slots: &[usize]) -> Slots {
    let mut all = Slots::NONE;
    slots.iter().for_each(|slot| all.add(*slot));
    all
}

/// What keys do that were just pressed: the pad's buttons, the actions held by name, and the slots.
fn press(held: &[u8], place: Place, active: &Active, slots: &[usize]) -> (Done, Vec<u32>, Slots) {
    let map = Map::read(FILE);
    let mut hand = Hand::default();
    let at = Now { place, ..Now::default() };
    hand.player.step(&map, 0, |_| false, at);
    let wants = hand.player.step(&map, 10, |vk| held.contains(&vk), at);
    hand.world(&map, &wants, place, active, true, &of(slots))
}

#[test]
fn a_button_is_pressed_only_if_it_does_nothing_of_another_keys() {
    let foot = foot();
    let on_foot = |held: &[u8]| {
        let (done, names, _) = press(held, Place::Foot, &foot, &[]);
        (done.buttons, names)
    };
    assert_eq!(on_foot(&[0x20]), (A, vec![]));
    assert_eq!(on_foot(&[0xA2]), (B, vec![]));
    assert_eq!(on_foot(b"R"), (X, vec![]), "the button reloads and hits, as R does");
    assert_eq!(on_foot(b"Q"), (RIGHT_SHOULDER, vec![]));
    assert_eq!(on_foot(&[9]), (LEFT_SHOULDER, vec![]), "the wheel");
    // On the pad F and E are one button, and the radar and dropping a weapon another.
    assert_eq!(on_foot(b"F"), (0, vec![id("ENTER")]));
    assert_eq!(on_foot(b"E"), (RIGHT, vec![id("LOOT")]));
    assert_eq!(on_foot(b"U"), (0, vec![id("PICKUP")]));
    assert_eq!(on_foot(b"Z"), (0, vec![id("SELECT_RADAR_MODE")]));
    assert_eq!(on_foot(&[40]), (0, vec![id("DROP_WEAPON")]));
    assert_eq!(on_foot(&[0x14]), (LEFT_STICK | RIGHT_STICK, vec![]));
    // The keys that were wrong: these pressed buttons of the pad.
    assert_eq!(on_foot(b"J"), (0, vec![]));
    assert_eq!(on_foot(b"I"), (0, vec![]));
    // The mouse shoots and aims by its triggers alone.
    assert_eq!(on_foot(&[1, 2]), (0, vec![]));
    assert_eq!(on_foot(b"E").0 & (UP | DOWN | Y), 0);
}

#[test]
fn mouse_pressure_does_not_drive_a_car() {
    let active = Active::of(&[
        ("VEH_CAR_ACCELERATE", S_RT, 0), ("VEH_CAR_BRAKE", S_LT, 0),
        ("VEH_CAR_ATTACK", S_RB, 0), ("VEH_CAR_AIM", S_LB, 0),
        ("SCRIPT_LT", S_LT, 0), ("SCRIPT_RT", S_RT, 0),
        ("CONTEXT_LT", S_LT, 0), ("CONTEXT_RT", S_RT, 0),
    ]);
    for (mouse, button) in [(1, RIGHT_SHOULDER), (2, LEFT_SHOULDER)] {
        let (done, _, _) = press(&[mouse], Place::Car, &active, &[]);
        assert_eq!(done.pressure, [None, None]);
        assert_eq!(done.buttons, button);
    }
    let (done, _, _) = press(&[1, 2, b'W'], Place::Car, &active, &[]);
    assert_eq!(done.pressure, [None, Some(1.)]);
}

#[test]
fn a_drivers_keys_do_one_thing_each() {
    let active = drive();
    let driving = |held: &[u8]| {
        let (done, names, _) = press(held, Place::Car, &active, &[]);
        (done.buttons, names, done.nitrous)
    };
    assert_eq!(driving(b"E"), (0, vec![], false), "the horn is mnk's");
    assert_eq!(driving(b"B"), (0, vec![id("VEH_CAR_BOOST")], true));
    assert_eq!(driving(b"X"), (0, vec![id("VEH_DUCK")], false));
    assert_eq!(driving(b"H"), (0, vec![id("VEH_HEADLIGHT_NEXT")], false));
    assert_eq!(driving(b"F"), (Y, vec![], false));
    assert_eq!(driving(b"V"), (RIGHT_STICK, vec![], false));
    assert_eq!(driving(b"M"), (crate::pad::VIEW, vec![], false));
    assert_eq!(driving(b"C"), (0, vec![], false), "nothing here has it");
    // Num8 leans forward, and steering and gas are not done twice.
    let (done, names, _) = press(&[0x68, b'W', b'A'], Place::Car, &active, &[]);
    assert_eq!((done.left_stick, done.buttons, names), ([0.0, 1.0], 0, vec![]));
}

#[test]
fn patched_actions_go_through_their_slots() {
    let slot = native_actions::slot_for_hash(id("VEH_HEADLIGHT_NEXT")).unwrap();
    let (done, names, fed) = press(b"H", Place::Car, &drive(), &[slot]);
    assert_eq!((done.buttons, names, fed), (0, vec![], of(&[slot])));
}

#[test]
fn a_notch_of_the_wheel_takes_one_weapon() {
    use crate::truekeys_map::{WHEEL_DOWN, WHEEL_UP};
    let map = Map::read(FILE);
    let mut hand = Hand::default();
    let now = Now::default();
    let mut at = 0;
    let mut frame = |key: Option<u8>| {
        at += 10;
        let wants = hand.player.step(&map, at, |vk| Some(vk) == key, now);
        hand.world(&map, &wants, Place::Foot, &foot(), true, &Slots::NONE).0.weapon
    };
    assert_eq!([None, Some(WHEEL_DOWN), Some(WHEEL_DOWN), None, Some(WHEEL_DOWN), None, Some(WHEEL_UP), Some(WHEEL_UP)].map(&mut frame), [None, Some(10), None, None, Some(10), None, Some(11), None]);
}

#[test]
fn a_way_stays_as_long_as_the_key() {
    let map = Map::read(FILE);
    let mut hand = Hand::default();
    let now = Now::default();
    hand.player.step(&map, 0, |_| false, now);
    let wants = hand.player.step(&map, 10, |vk| vk == 9, now);
    assert_eq!(hand.world(&map, &wants, Place::Foot, &foot(), true, &Slots::NONE).0.buttons, LEFT_SHOULDER);
    // The wheel is up, and the game no longer has the action that opened it.
    let wants = hand.player.step(&map, 100, |vk| vk == 9, Now { wheel: true, ..now });
    assert_eq!(hand.world(&map, &wants, Place::Foot, &Active::default(), true, &Slots::NONE).0.buttons, LEFT_SHOULDER);
    let wants = hand.player.step(&map, 200, |_| false, now);
    assert_eq!(hand.world(&map, &wants, Place::Foot, &foot(), true, &Slots::NONE).0.buttons, 0);
}

#[test]
fn a_button_shows_the_key_of_what_it_does_now() {
    let map = Map::read(FILE);
    let keys = |active: &Active, place| pictures(&map, &Wants::default(), place, active);
    let on_foot = keys(&foot(), Place::Foot);
    assert_eq!([6, 5, 7, 11, 1].map(|i| on_foot[i]), [0x20, 0xA2, b'R', b'Q', b'E']);
    assert_eq!((on_foot[4], on_foot[8]), (b'E', b'U'), "what a prompt asks for before the rest");
    // Somebody is looked at: A and X are yes and no now.
    let talk = Active::of(&[("JUMP", S_A, 0), ("INTERACT_LOCKON_POS", S_A, 0), ("RELOAD", S_X, 0), ("INTERACT_LOCKON_NEG", S_X, 0)]);
    assert_eq!([6, 7].map(|i| keys(&talk, Place::Foot)[i]), [b'G', b'H']);
    let car = keys(&drive(), Place::Car);
    assert_eq!([4, 10, 12, 9].map(|i| car[i]), [b'F', b'E', b'W', b'S']);
}

#[test]
fn what_is_pressed_goes_over_the_pad() {
    let done = Done { buttons: A | LT, left_stick: [0.0, 1.0], ..Done::default() };
    let pad = done.over(PadState { left_x: 0.5, ..PadState::REST });
    assert_eq!((pad.buttons, pad.left_trigger, pad.right_trigger, pad.left_x, pad.left_y), (A, 1.0, 0.0, 0.5, 1.0));
}

#[test]
fn places_have_their_sections() {
    use Place::*;
    let of = |seat, kind| place(seat, kind);
    assert_eq!([of(Seat::None, None), of(Seat::Driver, Some(0)), of(Seat::Driver, Some(7)), of(Seat::Driver, Some(8)), of(Seat::BoatDriver, Some(9))], [Foot, Car, Motorbike, Bicycle, Boat]);
    assert_eq!([of(Seat::AircraftPilot, Some(1)), of(Seat::AircraftPilot, Some(5)), of(Seat::Passenger, Some(0))], [Plane, Heli, Passenger]);
}

#[test]
fn the_launchers_other_choices_are_read_where_they_make_sense() {
    let sent = Sent::of(|name| {
        Some(match name {
            "LARP_MOUSE_SENS" => "1.35",
            "LARP_ADS_SENS" => "-1",
            "LARP_MOUSE_INVERT_Y" | "LARP_LMB_MELEE" => "1",
            "LARP_KEYBOARD_DRIVING" => "maybe",
            "LARP_VEHICLE_AUTO_CENTER" => "0",
            "LARP_WALK_KEY" => "X",
            "LARP_WALK_SCALE" => "0.3",
            _ => return None,
        }.to_owned())
    });
    let wanted = Sent {
        speed: Some(1.35), aim: None, invert_y: Some(true), keyboard_driving: None, auto_center: Some(crate::vehicle::AutoCenterMode::Off),
        walk: Some("X".into()), walk_scale: Some(0.3), fists: true,
    };
    assert_eq!(sent, wanted);
    assert_eq!(Sent::of(|_| None), Sent::default());
}

#[test]
fn the_launchers_walk_key_shortens_the_stick() {
    // As the launcher writes it into the file.
    let map = Map::read("[foot]\nLAlt = layer:walk   # Huatweni (walk)\nW = MOVE_UD*-1\nD = MOVE_LR\n[walk : -]\nW = MOVE_UD*-0.4 MOVE_UP_ONLY*0.4\nD = MOVE_LR*0.4 MOVE_RIGHT_ONLY*0.4\n");
    assert_eq!(map.wrong, Vec::<String>::new());
    let walk = |held: &[u8]| {
        let mut hand = Hand::default();
        let wants = hand.player.step(&map, 10, |vk| held.contains(&vk), Now::default());
        hand.world(&map, &wants, Place::Foot, &foot(), true, &Slots::NONE).0
    };
    assert_eq!(walk(b"W").walk, None);
    let slow = walk(&[b'W', 0xA4]);
    assert_eq!(slow.walk, Some(0.4));
    assert_eq!(slow.over(PadState { left_y: 1.0, ..PadState::default() }).left_y, 0.4);
}

#[test]
fn a_button_that_does_nothing_else_goes_before_a_source_of_its_own() {
    native_actions::want([id("OPEN_WHEEL_MENU"), id("DUCK")].into_iter());
    let of = |name| native_actions::slot_for_hash(id(name)).unwrap();
    let active = Active::of(&[("OPEN_WHEEL_MENU", 1 << 8, 0), ("TOGGLE_HOLSTER", 1 << 8, 0), ("DUCK", 1 << 10, 0), ("DYNAMIC_REST_SCENARIO", 1 << 10, 0)]);
    let slots = [of("OPEN_WHEEL_MENU"), of("DUCK")];
    let (done, _, fed) = press(&[9], Place::Foot, &active, &slots);
    assert!(done.buttons == LEFT_SHOULDER && !fed.has(slots[0]));
    // The weapon wheel opens by the pad's button only, whatever else is on it.
    let (done, _, fed) = press(&[9], Place::Foot, &foot(), &slots);
    assert!(done.buttons == LEFT_SHOULDER && !fed.has(slots[0]));
    let (done, _, fed) = press(&[0xa2], Place::Foot, &active, &slots);
    assert!(done.buttons == 0 && fed.has(slots[1]), "crouching does not press the button that also rests");
}

#[test]
fn the_keys_beside_the_stations_take_the_one_before_and_after() {
    let active = Active::of(&[
        ("OPEN_WHEEL_MENU", S_LB, 0), ("HUD_QUICK_SELECT_AUDIO_VOLUME_DECREASE", S_LB, 0), ("HUD_QUICK_SELECT_AUDIO_SELECTION_PREV", S_LB, 0),
        ("HUD_QUICK_SELECT_AUDIO_VOLUME_INCREASE", S_RB, 0), ("HUD_QUICK_SELECT_AUDIO_SELECTION_NEXT", S_RB, 0), ("HUD_QUICK_SELECT_AUDIO_TRACK_SKIP", S_RT, 0),
    ]);
    let map = Map::read(FILE);
    let mut hand = Hand::default();
    native_actions::want(STATIONS.into_iter());
    let [before, after] = STATIONS.map(|action| native_actions::slot_for_hash(action).unwrap());
    let mut held = |time, keys: &[u8]| {
        let at = Now { place: Place::Car, wheel: time > 100, ..Now::default() };
        let wants = hand.player.step(&map, time, |vk| keys.contains(&vk), at);
        let (done, names, fed) = hand.world(&map, &wants, Place::Car, &active, true, &of(&[before, after]));
        (done.buttons & (LEFT_SHOULDER | RIGHT_SHOULDER | RT), names, fed)
    };
    held(0, &[]);
    held(30, b"Q");
    held(200, &[]);
    assert_eq!(held(900, b"E"), (0, vec![], of(&[after])));
    assert_eq!(held(1900, b"E"), (0, vec![], of(&[after])));
    assert_eq!(held(2000, &[]), (0, vec![], Slots::NONE));
    assert_eq!(held(2400, &[9]), (0, vec![], of(&[before])));
}

fn asked(place: Place, front: &[&'static str]) -> Asked {
    Asked { menu: false, place, front: front.to_vec() }
}

#[test]
fn a_prompt_shows_the_key_of_the_action_it_asks_for() {
    // Actions of one button of the pad each time, all of them active together.
    let map = Map::read(FILE);
    let on_foot = |name| key_in(&map, &asked(Place::Foot, &[]), id(name));
    assert_eq!(["ENTER", "LOOT", "INTERACT_LOCKON_Y"].map(on_foot), [Some(b'F'), Some(b'E'), Some(b'E')]);
    assert_eq!(["PICKUP", "OPEN_WHEEL_MENU"].map(on_foot), [Some(b'U'), Some(9)]);
    assert_eq!(["RELOAD", "MELEE_ATTACK", "NEXT_CAMERA", "INTERACT_LOCKON_NEG"].map(on_foot), [Some(b'R'), Some(b'K'), Some(b'V'), Some(b'H')]);
    assert_eq!((on_foot("MOVE_UD"), on_foot("NO_SUCH_ACTION")), (None, None), "a stick, and what the file does not have, keep their pictures");
    // With empty hands the click hits; while aiming V is no camera.
    assert_eq!(key_in(&map, &asked(Place::Foot, &["melee"]), id("MELEE_ATTACK")), Some(1));
    let aiming = asked(Place::Foot, &["aim"]);
    assert_eq!(["NEXT_CAMERA", "ACCURATE_AIM"].map(|name| key_in(&map, &aiming, id(name))), [None, Some(b'V')]);
    // The mouse of the radio's menu does not shoot.
    assert_eq!(key_in(&map, &asked(Place::Car, &[]), id("VEH_CAR_ATTACK")), Some(1));
    assert_eq!(key_in(&map, &asked(Place::Car, &["radio"]), id("VEH_CAR_ATTACK")), None);
    let menu = |name| key_in(&map, &Asked { menu: true, ..Asked::default() }, id(name));
    assert_eq!(["FRONTEND_ACCEPT", "FRONTEND_CANCEL", "FRONTEND_X", "JUMP"].map(menu), [Some(0x20), Some(0xA2), Some(b'R'), None]);
}

#[test]
fn the_ends_of_an_axis_never_go_to_one_source() {
    let map = Map::read(FILE);
    for name in ["LOCKPICK_LEFT_UD", "LOCKPICK_LEFT_LR"] {
        let [there, back] = [1.0, -1.0].map(|value| pushes(&map, id(name), value).unwrap());
        assert!(!there.0 && there.2 == -back.2, "{name}");
    }
    want(&map);
    assert_eq!(native_actions::slot_for_hash(id("LOCKPICK_LEFT_UD")), None);
}

#[test]
fn a_source_that_is_gone_and_a_button_that_is_anothers_are_let_go() {
    let map = Map::read(FILE);
    let now = Now::default();
    let slot = native_actions::slot_for_hash(id("DIVE")).unwrap();
    let mut hand = Hand::default();
    hand.player.step(&map, 0, |_| false, now);
    let dive = Active::of(&[("DIVE", S_B, 0), ("DYNAMIC_REST_SCENARIO", S_B, 0)]);
    let mut frame = |time, vk: u8, active: &Active, slots: &[usize]| {
        let wants = hand.player.step(&map, time, |held| held == vk, now);
        hand.world(&map, &wants, Place::Foot, active, true, &of(slots))
    };
    assert!(frame(10, 0xA2, &dive, &[slot]).2.has(slot));
    assert_eq!(frame(20, 0xA2, &Active::default(), &[]).2, Slots::NONE);
    // F gets in by the button; then the button is another key's, and F is still down.
    let enter = Active::of(&[("ENTER", S_Y, 0)]);
    assert_eq!(frame(30, b'F', &enter, &[]).0.buttons, Y);
    assert_eq!(frame(40, b'F', &Active::default(), &[]).0.buttons, Y);
    assert_eq!(frame(50, b'F', &Active::of(&[("LOOT", S_Y, 0)]), &[]).0.buttons, 0);
}

#[test]
fn a_menus_stick_is_on_its_keys() {
    let map = Map::read(FILE);
    let mut player = Player::default();
    let menu = Now { menu: true, ..Now::default() };
    player.step(&map, 0, |_| false, menu);
    let mut stick = |time, held: &[u8]| menu_stick(&map, &player.step(&map, time, |vk| held.contains(&vk), menu));
    assert_eq!(stick(10, b"W"), [0.0, 1.0]);
    assert_eq!(stick(20, b"SD"), [1.0, -1.0]);
    assert_eq!(stick(30, b"AD"), [0.0, 0.0]);
    assert_eq!(stick(40, &[]), [0.0, 0.0]);
}

#[test]
fn the_ways_in_the_games_menus_are_the_pads_own_buttons() {
    let map = Map::read(FILE);
    want(&map);
    for side in SIDES {
        assert_eq!(native_actions::slot_for_hash(side), None);
    }
    for &action in NATIVE_BUTTONS {
        assert_eq!(native_actions::slot_for_hash(action), None, "{}", map.name(action));
    }
    // (On that button the player also talks, with another key.)
    let phone = Active::of(&[("GAME_MENU_LEFT", 1 << 3, 0), ("GAME_MENU_RIGHT", S_RIGHT, 0), ("CONTEXT", S_RIGHT, 0)]);
    assert_eq!(press(&[0x27], Place::Foot, &phone, &[]).0.buttons & (LEFT | RIGHT), RIGHT);
    assert_eq!(press(&[0x25], Place::Foot, &phone, &[]).0.buttons & (LEFT | RIGHT), LEFT);
    // A tuning shop's list, in the car.
    let shop = Active::of(&[("GAME_MENU_UP", 1 << 0, 0), ("GAME_MENU_DOWN", S_DOWN, 0)]);
    let (up, down) = (press(&[0x26], Place::Car, &shop, &[]).0.buttons, press(&[0x28], Place::Car, &shop, &[]).0.buttons);
    assert_eq!((up & (UP | DOWN), down & (UP | DOWN)), (UP, DOWN));
}

#[test]
fn the_foot_wheel_does_not_change_controller_vehicle_or_menu_buttons() {
    use crate::pad::{PadState, with_keys};
    let (keys, _, _) = press(&[9], Place::Foot, &foot(), &[]);
    let real = PadState { buttons: LEFT_SHOULDER, ..PadState::REST };
    assert_eq!(with_keys(real, &PadState { buttons: keys.buttons, ..PadState::REST }), real);
    let vehicle = Active::of(&[("OPEN_WHEEL_MENU", S_LB, 0), ("VEH_TOGGLE_HOLSTER", S_LB, 0)]);
    assert_ne!(press(&[9], Place::Car, &vehicle, &[]).0.buttons & LEFT_SHOULDER, 0);
    let map = Map::read(FILE);
    let mut player = Player::default();
    let menu = Now { menu: true, ..Now::default() };
    player.step(&map, 0, |_| false, menu);
    let wants = player.step(&map, 25, |key| key == 9, menu);
    assert_eq!(wants.in_menu(&map), Y);
}

#[test]
fn wheel_and_pickup_follow_their_own_keys_at_the_boot() {
    let active = Active::of(&[
        ("OPEN_WHEEL_MENU", S_LB, 0), ("PICKUP", S_LB, 0), ("TOGGLE_HOLSTER", S_LB, 0),
        ("OPEN_VEHICLE_TRUNK_MENU", S_LB, 0), ("QUICK_EQUIP_ITEM", S_LB, 0),
    ]);
    let pickup = id("PICKUP");
    native_actions::want([pickup].into_iter());
    let slot = native_actions::slot_for_hash(pickup).unwrap();
    for (key, file) in [(9, FILE.to_owned()), (b'I', FILE.replace("Tab =", "I ="))] {
        let map = Map::read(&file);
        let mut hand = Hand::default();
        for (t, vk) in [(0, 0), (10, key), (500, key), (510, 0), (600, b'U')] {
            let wants = hand.player.step(&map, t, |k| k == vk, Now::default());
            let (done, _, fed) = hand.world(&map, &wants, Place::Foot, &active, true, &of(&[slot]));
            assert_eq!(done.buttons & LEFT_SHOULDER != 0, vk == key);
            assert_eq!(fed.has(slot), vk == b'U');
        }
        let prompt = |name| key_in(&map, &asked(Place::Foot, &[]), id(name));
        assert_eq!(prompt("PICKUP"), Some(b'U'));
        assert_eq!(prompt("OPEN_WHEEL_MENU"), Some(key));
    }
}

#[test]
fn the_wheel_key_holds_only_lb_even_when_the_holster_shares_it() {
    let active = Active::of(&[
        ("OPEN_WHEEL_MENU", S_LB, 0), ("VEH_TOGGLE_HOLSTER", S_LB, 0),
        ("TOGGLE_HOLSTER", S_LB, 0), ("PREV_CAMERA", S_LB, 0),
    ]);
    for place in [Place::Foot, Place::Car, Place::Passenger, Place::Motorbike, Place::Boat] {
        let (done, names, _) = press(&[9], place, &active, &[]);
        assert_eq!(done.buttons, LEFT_SHOULDER, "{place:?}");
        assert!(names.is_empty(), "{place:?}: {names:?}");
    }
}

#[test]
fn invitation_uses_the_shown_key_through_hold_and_release() {
    for map in [Map::read(FILE), Map::read("[native]\nK=POI_CARD_CONTEXTUAL")] {
        let at = Now { menu: true, map: true, ..Now::default() };
        let asked = Asked { menu: true, front: vec!["map"], ..Asked::default() };
        let key = key_in(&map, &asked, id("POI_CARD_CONTEXTUAL")).unwrap();
        let mut player = Player::default();
        for (now, down) in [(0, false), (10, true), (1310, true), (1320, false)] {
            let wants = player.step(&map, now, |vk| down && vk == key, at);
            assert_eq!(wants.in_menu(&map), if down { Y } else { 0 });
        }
    }
}

#[test]
fn workout_prompts_deliver_full_independent_clicks_after_a_light_hold() {
    for map in [Map::read(FILE), Map::read("[native]\nK=SCRIPT_LT\nJ=SCRIPT_RT")] {
        let active = Active::of(&[("SCRIPT_LT", S_LT, 0), ("SCRIPT_RT", S_RT, 0)]);
        let mut hand = Hand { digital_pair: true, ..Hand::default() };
        hand.meter.level = [0., 0.1];
        let keys = ["SCRIPT_LT", "SCRIPT_RT"].map(|name| key_in(&map, &Asked::default(), id(name)).unwrap());
        for (time, bits) in [0, 1, 3, 2, 0, 3, 0].into_iter().enumerate() {
            let wants = hand.player.step(&map, time as u64, |vk| (0..2).any(|i| bits & (1 << i) != 0 && keys[i] == vk), Now::default());
            let (done, _, _) = hand.world(&map, &wants, Place::Foot, &active, true, &Slots::NONE);
            assert_eq!(done.pressure, [1, 2].map(|mask| (bits & mask != 0).then_some(1.)));
        }
    }
}

#[test]
fn mission_accept_survives_another_action_sharing_the_same_button() {
    let map = Map::read(FILE);
    for name in ["SCRIPT_RDOWN", "GAME_MENU_ACCEPT"] {
        let active = Active::of(&[(name, S_A, 0), ("INTERACT_POS", S_A, 0)]);
        let key = key_in(&map, &Asked::default(), id(name)).unwrap();
        assert_eq!(key, 0x20);
        assert_eq!(press(&[key], Place::Foot, &active, &[]).0.buttons, A);
    }
}

// Exercise the real key parser and timing rules, including aliases. Each
// advertised action must be produced by a tap or hold in that same state.
#[test]
fn every_shown_key_reaches_its_action_in_the_same_context() {
    let map = Map::read(FILE);
    let mut failures = Vec::new();
    let mut seen = std::collections::HashSet::new();
    let mut cases = vec![];
    for place in [Place::Foot, Place::Car, Place::Passenger, Place::Boat, Place::Bicycle, Place::Motorbike, Place::Plane, Place::Heli] {
        cases.push((Now { place, ..Now::default() }, None));
    }
    for activity in ["pool_ball", "pool_cue", "pool_aim", "minigame"] {
        cases.push((Now::default(), Some(activity)));
    }
    for at in [Now { menu: true, ..Now::default() }, Now { menu: true, map: true, ..Now::default() },
        Now { wheel: true, ..Now::default() }, Now { fists: true, ..Now::default() }] {
        cases.push((at, None));
    }
    for (at, activity) in cases {
        let mut player = Player::default();
        player.activity = activity;
        let front = player.step(&map, 0, |_| false, at).front;
        let asked = Asked { place: at.place, menu: at.menu, front };
        let mut results = HashMap::new();
        for &action in map.kinds.keys() {
            let Some(vk) = key_in(&map, &asked, action) else { continue };
            seen.insert(action);
            let result = results.entry(vk).or_insert_with(|| {
                let mut actions = std::collections::HashSet::new();
                for duration in [60, 1100] {
                    let mut player = Player::default();
                    player.activity = activity;
                    for time in (0..=duration + 600).step_by(10) {
                        let wants = player.step(&map, time, |k| k == vk && time < duration, at);
                        for &(id, value, _) in &wants.actions {
                            if value != 0. && (!at.menu || wants.in_menu(&map) != 0) {
                                actions.insert(id);
                            }
                        }
                    }
                }
                actions
            });
            if !result.contains(&action) {
                failures.push(format!("{at:?} {activity:?} {} vk={vk}", map.name(action)));
            }
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    assert!(seen.len() > 350, "only {} actions covered", seen.len());
}

#[test]
fn choice_keys_reach_the_pad_or_their_own_source_for_every_seat_and_ui() {
    // All the A-button confirmation routes in the player's file. Exercise
    // an unrelated action sharing A, with and without a keyboard slot.
    let map = Map::read(FILE);
    want(&map);
    for name in ["SCRIPT_RDOWN", "CONTEXT_A", "CONTEXT_ACTION_ALT", "MINIGAME_ACTION",
        "FRONTEND_RDOWN", "FRONTEND_ACCEPT", "GAME_MENU_ACCEPT", "MAP_MENU_ACCEPT",
        "SKIP_CUTSCENE", "VEH_TRAVERSAL", "FEED_MESSAGE_ACCEPT", "PHONE_NOTIFICATION_ACCEPT",
        "ID_2A6", "ID_2A9", "ID_2AA", "ID_2B0", "ID_2B3"] {
        let action = crate::truekeys_map::action_id(name);
        let active = Active::of(&[(name, S_A, 0), ("INTERACT_POS", S_A, 0)]);
        let slot = native_actions::slot_for_hash(action);
        for place in [Place::Foot, Place::Car, Place::Passenger, Place::Motorbike, Place::Bicycle, Place::Boat, Place::Plane, Place::Heli] {
            for slots in [Slots::NONE, of(slot.as_slice())] {
                let mut hand = Hand::default();
                let key = key_in(&map, &asked(place, &[]), action).unwrap();
                assert_eq!(key, 0x20, "{name} {place:?}");
                for (time, down) in [(0, false), (10, true), (50, true), (1350, true), (1360, false)] {
                    let wants = hand.player.step(&map, time, |vk| down && vk == key, Now { place, ..Now::default() });
                    let (done, names, fed) = hand.world(&map, &wants, place, &active, true, &slots);
                    let pad = done.over(PadState::REST);
                    let reached = pad.buttons & A != 0 || names.contains(&action) || slot.is_some_and(|s| fed.has(s));
                    assert_eq!(reached, down, "{name} {place:?} {time}");
                }
            }
        }
        for on_map in [false, true] {
            let at = Now { menu: true, map: on_map, ..Now::default() };
            let mut player = Player::default();
            let front = player.step(&map, 0, |_| false, at).front;
            let asked = Asked { menu: true, front, ..Asked::default() };
            let Some(key) = key_in(&map, &asked, action) else {
                assert_eq!(map.kinds[&action].menu, 0, "{name}");
                continue;
            };
            for (time, down) in [(10, true), (1350, true), (1360, false)] {
                let wants = player.step(&map, time, |vk| down && vk == key, at);
                assert_eq!(wants.in_menu(&map) & A != 0, down, "{name} {time}");
            }
        }
    }
}
