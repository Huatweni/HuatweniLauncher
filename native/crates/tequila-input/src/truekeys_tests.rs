use super::*;

/// A player's file: E takes, U picks up guns, J talks and flies upright, K hits; the horn stays on E.
pub(crate) const FILE: &str = include_str!("../tests/data/truekeys.ini");

fn id(name: &str) -> u32 {
    joaat(&format!("INPUT_{name}"))
}

fn step(player: &mut Player, map: &Map, now: u64, held: &[u8], at: Now) -> Wants {
    player.step(map, now, |vk| held.contains(&vk), at)
}

/// What a new player's held keys want at once.
fn at_once(map: &Map, held: &[u8], at: Now) -> Wants {
    let mut player = Player::default();
    step(&mut player, map, 0, &[], at);
    step(&mut player, map, 10, held, at)
}

fn at(place: Place) -> Now {
    Now { place, ..Now::default() }
}

#[test]
fn the_whole_file_is_understood() {
    let map = Map::read(FILE);
    assert_eq!(map.wrong, Vec::<String>::new());
    assert!(map.actions() > 400, "{}", map.actions());
    assert_eq!((map.aim_key, map.tap, map.long), (2, 120, 220));
    assert_eq!(map.mouse.auto_center, Some(crate::vehicle::AutoCenterMode::Off));
    assert_eq!((map.mouse.speed, map.mouse.vertical, map.mouse.invert_y), (Some(1.0), Some(1.0), Some(false)));
    for name in ["common", "foot", "aim", "melee", "wheel", "vehicle", "car", "motorbike", "bicycle", "boat", "heli", "plane", "passenger", "radio", "radio_tabs", "talk", "menu", "map"] {
        assert!(map.sections.contains_key(name), "[{name}]");
    }
    let wrong = Map::read("[foot]\nE = key:Nothing tap(x):JUMP jump\nWhat = JUMP\nQ = JUMP");
    assert_eq!(wrong.wrong.len(), 4, "{:?}", wrong.wrong);
    assert_eq!(wrong.key_of("foot", "JUMP"), Some(b'Q'), "the rest counts");
}

/// Every line of the states a player is in most: what the key wants there at once.
#[test]
fn every_line_of_the_states_does_what_it_says() {
    let map = Map::read(FILE);
    for (section, place) in [("foot", Place::Foot), ("vehicle", Place::Car), ("heli", Place::Heli), ("plane", Place::Plane), ("passenger", Place::Passenger), ("bicycle", Place::Bicycle), ("boat", Place::Boat)] {
        for (vk, words) in &map.sections[section].lines {
            if section == "vehicle" && map.sections["car"].line(*vk).is_some() {
                continue;
            }
            let wants = at_once(&map, &[*vk], at(place));
            for word in words {
                let now = matches!(word.when, When::Held | When::Toggle | When::Tap(0, _));
                let known = match &word.what {
                    What::Action(action, value) => wants.actions.contains(&(*action, *value, *vk)) == now,
                    What::Key(F15) => (wants.buttons & LEFT != 0) == now,
                    What::Key(alias) => map.native(*alias).count() > 0 && map.native(*alias).all(|action| wants.has(action)) == now,
                    // (One that stays open is there from the next frame.)
                    What::Layer(name) => word.when == When::Toggle || wants.front.contains(&&name[..]) == now,
                    What::Weapon(slot @ 1..) => wants.weapon == Some(*slot),
                    What::Weapon(slot) => wants.cycle[usize::from(*slot != 0)],
                    What::Stick(x, y) => wants.stick == [*x, *y],
                    What::Pad(buttons) => wants.buttons & buttons == *buttons,
                };
                assert!(known, "[{section}] {} {word:?}: {wants:?}", crate::mnk::vk_name(*vk));
            }
        }
    }
}

