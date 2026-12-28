//! Which symbols the game's button prompts show: the caps of the keys, a PlayStation pad's, or the game's own.
//!
//! `LARP_PROMPTS` says it (`auto`, `keys`, `playstation`, `xbox`), else `Prompts` in `bindings.ini`. With `auto` they follow the device the
//! player used last, from one load of the pictures to the next.

use larp_game::prompts::Style;
use larp_game::prompts::hook::{self, Pick};
use larp_loader::LoadedImage;

use crate::truekeys_map::Place;
use crate::mnk::{self, PromptMode};
use crate::pad::{LastInput, last_input};
use crate::{BUILD, pads, playstation};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    /// By the device used last.
    Auto,
    Always(Style),
    /// The game's own pictures.
    Own,
}

/// What the switch `asked` for, or the setting without one it knows.
fn choice(asked: Option<&str>, setting: impl FnOnce() -> PromptMode) -> Choice {
    match asked.map(|asked| asked.trim().to_ascii_lowercase()).as_deref() {
        Some("0" | "off" | "xbox" | "none") => Choice::Own,
        Some("playstation" | "ps" | "dualsense") => Choice::Always(Style::PlayStation),
        Some("keys" | "keycaps" | "keyboard" | "kb") => Choice::Always(Style::KeyCaps),
        Some("auto") => Choice::Auto,
        _ => match setting() {
            PromptMode::Auto => Choice::Auto,
            PromptMode::Keys => Choice::Always(Style::KeyCaps),
            PromptMode::PlayStation => Choice::Always(Style::PlayStation),
            PromptMode::Xbox => Choice::Own,
        },
    }
}

/// The style for the device used last; before any was, for what is there.
fn style(last: Option<LastInput>, playstation_pad: bool, other_pad: bool, bindings: bool) -> Option<Style> {
    match last {
        Some(LastInput::KeyboardMouse) => Some(Style::KeyCaps),
        Some(LastInput::PlayStationPad) => Some(Style::PlayStation),
        Some(LastInput::Pad) => None,
        None if playstation_pad => Some(Style::PlayStation),
        None if other_pad || !bindings => None,
        None => Some(Style::KeyCaps),
    }
}

const PLACES: [Option<Place>; 9] = [
    None, Some(Place::Foot), Some(Place::Car), Some(Place::Motorbike), Some(Place::Bicycle),
    Some(Place::Boat), Some(Place::Heli), Some(Place::Plane), Some(Place::Passenger),
];

fn stick(place: Option<Place>) -> [u8; 4] {
    let section = place.map_or("menu", Place::section);
    let actions = match place {
        None => ["GAME_MENU_STICK_UP", "GAME_MENU_STICK_DOWN", "GAME_MENU_STICK_LEFT", "GAME_MENU_STICK_RIGHT"],
        Some(Place::Foot) => ["MOVE_UP_ONLY", "MOVE_DOWN_ONLY", "MOVE_LEFT_ONLY", "MOVE_RIGHT_ONLY"],
        Some(Place::Heli | Place::Plane) =>
            ["VEH_FLY_PITCH_DOWN_ONLY", "VEH_FLY_PITCH_UP_ONLY", "VEH_FLY_ROLL_LEFT_ONLY", "VEH_FLY_ROLL_RIGHT_ONLY"],
        Some(Place::Car) => ["VEH_MOVE_UD*-1", "VEH_MOVE_UD", "VEH_MOVE_LEFT_ONLY", "VEH_MOVE_RIGHT_ONLY"],
        Some(Place::Boat) => ["pad:LS_UP", "pad:LS_DOWN", "VEH_BOAT_TURN_LEFT_ONLY", "VEH_BOAT_TURN_RIGHT_ONLY"],
        Some(_) => ["pad:LS_UP", "pad:LS_DOWN", "VEH_MOVE_LEFT_ONLY", "VEH_MOVE_RIGHT_ONLY"],
    };
    actions.map(|action| crate::truekeys_key(section, action).unwrap_or(0))
}

thread_local! {
    static LAST: std::cell::Cell<Option<(u64, Option<Place>)>> = const { std::cell::Cell::new(None) };
}