#[test]
fn a_key_does_only_what_its_state_has_for_it() {
    let map = Map::read(FILE);
    let has = |held: &[u8], place, name: &str| at_once(&map, held, at(place)).has(id(name));
    // On foot.
    assert!(has(b"E", Place::Foot, "CONTEXT") && has(b"E", Place::Foot, "LOOT") && !has(b"E", Place::Foot, "PICKUP"));
    assert!(has(b"U", Place::Foot, "PICKUP") && !has(b"U", Place::Foot, "CONTEXT"));
    assert!(has(b"K", Place::Foot, "MELEE_ATTACK") && !has(b"K", Place::Foot, "RELOAD"));
    assert!(has(b"R", Place::Foot, "RELOAD") && has(b"R", Place::Foot, "MELEE_ATTACK"));
    assert!(has(b"V", Place::Foot, "NEXT_CAMERA") && !has(b"V", Place::Foot, "ACCURATE_AIM"));
    assert!(has(b"V", Place::Car, "NEXT_CAMERA") && has(b"M", Place::Car, "MAP") && has(b"P", Place::Foot, "FRONTEND_PAUSE"));
    assert!(has(b"T", Place::Foot, "QUICK_THROW") && has(b"G", Place::Foot, "DETONATE") && has(b"G", Place::Foot, "INTERACT_POS"));
    // In a car: E is the horn alone, J talks.
    assert!(has(b"E", Place::Car, "VEH_HORN") && !has(b"E", Place::Car, "CONTEXT"));
    assert!(has(b"J", Place::Car, "TALK") && has(b"X", Place::Car, "VEH_DUCK") && has(b"H", Place::Car, "VEH_HEADLIGHT_NEXT"));
    assert!(has(b"B", Place::Car, "VEH_CAR_BOOST") && has(b"F", Place::Car, "VEH_EXIT"));
    // In the air A and D are the rudder, and nothing walks.
    let turn = at_once(&map, b"A", at(Place::Heli));
    assert!(turn.has(id("VEH_FLY_YAW_LEFT")) && !turn.has(id("VEH_MOVE_LR")) && !turn.has(id("MOVE_LR")));
    assert!(has(b"J", Place::Heli, "VEH_FLY_VERTICAL_FLIGHT_MODE") && has(b"J", Place::Heli, "CONTEXT"));
    assert!(!at_once(&map, b"J", at(Place::Heli)).front.contains(&"talk"));
}

#[test]
fn aiming_and_fists_go_in_front() {
    let map = Map::read(FILE);
    let aiming = at_once(&map, &[2, b'V', b'X'], at(Place::Foot));
    assert!(aiming.has(id("ACCURATE_AIM")) && !aiming.has(id("NEXT_CAMERA")) && aiming.has(id("SWITCH_SHOULDER")) && !aiming.has(id("OPEN_WHEEL_MENU")));
    let wheel = at_once(&map, &[2, WHEEL_UP], at(Place::Foot));
    assert!(wheel.has(id("SNIPER_ZOOM_IN_SECONDARY")) && wheel.cycle == [false; 2]);
    assert_eq!(at_once(&map, &[WHEEL_UP], at(Place::Foot)).cycle, [false, true], "up: the previous weapon");
    let fists = Now { fists: true, ..Now::default() };
    let hit = at_once(&map, &[1], fists);
    assert!(hit.has(id("MELEE_ATTACK")) && hit.has(id("ATTACK")) && hit.quiet.is_empty());
    assert!(!at_once(&map, &[1], at(Place::Foot)).has(id("MELEE_ATTACK")), "a gun only shoots");
    assert!(!at_once(&map, b"R", fists).has(id("MELEE_ATTACK")), "R picks up with empty hands");
}

#[test]
fn a_tap_is_short_and_a_short_press_tells_at_its_end() {
    let map = Map::read(FILE);
    let mut player = Player::default();
    let mut holster = |now, held: &[u8]| step(&mut player, &map, now, held, at(Place::Foot)).has(id("TOGGLE_HOLSTER"));
    assert_eq!([(0, &b""[..]), (10, b"X"), (120, b"X"), (140, b"X"), (300, b""), (400, b"X"), (410, b""), (530, b"")].map(|(now, held)| holster(now, held)),
        [false, true, true, false, false, true, true, false]);

    let map = Map::read("[native]\nF21 = PICKUP\nF22 = LOOT\n[foot]\nE = short(0-80):key:F21 short(115-195):key:F22 hold:key:F22");
    let mut player = Player::default();
    let mut e = |now, held: &[u8]| {
        let wants = step(&mut player, &map, now, held, at(Place::Foot));
        (wants.has(id("PICKUP")), wants.has(id("LOOT")))
    };
    assert_eq!([(0, &b""[..]), (10, b"E"), (100, b""), (150, b""), (190, b""), (220, b""), (310, b"")].map(|(now, held)| e(now, held)),
        [(false, false), (false, false), (true, false), (true, false), (false, false), (false, true), (false, false)]);
    assert_eq!([(1000, &b"E"[..]), (1200, b"E"), (1230, b"E"), (1300, b""), (1320, b"")].map(|(now, held)| e(now, held)),
        [(false, false), (false, false), (false, true), (false, false), (false, false)], "held: never the gun");
}

#[test]
fn the_radio_menu_opens_and_closes_with_one_key() {
    let map = Map::read(FILE);
    let mut player = Player::default();
    let car = at(Place::Car);
    let up = Now { wheel: true, ..car };
    step(&mut player, &map, 0, &[], car);
    step(&mut player, &map, 10, b"Q", car);
    let open = step(&mut player, &map, 20, b"Q", car);
    assert!(open.buttons & LEFT != 0 && open.front == ["radio"]);
    // The menu is there, the key was let go, and the mouse is the menu's.
    let menu = step(&mut player, &map, 300, &[1, WHEEL_UP], up);
    assert!(menu.buttons & LEFT != 0 && menu.has(id("HUD_QUICK_SELECT_QUICK_USE_RDOWN")) && menu.has(id("HUD_QUICK_SELECT_AUDIO_SELECTION_PREV")));
    assert!(!menu.has(id("VEH_CAR_ATTACK")) && !menu.has(id("VEH_SELECT_PREV_WEAPON")) && menu.quiet.contains(&1));
    step(&mut player, &map, 350, &[], up);
    let rail = step(&mut player, &map, 400, &[2, WHEEL_UP], up);
    assert_eq!(rail.front, ["radio_tabs", "radio"]);
    assert!(rail.has(id("HUD_QUICK_SELECT_STICK_UP")) && !rail.has(id("HUD_QUICK_SELECT_AUDIO_SELECTION_PREV")));
    assert!(step(&mut player, &map, 500, b"W", up).has(id("VEH_CAR_ACCELERATE")), "driving goes on");
    assert_eq!(step(&mut player, &map, 600, b"Q", up).buttons, 0);
    // Opened again, and closed in the game: nothing is held any longer.
    step(&mut player, &map, 700, &[], car);
    assert!(step(&mut player, &map, 800, b"Q", car).buttons & LEFT != 0);
    step(&mut player, &map, 900, &[], up);
    assert_eq!(step(&mut player, &map, 1000, &[], car).buttons, 0);
}

#[test]
fn a_key_held_into_another_state_waits_until_it_is_let_go() {
    let map = Map::read(FILE);
    let mut player = Player::default();
    let menu = Now { menu: true, ..Now::default() };
    step(&mut player, &map, 0, &[], at(Place::Foot));
    assert!(step(&mut player, &map, 10, b"F", at(Place::Foot)).has(id("ENTER")));
    assert!(step(&mut player, &map, 500, b"F", at(Place::Car)).actions.is_empty(), "in at last, and not out again at once");
    step(&mut player, &map, 600, &[], at(Place::Car));
    assert!(step(&mut player, &map, 700, b"F", at(Place::Car)).has(id("VEH_EXIT")));
    // Esc pauses and, still down in the menu, does not go back out of it.
    step(&mut player, &map, 800, &[], at(Place::Foot));
    assert_eq!(step(&mut player, &map, 810, &[27], at(Place::Foot)).in_menu(&map) & MENU, MENU);
    assert_eq!(step(&mut player, &map, 900, &[27], menu).in_menu(&map), 0);
    step(&mut player, &map, 950, &[], menu);
    assert_eq!(step(&mut player, &map, 960, &[27], menu).in_menu(&map), B);
}