pub(crate) fn directions(place: Option<Place>) {
    let now = Some((crate::launcher_keys::turn(), place));
    if LAST.replace(now) != now {
        larp_game::prompts::show_directions(stick(place));
    }
}

/// Has the game's pictures of the buttons drawn anew where the player's choice wants others.
///
/// # Safety
/// `image` is the game's program, mapped and bound, and nothing of it runs yet.
pub(crate) unsafe fn install(image: &LoadedImage) {
    let ruled = crate::truekeys_active();
    if mnk::enabled() && !ruled {
        larp_game::prompts::use_bound_keys(mnk::bound_keys());
    }
    let asked = std::env::var("LARP_PROMPTS").ok();
    let (styles, pick): (_, Pick) = match choice(asked.as_deref(), mnk::prompt_mode) {
        Choice::Own => return,
        Choice::Always(style) => (vec![style], Box::new(move || Some(style))),
        Choice::Auto => (
            vec![Style::KeyCaps, Style::PlayStation],
            Box::new(|| {
                let style = style(last_input(), playstation::present(), pads::connected(), mnk::enabled());
                // (TrueKeys puts its own key caps in the game's pictures.)
                style.filter(|&style| style != Style::KeyCaps || !crate::truekeys())
            }),
        ),
    };
    if ruled {
        let arrows = ["FRONTEND_UP", "FRONTEND_DOWN", "FRONTEND_LEFT", "FRONTEND_RIGHT"]
            .map(|name| crate::truekeys_key("menu", name).unwrap_or(0));
        larp_game::prompts::prepare_directions(PLACES.into_iter().map(stick).chain([arrows]));
        larp_game::prompts::draw_every_key();
        if styles.contains(&Style::KeyCaps) && std::env::var("LARP_ACTION_ICONS").as_deref() != Ok("0") {
            hook::action_keys(|control| {
                crate::launcher_keys::key_for_action(crate::native_actions::hash_of_control(control)?)
            });
        }
    }
    let Some(build) = larp_game::identify(BUILD) else {
        tracing::warn!("prompts: this build's pictures are not known; the game shows its own");
        return;
    };
    // SAFETY: the caller's promise.
    match unsafe { hook::install(image, build.key_prompts, styles.clone(), pick) } {
        Ok(()) => tracing::info!(?styles, "prompts: ours beside the game's own"),
        Err(why) => tracing::warn!(%why, "prompts: the game shows its own"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_switch_comes_before_the_setting() {
        let choice = |asked, setting| choice(asked, || setting);
        for (asked, wanted) in [
            (" Auto ", Choice::Auto),
            ("keys", Choice::Always(Style::KeyCaps)),
            ("PS", Choice::Always(Style::PlayStation)),
            ("xbox", Choice::Own),
            ("0", Choice::Own),
        ] {
            assert_eq!(choice(Some(asked), PromptMode::PlayStation), wanted);
        }
        for asked in [None, Some(""), Some("unknown")] {
            assert_eq!(choice(asked, PromptMode::Auto), Choice::Auto);
            assert_eq!(choice(asked, PromptMode::Keys), Choice::Always(Style::KeyCaps));
            assert_eq!(choice(asked, PromptMode::PlayStation), Choice::Always(Style::PlayStation));
            assert_eq!(choice(asked, PromptMode::Xbox), Choice::Own);
        }
    }

    #[test]
    fn prompts_follow_the_device_used_last() {
        let every = [(false, false), (false, true), (true, false), (true, true)];
        for (playstation, other) in every {
            for bindings in [false, true] {
                let style = |last| style(last, playstation, other, bindings);
                assert_eq!(style(Some(LastInput::KeyboardMouse)), Some(Style::KeyCaps));
                assert_eq!(style(Some(LastInput::PlayStationPad)), Some(Style::PlayStation));
                assert_eq!(style(Some(LastInput::Pad)), None);
            }
        }
        // Nothing was used yet: what is there decides, a PlayStation pad first.
        let before = |playstation, other, bindings| style(None, playstation, other, bindings);
        assert_eq!(before(true, true, true), Some(Style::PlayStation));
        assert_eq!(before(false, true, true), None);
        assert_eq!(before(false, false, true), Some(Style::KeyCaps));
        assert_eq!(before(false, false, false), None);
    }
}