/// Point HOTKEY_TABLE at the output of the launcher's every_hotkey_round_trips test.
/// Each row is a separate save, including the launcher's changes made at Play.
#[test]
fn launcher_hotkey_table() {
    let Some(path) = std::env::var_os("HOTKEY_TABLE") else { return };
    let path = std::path::Path::new(&path);
    let table = std::fs::read_to_string(path).unwrap();
    let mut keys = std::collections::HashSet::new();
    for cap in std::fs::read_to_string(path.with_extension("caps")).unwrap().lines() {
        assert!(keys.insert(key(cap).unwrap_or_else(|| panic!("{cap}"))), "{cap}");
    }
    let original = std::env::var_os("HOTKEY_INI").map(|path| Map::read(&std::fs::read_to_string(path).unwrap()));
    let mut failures = Vec::new();
    for (index, row) in table.lines().enumerate() {
        let fields = row.split('\t').collect::<Vec<_>>();
        let [group, label, old, new, actions] = fields[..] else { panic!("{row}") };
        let vk = key(new).unwrap();
        let map = Map::read(&std::fs::read_to_string(path.with_extension(format!("{index}.ini"))).unwrap());
        for token in actions.split_whitespace() {
            let action = match token {
                "@PITCH_DOWN" => "VEH_FLY_PITCH_UD*-1",
                "@PITCH_UP" => "VEH_FLY_PITCH_UD",
                "@ROLL_LEFT" => "VEH_FLY_ROLL_LR*-1",
                "@ROLL_RIGHT" => "VEH_FLY_ROLL_LR",
                _ => token,
            };
            let name = action.split('*').next().unwrap();
            let place = if name.starts_with("VEH_FLY") { Place::Heli }
                else if name.starts_with("VEH_PLANE") { Place::Plane }
                else if name.starts_with("VEH_PASSENGER") { Place::Passenger }
                else if name.starts_with("VEH_BOAT") { Place::Boat }
                else if name.starts_with("VEH_PUSHBIKE") { Place::Bicycle }
                else if group == "1" || name.starts_with("VEH") { Place::Car }
                else { Place::Foot };
            let menu = kind(name).menu != 0 && !matches!(name, "FRONTEND_PAUSE" | "MAP" | "SKIP_CUTSCENE");
            let screen = Now { place, menu, map: menu, ..Now::default() };
            let wants = at_once(&map, &[vk], screen);
            let section = if menu { "menu" } else { place.section() };
            let keys = map.keys_of(section, action);
            let pad = wants.in_menu(&map);
            if !keys.contains(&vk) || !wants.has(action_id(name)) || (menu && pad & kind(name).menu == 0) {
                failures.push(format!("{label}: {section} {action} {keys:?} {pad:#x}"));
            }
            if token == actions.split_whitespace().next().unwrap() && let Some(base) = &original {
                let saved = key(old).unwrap();
                let actual = base.keys_of(section, action);
                let held = at_once(base, &[saved], screen);
                if !actual.contains(&saved) || !held.has(action_id(name)) {
                    failures.push(format!("{label}: original {section} {action} {old} {actual:?}"));
                }
            }
            println!("{group}\t{label}\t{old}\t{new}\t{action}\t{section}\t{keys:?}\t{:#x}", kind(name).menu);
        }
    }
    assert!(failures.is_empty(), "{failures:?}");
}

#[test]
fn launcher_keypad_and_pause_keys_are_real_keys() {
    for (name, vk) in [("Pause", 0x13), ("NumMul", 0x6a), ("NumAdd", 0x6b),
        ("NumSub", 0x6d), ("NumDecimal", 0x6e), ("NumDiv", 0x6f)] {
        assert_eq!(key(name), Some(vk), "{name}");
        assert_eq!(crate::mnk::vk_name(vk), name);
    }
}

#[test]
fn map_actions_work_without_unrelated_keys_on_the_same_line() {
    let map = Map::read("[native]\nJ = MAP_POI\nK = MAP_MENU_UP\nL = MAP_MENU_DOWN\nO = GAME_MENU_UP_ALT\nP = GAME_MENU_DOWN_ALT\nI = POI_CARD_CONTEXTUAL\nU = POI_CARD_SWAP\n");
    let screen = Now { menu: true, map: true, ..Now::default() };
    for (vk, button) in [(b'J', Y), (b'K', UP), (b'L', DOWN), (b'O', UP), (b'P', DOWN), (b'I', Y), (b'U', X)] {
        assert_eq!(at_once(&map, &[vk], screen).in_menu(&map), button);
    }
}

#[test]
fn menus_have_their_own_buttons() {
    let map = Map::read(FILE);
    let menu = Now { menu: true, ..Now::default() };
    let press = |vk: u8| at_once(&map, &[vk], menu).in_menu(&map);
    for (vk, button) in [
        (0x20, A), (13, A), (0xA2, B), (27, B), (8, B), (b'R', X), (0x2E, X), (b'Y', Y), (9, Y), (b'Q', LEFT_SHOULDER), (b'E', RIGHT_SHOULDER),
        (0x21, LT), (0x22, RT), (b'C', LEFT_STICK), (b'V', RIGHT_STICK), (b'M', VIEW), (38, UP), (40, DOWN), (37, LEFT), (39, RIGHT), (b'W', 0), (b'J', 0),
    ] {
        assert_eq!(press(vk), button, "{}", crate::mnk::vk_name(vk));
    }
}

#[test]
fn a_panel_can_ask_for_the_key_of_an_action() {
    let map = Map::read(FILE);
    for (section, action, vk) in [
        ("foot", "CONTEXT", b'E'), ("foot", "PICKUP", b'U'), ("foot", "MELEE_ATTACK", b'K'), ("foot", "LOOK_BEHIND", b'C'), ("foot", "NEXT_CAMERA", b'V'),
        ("foot", "FRONTEND_PAUSE", 27), ("aim", "ACCURATE_AIM", b'V'), ("car", "layer:radio", b'Q'), ("motorbike", "pad:LS_UP", 0x68), ("foot", "MOVE_UD*-1", b'W'), ("foot", "weapon:3", b'3'), ("foot", "weapon:next", WHEEL_DOWN), ("foot", "SPECIAL_ABILITY", 0x14),
        ("car", "VEH_HORN", b'E'), ("car", "VEH_HANDBRAKE", 0x20), ("car", "VEH_CAR_ACCELERATE", b'W'), ("car", "TALK", b'J'), ("car", "VEH_MOVE_LR", b'D'),
        ("heli", "VEH_FLY_YAW_LEFT", b'A'), ("heli", "VEH_FLY_PITCH_UD*-1", 0x68), ("plane", "VEH_PLANE_ROLL_LR", 0x66), ("plane", "VEH_FLY_SELECT_NEXT_WEAPON", WHEEL_DOWN),
    ] {
        assert_eq!(map.key_of(section, action), Some(vk), "[{section}] {action}");
    }
    assert_eq!(map.key_of("heli", "NO_SUCH_ACTION"), None);
}

#[test]
fn the_pictures_of_a_menu_are_its_keys() {
    let map = Map::read(FILE);
    let keys = map.menu_keys(crate::mnk::PAD_SOURCES);
    let of = |button: u32| keys[crate::mnk::PAD_SOURCES.iter().position(|&bit| bit == button).unwrap()];
    assert_eq!((of(A), of(B), of(MENU)), (0x20, 0xA2, 0));
    assert_eq!((of(LEFT_SHOULDER), of(RIGHT_SHOULDER)), (b'Q', b'E'));
    // Each of them presses that button.
    for (vk, bit) in keys.into_iter().zip(crate::mnk::PAD_SOURCES).filter(|(vk, _)| *vk != 0) {
        let wants = at_once(&map, &[vk], Now { menu: true, ..Now::default() });
        assert_ne!(wants.in_menu(&map) & bit, 0, "{vk:#x} for {bit:#x}");
    }
}

#[test]
fn every_action_without_a_name_is_known() {
    for word in FILE.split(|c: char| !c.is_ascii_alphanumeric() && c != '_').filter(|word| word.starts_with("ID_")) {
        assert_ne!(action_id(word), id(word), "{word}");
    }
}

#[test]
fn a_value_below_nothing_is_always_a_sticks() {
    let map = Map::read(FILE);
    for word in map.sections.values().flat_map(|section| &section.lines).flat_map(|(_, words)| words) {
        if let What::Action(action, value) = word.what && value < 0.0 {
            assert!(map.kinds[&action].axis.is_some(), "{}", map.name(action));
        }
    }
}

#[test]
fn talking_leaves_a_mouse_button_alone_that_was_down_before() {
    let map = Map::read("[native]\nMouse2 = VEH_AIM\n[passenger]\nE = layer:talk\n[talk : -]\nMouse2 = tap:INTERACT_NEG\n");
    let mut player = Player::default();
    let taxi = at(Place::Passenger);
    step(&mut player, &map, 0, &[], taxi);
    step(&mut player, &map, 10, &[2], taxi);
    let both = step(&mut player, &map, 20, &[2, b'E'], taxi);
    assert!(both.has(id("VEH_AIM")) && both.quiet.is_empty() && !both.front.contains(&"talk"));
    step(&mut player, &map, 30, &[], taxi);
    step(&mut player, &map, 40, b"E", taxi);
    let answer = step(&mut player, &map, 50, &[2, b'E'], taxi);
    assert!(answer.has(id("INTERACT_NEG")) && !answer.has(id("VEH_AIM")) && answer.quiet == [2]);
}

#[test]
fn a_file_without_a_layers_section_keeps_the_mouse() {
    let map = Map::read("[native]\nMouse1 = ATTACK\n[foot]\nMouse1 = LOOT\n");
    let wheel = at_once(&map, &[1], Now { wheel: true, ..Now::default() });
    assert!(wheel.has(id("ATTACK")) && wheel.has(id("LOOT")) && wheel.quiet.is_empty());
}

#[test]
fn the_map_goes_before_the_menu() {
    let map = Map::read("[native]\nR = FRONTEND_X\nUp = FRONTEND_UP\n[menu : -]\nWheelUp = key:Up\n[map : -]\nWheelUp =\nMouse3 = key:R\n");
    let menu = Now { menu: true, ..Now::default() };
    let on_map = Now { map: true, ..menu };
    assert_eq!(at_once(&map, &[WHEEL_UP], menu).in_menu(&map), UP);
    assert_eq!(at_once(&map, &[WHEEL_UP], on_map).in_menu(&map), 0);
    assert_eq!([menu, on_map].map(|at| at_once(&map, &[4], at).in_menu(&map)), [0, X]);
    assert!(map.menu_binds(4, true) && !map.menu_binds(4, false) && map.menu_binds(WHEEL_UP, true));
}

#[test]
fn a_key_that_is_overridden_is_not_offered() {
    let map = Map::read(FILE);
    assert_eq!(map.shown(&["aim"], Place::Foot, id("ACCURATE_AIM")), Some(b'V'), "held before the wheel's moment");
    assert_eq!(map.key_of("car", "pad:LS_UP"), None, "Num8 moves the arm there");
    assert_eq!(map.key_of("bicycle", "layer:radio"), None, "Q brakes there");
    assert_eq!(map.keys_of("foot", "LOOK_BEHIND"), [b'C', 4]);
}

/// Read the launcher's saved context shortcuts and verify their complete timed sequences.
#[test]
fn launcher_context_shortcuts() {
    let (Some(path), Some(original)) = (std::env::var_os("HOTKEY_TABLE"), std::env::var_os("HOTKEY_INI")) else { return };
    let path = std::path::Path::new(&path);
    let initial = Map::read(&std::fs::read_to_string(original).unwrap());
    for line in std::fs::read_to_string(path.with_extension("layers")).unwrap().lines() {
        let fields = line.split('\t').collect::<Vec<_>>();
        let [index, label, old, sequence] = fields[..] else { panic!("{line}") };
        let (section, _) = sequence.trim_start_matches('#').split_once(':').unwrap();
        let moved = Map::read(&std::fs::read_to_string(path.with_extension(format!("layer{index}.ini"))).unwrap());
        let before = initial.sections[section].line(key(old).unwrap()).unwrap();
        assert!(!before.is_empty(), "{label}");
        assert_eq!(moved.sections[section].line(b'J'), Some(before), "{label}");
        for word in before {
            match word.what {
                What::Action(id, scale) => {
                    let keys = moved.keys_doing(section, id, scale);
                    assert!(keys.contains(&b'J'), "{label}: {}", moved.name(id));
                }
                What::Key(alias) if alias != F15 => {
                    for id in moved.native(alias) {
                        assert!(moved.keys_doing(section, id, 1.0).contains(&b'J'), "{label}: {}", moved.name(id));
                    }
                }
                _ => {}
            }
        }
    }
}
