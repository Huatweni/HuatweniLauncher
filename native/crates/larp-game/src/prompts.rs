//! Keyboard key caps or PlayStation symbols in place of the title's Xbox
//! button pictures.
//!
//! The title draws a control's prompt as an icon of one UI movie, picked by
//! an icon number, and has icons for gamepad controls only. [`key_caps`]
//! redraws that movie: each icon becomes the key that the keyboard's stand-in
//! gamepad binds to the icon's control. [`playstation`] redraws the letters
//! of the buttons as a PlayStation pad's symbols. [`hook`] hands the redrawn
//! movie to the title. The movie is recognised by its structure, and nothing
//! of it is kept here. Live icons check the device and active binding each
//! frame. The title's animated prompts keep their own pictures.

use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use larp_core::pad::{
    PadControl, VK_BACK, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RETURN, VK_RIGHT, VK_TAB, VK_UP,
    fallback_key,
};
use larp_formats::abc::{Abc, Body, Code, SPRITE_ASSET_ANCESTRY};
use larp_formats::gfx::{
    self, Change, Contour, Depth, Edge, Movie, Placement, Point, ShapeBody, Sprite,
};

#[cfg(windows)]
mod font;
#[cfg(windows)]
pub mod hook;
mod playstation;

/// What the icon movie's button pictures become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Key caps of the keys the keyboard's stand-in gamepad binds.
    KeyCaps,
    /// A PlayStation pad's symbols, in the title's own button frames.
    PlayStation,
}

impl Style {
    /// `movie` redrawn in this style, its lettering from `glyph`.
    #[cfg_attr(
        not(any(windows, test)),
        expect(dead_code, reason = "only the Windows hook redraws the movie")
    )]
    pub(crate) fn redraw(
        self,
        movie: &[u8],
        glyph: &dyn Fn(char) -> Option<Glyph>,
    ) -> Result<Vec<u8>, Refusal> {
        match self {
            Self::KeyCaps => key_caps(movie, glyph),
            Self::PlayStation => playstation::playstation(movie, glyph),
        }
    }
}

/// An offset from an image's base to an 8-byte pointer.
#[derive(Debug, Clone, Copy)]
pub struct PointerOffset(pub u32);

/// An offset from an image's base to a function's first instruction.
#[derive(Debug, Clone, Copy)]
pub struct CodeOffset(pub u32);

/// Where a build keeps what the hook needs.
#[derive(Debug, Clone, Copy)]
pub struct HookOffsets {
    /// The pointer through which the UI runtime calls the function that
    /// builds a movie's address from a request.
    pub movie_address_builder: PointerOffset,
    /// The function that assigns C text to a UI runtime string.
    pub string_assign: CodeOffset,
    /// The UI runtime's `ApplicationDomain.getDefinition(name)`, through
    /// which the title's movies look up each icon's class as they show it.
    pub class_lookup: CodeOffset,
    /// Its first instructions, whole, with no relative operand.
    pub class_lookup_entry: &'static [u8],
}

/// The icon numbers and the gamepad controls each one pictures: the
/// numbers in the class names of the icon movie's sprites (Series 1.0.2.1),
/// matched to the pictures the title's own icons show.
const ICONS: &[(u32, &[PadControl])] = {
    use PadControl as C;
    const LEFT: &[PadControl] = &[
        C::LeftStickUp,
        C::LeftStickLeft,
        C::LeftStickDown,
        C::LeftStickRight,
    ];
    const RIGHT: &[PadControl] = &[
        C::RightStickUp,
        C::RightStickLeft,
        C::RightStickDown,
        C::RightStickRight,
    ];
    const PAD: &[PadControl] = &[C::Up, C::Down, C::Left, C::Right];
    &[
        (4, &[C::Up]),
        (5, &[C::Down]),
        (6, &[C::Left]),
        (7, &[C::Right]),
        (8, PAD),
        (9, PAD),
        (10, &[C::Up, C::Down]),
        (11, &[C::Left, C::Right]),
        (12, &[C::LeftStickUp]),
        (13, &[C::LeftStickDown]),
        (14, &[C::LeftStickLeft]),
        (15, &[C::LeftStickRight]),
        (16, &[C::LeftStick]),
        (17, LEFT),
        (18, &[C::LeftStickUp, C::LeftStickDown]),
        (19, &[C::LeftStickLeft, C::LeftStickRight]),
        (20, LEFT),
        (21, &[C::RightStickUp]),
        (22, &[C::RightStickDown]),
        (23, &[C::RightStickLeft]),
        (24, &[C::RightStickRight]),
        (25, &[C::RightStick]),
        (26, RIGHT),
        (27, &[C::RightStickUp, C::RightStickDown]),
        (28, &[C::RightStickLeft, C::RightStickRight]),
        (29, RIGHT),
        (30, &[C::A]),
        (31, &[C::B]),
        (32, &[C::X]),
        (33, &[C::Y]),
        (34, &[C::LeftShoulder]),
        (35, &[C::LeftTrigger]),
        (36, &[C::RightShoulder]),
        (37, &[C::RightTrigger]),
        (38, &[C::Menu]),
        (39, &[C::View]),
        (58, LEFT),
        (59, RIGHT),
    ]
};

/// A movie with fewer icons than this is not the icon movie.
const FEWEST_ICONS: usize = 20;
/// Controls whose icons the icon movie has besides.
const FACE_BUTTONS: [PadControl; 4] = [PadControl::A, PadControl::B, PadControl::X, PadControl::Y];

/// One icon cell: 64 pixels of 20 twips, the size of the title's own icon
/// pictures (Series 1.0.2.1).
const CELL_TWIPS: i32 = 1280;
/// The cap's distance from the cell's edge and its corner radius.
const CAP_MARGIN_TWIPS: i32 = 50;
const CAP_RADIUS_TWIPS: i32 = 220;
/// The label's distance from the cell's edge.
const LABEL_MARGIN_TWIPS: i32 = 250;
/// The tallest a row of a label is drawn: half the cell, so that a letter
/// and a sign of one key are drawn the same height.
const TALLEST_ROW_TWIPS: f64 = 640.0;
/// The distance between a label's two rows, in ems.
const ROW_EMS: f64 = 1.05;

const WHITE: [u8; 4] = [0xFF; 4];
const BLACK: [u8; 4] = [0, 0, 0, 0xFF];

/// A position in ems, x right; y up from the baseline in a glyph, down from
/// the first row's baseline once placed in a label.
pub(crate) type EmPoint = [f64; 2];

/// A character's outline, outer contours clockwise, and how far the pen
/// moves after it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Glyph {
    pub(crate) contours: Vec<Contour<EmPoint>>,
    pub(crate) advance_ems: f64,
}

// These three internal labels have outlines even when the interface font has no mouse symbols.
fn mouse_glyph(c: char) -> Option<Glyph> {
    let selected = match c {
        '\u{e001}' => 0,
        '\u{e002}' => 2,
        '\u{e003}' => 1,
        _ => return None,
    };
    let path = |points: &[[i32; 2]]| {
        let em = |[x, y]: [i32; 2]| [x as f64 / 24., (20 - y) as f64 / 24.];
        Contour {
            start: em(points[0]),
            edges: points.iter().cycle().skip(1).take(points.len()).map(|&p| Edge::Line(em(p))).collect(),
        }
    };
    // Clockwise shell with counterclockwise openings for the palm and unpressed buttons.
    let mut contours = vec![
        path(&[[0,6],[1,3],[3,1],[6,0],[10,0],[13,1],[15,3],[16,6],[16,14],[15,17],[12,20],[9,21],[7,21],[4,20],[1,17],[0,14]]),
        path(&[[2,11],[2,14],[3,16],[5,18],[7,19],[9,19],[11,18],[13,16],[14,14],[14,11]]),
    ];
    for (index, hole) in [
        path(&[[2,6],[2,9],[5,9],[5,3],[3,4]]),
        path(&[[7,2],[7,9],[9,9],[9,2]]),
        path(&[[11,3],[11,9],[14,9],[14,6],[13,4]]),
    ].into_iter().enumerate() {
        if index != selected {
            contours.push(hole);
        }
    }
    Some(Glyph { contours, advance_ems: 0.78 })
}

/// What a key cap shows for a virtual key; `None` for a key without one.
/// Mouse buttons (virtual keys 1, 2, 4, 5 and 6) and the modifiers are there
/// for the mouse and keyboard bindings ([`use_bound_keys`]); the stand-in
/// pad binds none of them.
fn key_label(virtual_key: u8) -> Option<&'static str> {
    const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
    const DIGITS: &str = "0123456789";
    Some(match virtual_key {
        0x01 => "\u{e001}",
        0x02 => "\u{e002}",
        0x04 => "\u{e003}",
        0x05 => "M4",
        0x06 => "M5",
        VK_BACK => "\u{232B}",
        VK_TAB => "Tab",
        VK_RETURN => "\u{21B5}",
        0x10 | 0xA0 | 0xA1 => "Shift",
        0x11 | 0xA2 | 0xA3 => "Ctrl",
        0x12 | 0xA4 | 0xA5 => "Alt",
        0x14 => "Caps",
        VK_ESCAPE => "Esc",
        0x20 => "Space",
        0x21 => "PgUp",
        0x22 => "PgDn",
        0x23 => "End",
        0x24 => "Home",
        VK_LEFT => "\u{2190}",
        VK_UP => "\u{2191}",
        VK_RIGHT => "\u{2192}",
        VK_DOWN => "\u{2193}",
        0x2D => "Ins",
        0x2E => "Del",
        0x60..=0x69 => [
            "Num0", "Num1", "Num2", "Num3", "Num4", "Num5", "Num6", "Num7", "Num8", "Num9",
        ][usize::from(virtual_key - 0x60)],
        0x70 => "F1",
        0x71 => "F2",
        0x72 => "F3",
        0x73 => "F4",
        0x74 => "F5",
        0x75 => "F6",
        0x76 => "F7",
        0x77 => "F8",
        0x78 => "F9",
        0x79 => "F10",
        0x7A => "F11",
        0x7B => "F12",
        b'0'..=b'9' => {
            let at = usize::from(virtual_key - b'0');
            DIGITS.get(at..=at)?
        }
        b'A'..=b'Z' => {
            // As the player's keyboard prints it ([`use_printed_letters`]).
            let letter = PRINTED.get().map_or(virtual_key, |p| p[usize::from(virtual_key - b'A')]);
            let at = usize::from(letter.wrapping_sub(b'A'));
            LETTERS.get(at..=at)?
        }
        _ => return None,
    })
}

/// The letter the player's keyboard prints where the US layout has each of A to Z, for
/// the letters read by their place (`larp_core::pad::LETTER_POSITIONS`): on AZERTY the
/// prompt for forward shows Z, the key pressed, not W. Unset: the US letters.
static PRINTED: OnceLock<[u8; 26]> = OnceLock::new();

/// Has the prompts name letters as `printed` gives them (`gameinput::printed_letters`).
/// Called before the hook is placed; `false` when given already.
pub fn use_printed_letters(printed: [u8; 26]) -> bool {
    PRINTED.set(printed).is_ok()
}

/// The keys F1's MOUSE AND KEYBOARD binds to each control (`bindings.ini`),
/// when it is on: the prompts show those in place of the stand-in pad's.
static BOUND_KEYS: OnceLock<Vec<(PadControl, Vec<u8>)>> = OnceLock::new();

/// Has the prompts show `keys` (each control's keys, first choice first)
/// instead of the stand-in pad's. Called before the hook is placed; `false`
/// when keys were given already. A control that none of its keys can name
/// (bound to the mouse wheel, or not at all: the right stick is the mouse)
/// keeps its gamepad picture.
pub fn use_bound_keys(keys: Vec<(PadControl, Vec<u8>)>) -> bool {
    BOUND_KEYS.set(keys).is_ok()
}

// Keep controller pictures and menu bindings independent of gameplay. The
// title caches icons, so swap the *keyboard child* of a live icon, never the
// icon class itself. One nibble per physical pad source holds the inverse
// mapping into the movie's prebuilt labels. Zero selects the usual key cap.
static DRIVING_KEYS: OnceLock<Vec<(PadControl, Vec<u8>)>> = OnceLock::new();
static KEY_CAPS: AtomicU64 = AtomicU64::new(0);
// Title icon numbers in 0x3000..0x300f source order.
const PAD_ICONS: [u32; 16] = [4, 7, 5, 6, 33, 31, 30, 32, 34, 35, 16, 36, 37, 25, 39, 38];
// The nine classic action sources in native_actions::FOOT. The runtime
// supplies their actual destinations, not a hard-coded layout permutation.
const FOOT_SOURCES: [u8; 9] = [6, 5, 7, 10, 11, 9, 12, 13, 4];
// Exit, horn, handbrake, brake, fire, accelerate. Enter and exit use the
// same Y binding, leaving one nibble value for each button's own driving cap.
const DRIVE_SOURCES: [u8; 6] = [4, 10, 6, 9, 11, 12];
/// Exit uses the normal keyboard Y cap. In the driving movie alone, its
/// unused sprite can therefore carry literal A while A holds the handbrake.
pub const LITERAL_A_SLOT: PadControl = PadControl::Y;
const LITERAL_A_ICON: u32 = PAD_ICONS[4];
const A_ICON: u32 = PAD_ICONS[6];
const FOOT_LOOK: usize = 3;
const DRIVE_LOOK: usize = FOOT_LOOK + FOOT_SOURCES.len() - 1;
const LITERAL_LOOK: usize = DRIVE_LOOK + DRIVE_SOURCES.len();
const _: () = assert!(FOOT_SOURCES[FOOT_SOURCES.len() - 1] == DRIVE_SOURCES[0] && LITERAL_LOOK - 2 <= 15);

pub fn use_driving_keys(keys: Vec<(PadControl, Vec<u8>)>) {
    let _ = DRIVING_KEYS.set(keys);
}

/// The key each pad button's picture shows now, a byte per button in the order of [`PAD_ICONS`]
/// (0: none said), and whether any are said at all ([`show_keys`]).
static SHOWN_KEYS: [AtomicU64; 2] = [const { AtomicU64::new(0) }; 2];
static KEYS_SHOWN: AtomicBool = AtomicBool::new(false);
static EVERY_KEY: AtomicBool = AtomicBool::new(false);
/// The keys the served movies have a cap of ([`key_class`]), a bit each.
static KEYS_DRAWN: [AtomicU64; 5] = [const { AtomicU64::new(0) }; 5];

// Multi-key labels occupy classes 256..320, separate from virtual keys.
static GROUPS: OnceLock<Vec<Vec<u8>>> = OnceLock::new();
static STICK: AtomicU64 = AtomicU64::new(0);
const DIRECTIONS: [u32; 13] = [8, 9, 10, 11, 12, 13, 14, 15, 17, 18, 19, 20, 58];

/// Pre-draw grouped directions (up, down, left, right) before installing the movie.
pub fn prepare_directions(layouts: impl IntoIterator<Item = [u8; 4]>) {
    let mut groups = Vec::new();
    for [up, down, left, right] in layouts {
        for group in [vec![up, down], vec![left, right], vec![up, left, down, right]] {
            if !group.contains(&0) && !groups.contains(&group) && groups.len() < 64 {
                groups.push(group);
            }
        }
    }
    let _ = GROUPS.set(groups);
}

/// Current left stick directions, up, down, left, right. Zero means unknown.
pub fn show_directions(keys: [u8; 4]) {
    STICK.store(u64::from(u32::from_le_bytes(keys)), Ordering::Relaxed);
}

fn direction_cap(number: u32, [u,d,l,r]: [u8; 4], groups: &[Vec<u8>]) -> Option<u16> {
    let keys: &[u8] = match number {
        12..=15 => return Some(u16::from([u,d,l,r][(number - 12) as usize])),
        10 | 18 => &[u,d],
        11 | 19 => &[l,r],
        8 | 9 | 17 | 20 | 58 => &[u,l,d,r],
        _ => return None,
    };
    groups.iter().position(|group| group == keys).map(|i| 256 + i as u16)
}

/// Has the icon movie carry a cap of every key, for [`show_keys`]. Said before the hook is placed.
pub fn draw_every_key() {
    EVERY_KEY.store(true, Ordering::Relaxed);
}

/// The key that does now what the game asks each pad button for, by the button's place in the title's 0x3000..0x300f: up, right, down, left, Y,
/// B, A, X, LB, LT, LS, RB, RT, RS, View, Menu. 0: this button keeps the cap it has without this. `None`: all of them do. Also the wheel
/// (0x0E up, 0x0F down) and the mouse's buttons. A picture on the screen follows in its next frame.
pub fn show_keys(keys: Option<[u8; 16]>) {
    let Some(keys) = keys else {
        KEYS_SHOWN.store(false, Ordering::Relaxed);
        return;
    };
    let (halves, _) = keys.as_chunks::<8>();
    for (at, half) in SHOWN_KEYS.iter().zip(halves) {
        let half = u64::from_le_bytes(*half);
        if at.load(Ordering::Relaxed) != half {
            at.store(half, Ordering::Relaxed);
        }
    }
    KEYS_SHOWN.store(true, Ordering::Relaxed);
}

/// The key said for the button at `source`, when there is a cap of it.
#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only the Windows hook asks"))]
fn shown_key(source: u8) -> Option<u16> {
    if !KEYS_SHOWN.load(Ordering::Relaxed) {
        return None;
    }
    let key = if source < 16 {
        let half = SHOWN_KEYS[usize::from(source / 8)].load(Ordering::Relaxed);
        u16::from(half.to_le_bytes()[usize::from(source % 8)])
    } else {
        let number = *DIRECTIONS.get(usize::from(source - 16))?;
        let keys = if number <= 11 {
            let [u,r,d,l,..] = SHOWN_KEYS[0].load(Ordering::Relaxed).to_le_bytes();
            [u,d,l,r]
        } else {
            (STICK.load(Ordering::Relaxed) as u32).to_le_bytes()
        };
        direction_cap(number, keys, GROUPS.get()?)?
    };
    (key != 0 && drawn(key)).then_some(key)
}

fn drawn(key: u16) -> bool {
    KEYS_DRAWN[usize::from(key / 64)].load(Ordering::Relaxed) >> (key % 64) & 1 != 0
}

/// The class of the cap of one key.
fn key_class(key: u16) -> Vec<u8> {
    format!("larp_key.K{key}").into_bytes()
}

/// What the cap of any key shows: [`key_label`]'s, and the keys that no pad's button is on by itself.
fn cap_label(key: u8) -> Option<String> {
    if let Some(label) = key_label(key) {
        return Some(label.to_owned());
    }
    Some(match key {
        0x0E => "MW\u{2191}".into(),
        0x0F => "MW\u{2193}".into(),
        0x13 => "Pause".into(),
        0x5B | 0x5C => "Win".into(),
        0x6A => "Num*".into(),
        0x6B => "Num+".into(),
        0x6D => "Num-".into(),
        0x6E => "Num.".into(),
        0x6F => "Num/".into(),
        0x90 => "NumLk".into(),
        0x91 => "ScrLk".into(),
        0xBA..=0xC0 | 0xDB..=0xDF | 0xE2 => printed_sign(key)?.to_string(),
        _ => return None,
    })
}

/// The sign the player's keyboard prints on a key beside the letters.
fn printed_sign(key: u8) -> Option<char> {
    #[cfg(windows)]
    {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{MAPVK_VK_TO_CHAR, MapVirtualKeyW};
        // SAFETY: a plain question. (The highest bit says that the key only adds an accent.)
        let sign = unsafe { MapVirtualKeyW(u32::from(key), MAPVK_VK_TO_CHAR) } & 0x7FFF_FFFF;
        if let Some(sign) = char::from_u32(sign).filter(|c| !c.is_control() && !c.is_whitespace()) {
            return Some(sign);
        }
    }
    let at = b"\xBA\xBB\xBC\xBD\xBE\xBF\xC0\xDB\xDC\xDD\xDE".iter().position(|&k| k == key)?;
    ";=,-./`[\\]'".chars().nth(at)
}

/// Icon movies with the caps of all keys: each movie with what key each of its icons shows.
pub(crate) type KeyMovies = Vec<(Vec<u8>, Vec<(u32, u16)>)>;

#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only the Windows hook draws key caps"))]
pub(crate) fn every_key(movie: &[u8], glyph: &dyn Fn(char) -> Option<Glyph>) -> KeyMovies {
    let mut labels: Vec<(u16, Vec<String>)> = (1..=u8::MAX)
        .filter_map(|key| Some((u16::from(key), vec![cap_label(key)?]))).collect();
    if let Some(groups) = GROUPS.get() {
        for (i, group) in groups.iter().enumerate() {
            if let Some(names) = group.iter().copied().map(cap_label).collect::<Option<Vec<_>>>() {
                labels.push((256 + i as u16, names));
            }
        }
    }
    // (A Shift is a Shift: the sides have one label and still a cap each, which costs little.)
    let mut out = Vec::new();
    let mut rest = labels.as_slice();
    while !rest.is_empty() {
        let (now, later) = rest.split_at(rest.len().min(PAD_ICONS.len()));
        rest = later;
        let of = |number| PAD_ICONS.iter().position(|&icon| icon == number).and_then(|at| now.get(at));
        let Ok((drawn, icons)) = draw_caps(movie, glyph, &|number| Some(of(number)?.1.iter().map(String::as_str).collect())) else { continue };
        let keys = icons.into_iter().filter_map(|number| Some((number, of(number)?.0))).collect();
        out.push((drawn, keys));
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct KeyCapLayout(u64);

impl KeyCapLayout {
    pub fn foot(mut destination: impl FnMut(u8) -> u8) -> Self {
        Self::inverse(FOOT_SOURCES, FOOT_LOOK, |source| Some(destination(source)), &[])
    }

    /// The input path supplies each *effective* destination, including
    /// handbrake suppression on boats and manual stick overrides.
    pub fn driving(destination: impl FnMut(u8) -> Option<u8>) -> Self {
        Self::driving_with_literals(destination, &[])
    }

    /// Use the button's filtered driving keys for otherwise unclaimed destinations.
    pub fn driving_with_literals(destination: impl FnMut(u8) -> Option<u8>, literal: &[u8]) -> Self {
        Self::inverse(DRIVE_SOURCES, DRIVE_LOOK, destination, literal)
    }

    fn inverse<const N: usize>(
        sources: [u8; N],
        first_look: usize,
        mut destination: impl FnMut(u8) -> Option<u8>,
        literal: &[u8],
    ) -> Self {
        let mut result = 0u64;
        let mut seen = 0u16;
        for (i, from) in sources.into_iter().enumerate() {
            let Some(to) = destination(from).filter(|to| *to < 16) else {
                continue;
            };
            let shift = to * 4;
            // Zero means the original label, including any ambiguous
            // destination. Codes 1..=15 select looks 3..=17.
            if seen & (1 << to) != 0 {
                result &= !(15 << shift);
            } else {
                seen |= 1 << to;
                result |= ((first_look + i - 2) as u64) << shift;
            }
        }
        // An explicit action wins, even when multiple actions share a button
        // and the inverse deliberately keeps its original label.
        for &to in literal {
            if to < 16 && seen & (1 << to) == 0 {
                result |= ((LITERAL_LOOK - 2) as u64) << (to * 4);
            }
        }
        Self(result)
    }

    pub fn show(self) {
        if KEY_CAPS.load(Ordering::Relaxed) != self.0 {
            KEY_CAPS.store(self.0, Ordering::Relaxed);
        }
    }

    fn code(self, source: u8) -> usize {
        (self.0 >> (source * 4)) as usize & 15
    }

    fn marker(self, source: u8) -> usize {
        let code = self.code(source);
        if code != 0 {
            return code + 2;
        }
        // A partial layout can route X to A with no replacement for X
        // (#1147, #1171). Don't also show Space on X when that key now
        // presses A. Keep the title's button picture until a route exists.
        if self.0 != 0
            && let Some(i) = FOOT_SOURCES.iter().position(|&from| from == source)
            && (0..16).any(|to| self.code(to) == FOOT_LOOK + i - 2)
        {
            return 0;
        }
        1
    }

    /// The original on-foot binding shown for this physical button.
    pub fn foot_label(self, source: u8) -> Option<u8> {
        let index = self.marker(source).checked_sub(FOOT_LOOK)?;
        FOOT_SOURCES.get(index).copied()
    }

    /// The source of the driving key cap assigned to this physical button.
    pub fn driving_label(self, source: u8) -> Option<u8> {
        let marker = self.marker(source);
        if marker == LITERAL_LOOK {
            return Some(source);
        }
        let index = marker.checked_sub(DRIVE_LOOK)?;
        DRIVE_SOURCES.get(index).copied()
    }
}

fn input_labels(controls: &[PadControl]) -> Option<Vec<&'static str>> {
    if EVERY_KEY.load(Ordering::Relaxed) {
        // Keep the original button for missing keys, including on static movies.
        return right_stick_mouse_labels(controls);
    }
    labels_for(BOUND_KEYS.get().map(Vec::as_slice), controls)
}

/// [`input_labels`] with the bound keys given: with them, a control shows
/// the first of its keys that has a label; without, the stand-in pad's key.
/// When KBM bindings are active and the right stick axes have no keyboard key
/// (the mouse drives the right stick), right-stick prompts show `Mouse` / `M↑`
/// instead of the controller `(R)` stick icon.
fn labels_for(
    bound: Option<&[(PadControl, Vec<u8>)]>,
    controls: &[PadControl],
) -> Option<Vec<&'static str>> {
    if let Some(bound) = bound {
        let direct: Option<Vec<&'static str>> = controls
            .iter()
            .map(|&control| {
                bound
                    .iter()
                    .filter(|(bound_to, _)| *bound_to == control)
                    .flat_map(|(_, keys)| keys)
                    .find_map(|&key| key_label(key))
            })
            .collect();
        if direct.is_some() {
            return direct;
        }
        return right_stick_mouse_labels(controls);
    }
    controls
        .iter()
        .map(|&control| key_label(fallback_key(control)))
        .collect()
}

/// Mouse key-cap labels for unbound right-stick icons in KBM mode.
fn right_stick_mouse_labels(controls: &[PadControl]) -> Option<Vec<&'static str>> {
    if controls.is_empty()
        || !controls.iter().all(|c| {
            matches!(
                c,
                PadControl::RightStickUp
                    | PadControl::RightStickDown
                    | PadControl::RightStickLeft
                    | PadControl::RightStickRight
            )
        })
    {
        return None;
    }
    match controls {
        [PadControl::RightStickUp] => Some(vec!["M\u{2191}"]),
        [PadControl::RightStickDown] => Some(vec!["M\u{2193}"]),
        [PadControl::RightStickLeft] => Some(vec!["M\u{2190}"]),
        [PadControl::RightStickRight] => Some(vec!["M\u{2192}"]),
        _ => Some(vec!["Mouse"]),
    }
}

/// The key cap: a rounded square, clockwise.
fn cap() -> Contour {
    let (low, high) = (CAP_MARGIN_TWIPS, CELL_TWIPS - CAP_MARGIN_TWIPS);
    let (near, far) = (low + CAP_RADIUS_TWIPS, high - CAP_RADIUS_TWIPS);
    let point = |x, y| Point { x, y };
    let corner = |cx, cy, x, y| Edge::Curve {
        control: point(cx, cy),
        to: point(x, y),
    };
    Contour {
        start: point(near, low),
        edges: vec![
            Edge::Line(point(far, low)),
            corner(high, low, high, near),
            Edge::Line(point(high, far)),
            corner(high, high, far, high),
            Edge::Line(point(near, high)),
            corner(low, high, low, far),
            Edge::Line(point(low, near)),
            corner(low, low, near, low),
        ],
    }
}

/// The labels of `keys` placed in the cell, from `glyphs`: in one row, or
/// in two rows of two keys for four. `None` when a character has no glyph.
fn label(keys: &[&str], glyphs: &HashMap<char, Glyph>) -> Option<Vec<Contour>> {
    let rows: Vec<String> = if keys.len() == 4 {
        keys.chunks(2).map(<[&str]>::concat).collect()
    } else {
        vec![keys.concat()]
    };
    // Each row's contours, x from the row's start, y down from the first
    // row's baseline.
    let mut placed: Vec<Vec<Contour<EmPoint>>> = Vec::new();
    let mut down = 0.0;
    for row in rows {
        let mut contours = Vec::new();
        let mut pen = 0.0;
        for character in row.chars() {
            let glyph = glyphs.get(&character)?;
            let place = |[x, y]: EmPoint| [x + pen, down - y];
            contours.extend(glyph.contours.iter().map(|contour| contour.map(place)));
            pen += glyph.advance_ems;
        }
        placed.push(contours);
        down += ROW_EMS;
    }
    let extent = |contours: &[Contour<EmPoint>], axis: usize| {
        contours
            .iter()
            .flat_map(Contour::points)
            .fold((f64::MAX, f64::MIN), |(low, high), point| {
                (low.min(point[axis]), high.max(point[axis]))
            })
    };
    let widths: Vec<(f64, f64)> = placed.iter().map(|row| extent(row, 0)).collect();
    let heights: Vec<(f64, f64)> = placed.iter().map(|row| extent(row, 1)).collect();
    let widest = widths
        .iter()
        .map(|(low, high)| high - low)
        .fold(0.0, f64::max);
    let tallest_row = heights
        .iter()
        .map(|(low, high)| high - low)
        .fold(0.0, f64::max);
    let (top, bottom) = heights
        .iter()
        .fold((f64::MAX, f64::MIN), |(low, high), &(a, b)| {
            (low.min(a), high.max(b))
        });
    if !(widest > 0.0 && tallest_row > 0.0) {
        return None;
    }
    let room = f64::from(CELL_TWIPS - 2 * LABEL_MARGIN_TWIPS);
    let scale = (room / widest)
        .min(room / (bottom - top))
        .min(TALLEST_ROW_TWIPS / tallest_row);
    let middle = f64::from(CELL_TWIPS) / 2.0;
    let mut contours = Vec::new();
    for (row, (low, high)) in placed.iter().zip(&widths) {
        // Inside the cell by construction, so the conversion keeps the value.
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a position inside one icon cell"
        )]
        let twips = |[x, y]: EmPoint| Point {
            x: (middle + (x - (low + high) / 2.0) * scale).round() as i32,
            y: (middle + (y - (top + bottom) / 2.0) * scale).round() as i32,
        };
        contours.extend(row.iter().map(|contour| contour.map(twips)));
    }
    Some(contours)
}

/// The icon number a class name ends in, after its last `_`.
fn icon_number(name: &[u8]) -> Option<u32> {
    let digits = name.get(name.iter().rposition(|&byte| byte == b'_')? + 1..)?;
    if digits.is_empty() || !digits.iter().all(u8::is_ascii_digit) {
        return None;
    }
    std::str::from_utf8(digits).ok()?.parse().ok()
}

/// The shapes a sprite places, back to front, when it is one still frame of
/// placements; `None` when it changes over time or masks.
fn still_shapes(sprite: &Sprite) -> Option<Vec<u16>> {
    let mut placed: Vec<(Depth, u16)> = sprite
        .placements
        .iter()
        .map(|placement| match placement.change {
            Change::Place(character) if placement.frame == 0 => Some((placement.depth, character)),
            Change::Place(_)
            | Change::Mask(_)
            | Change::Replace(_)
            | Change::Modify
            | Change::Remove
            | Change::Unread => None,
        })
        .collect::<Option<_>>()?;
    placed.sort_unstable();
    if placed.windows(2).any(|pair| pair[0].0 == pair[1].0) {
        return None;
    }
    Some(placed.into_iter().map(|(_, shape)| shape).collect())
}

/// The controls an icon number pictures.
fn controls(number: u32) -> Option<&'static [PadControl]> {
    ICONS
        .iter()
        .find(|(known, _)| *known == number)
        .map(|(_, controls)| *controls)
}

/// How many times each character is placed, anywhere in a movie. `None`
/// when a placement does not say what it places.
fn uses(sprites: &[Sprite], timeline: &[Placement]) -> Option<HashMap<u16, u32>> {
    let mut uses = HashMap::new();
    let placements = sprites
        .iter()
        .flat_map(|sprite| &sprite.placements)
        .chain(timeline);
    for placement in placements {
        match placement.change {
            Change::Place(character) | Change::Mask(character) | Change::Replace(character) => {
                *uses.entry(character).or_insert(0) += 1;
            }
            Change::Modify | Change::Remove => {}
            Change::Unread => return None,
        }
    }
    Some(uses)
}

/// Why a movie was not redrawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Refusal {
    /// It is not the icon movie.
    NotIconMovie,
    /// It is the icon movie, but it places something this module cannot read.
    Unreadable,
    /// It is the icon movie, but no icon of it could be drawn: a glyph is
    /// missing, or a shape is drawn elsewhere too.
    NothingDrawn,
}

/// The icon movie, read: the movie, and each icon that may be drawn anew,
/// as its number and its shapes back to front. An icon is left out when a
/// shape of it is drawn elsewhere too, or is not one shape this module
/// writes.
struct Icons<'a> {
    movie: Movie<'a>,
    icons: Vec<(u32, Vec<u16>)>,
}

/// Reads `movie` as the icon movie.
fn read_icons(movie: &[u8]) -> Result<Icons<'_>, Refusal> {
    let movie = Movie::parse(movie).ok_or(Refusal::NotIconMovie)?;
    // The class table first: it alone tells most movies apart. The first
    // class of each known number names that icon's sprite.
    let mut numbers = HashSet::new();
    let mut wanted: HashMap<u16, u32> = HashMap::new();
    for (sprite, name) in movie.classes().ok_or(Refusal::NotIconMovie)? {
        let Some(number) = icon_number(name).filter(|&n| controls(n).is_some()) else {
            continue;
        };
        if numbers.insert(number) {
            wanted.entry(sprite).or_insert(number);
        }
    }
    let has_icon = |button: PadControl| {
        ICONS
            .iter()
            .any(|&(number, controls)| controls == [button] && numbers.contains(&number))
    };
    if numbers.len() < FEWEST_ICONS || !FACE_BUTTONS.into_iter().all(has_icon) {
        return Err(Refusal::NotIconMovie);
    }
    if movie.defines_buttons() {
        return Err(Refusal::Unreadable);
    }
    let sprites = movie.sprites().ok_or(Refusal::Unreadable)?;
    let timeline = movie.timeline().ok_or(Refusal::Unreadable)?;
    let uses = uses(&sprites, &timeline).ok_or(Refusal::Unreadable)?;
    let mut icons: Vec<(u32, Vec<u16>)> = sprites
        .iter()
        .filter_map(|sprite| Some((wanted.remove(&sprite.id)?, still_shapes(sprite)?)))
        .collect();
    if icons.iter().filter(|(_, shapes)| shapes.len() >= 2).count() < FEWEST_ICONS {
        return Err(Refusal::NotIconMovie);
    }
    let definitions = movie.shape_counts();
    icons.retain(|(_, shapes)| {
        shapes
            .iter()
            .all(|shape| uses.get(shape) == Some(&1) && definitions.get(shape) == Some(&1))
    });
    Ok(Icons { movie, icons })
}

/// `movie` with each known icon drawn as a key cap, labelled with `glyph`'s
/// outlines.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only the Windows hook draws key caps")
)]
pub(crate) fn key_caps(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
) -> Result<Vec<u8>, Refusal> {
    draw_key_caps(movie, glyph, &input_labels)
}

fn draw_key_caps(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
    labels: &dyn Fn(&[PadControl]) -> Option<Vec<&'static str>>,
) -> Result<Vec<u8>, Refusal> {
    draw_caps(movie, glyph, &|number| labels(controls(number)?)).map(|(movie, _)| movie)
}

/// `movie` with the icons `labels` has something for, by their numbers, drawn as key caps, and which were.
fn draw_caps<'a>(
    movie: &[u8],
    glyph: &dyn Fn(char) -> Option<Glyph>,
    labels: &dyn Fn(u32) -> Option<Vec<&'a str>>,
) -> Result<(Vec<u8>, Vec<u32>), Refusal> {
    let Icons { movie, icons } = read_icons(movie)?;
    // The font is asked for each character once.
    let mut asked = HashSet::new();
    let mut glyphs: HashMap<char, Glyph> = HashMap::new();
    for character in icons
        .iter()
        .filter_map(|&(number, _)| labels(number))
        .flatten()
        .flat_map(str::chars)
    {
        if asked.insert(character)
            && let Some(found) = mouse_glyph(character).or_else(|| glyph(character))
        {
            glyphs.insert(character, found);
        }
    }
    let mut bodies: Vec<ShapeBody> = Vec::new();
    let mut drawn = Vec::new();
    for (number, shapes) in &icons {
        // The back shape becomes the cap, the next one the label, and any
        // further ones nothing.
        let [back, front, rest @ ..] = shapes.as_slice() else {
            continue;
        };
        let Some(keys) = labels(*number) else {
            continue;
        };
        let Some(label) = label(&keys, &glyphs).and_then(|label| gfx::shape(*front, BLACK, &label))
        else {
            continue;
        };
        // Fill style 0, as the title's own shapes have it: with the cap's
        // colour as style 1, the first screen stayed black in one run.
        bodies.push(gfx::shape(*back, WHITE, &[cap()]).ok_or(Refusal::Unreadable)?);
        bodies.push(label);
        for &shape in rest {
            bodies.push(gfx::shape(shape, BLACK, &[]).ok_or(Refusal::Unreadable)?);
        }
        drawn.push(*number);
    }
    if bodies.is_empty() {
        return Err(Refusal::NothingDrawn);
    }
    Ok((movie.replace_shapes(&bodies).ok_or(Refusal::Unreadable)?, drawn))
}

/// The start of the class name of each icon of the title's icon movie; the
/// icon number follows it.
pub(crate) const ICON_CLASS: &[u8] = b"platform_xbsx.input_icons.Main_Button_";

/// The package prefix the icon classes of a look are copied under, in
/// place of `platform_xbsx`: `None` for the title's own Xbox pictures.
pub(crate) fn alternate_platform(style: Option<Style>) -> &'static [u8] {
    match style {
        None => b"platform_xbox",
        Some(Style::KeyCaps) => b"platform_keys",
        Some(Style::PlayStation) => b"platform_ps5x",
    }
}

/// The looks in the order of [`LOOK_MARKERS`].
pub(crate) const LOOKS: [Option<Style>; 3] = [None, Some(Style::KeyCaps), Some(Style::PlayStation)];

/// The package prefix of the live icon classes, which show every look and
/// keep showing the one picked now.
pub(crate) const LIVE_PLATFORM: &[u8] = b"platform_live";

/// The class a live icon looks up each frame; the lookup hook answers it
/// with the marker of the look picked now ([`LOOK_MARKERS`]).
pub(crate) const LOOK_PROBE: &[u8] = b"larp_look.Current";

/// Three standard looks plus the current on-foot and driving key caps.
pub(crate) const LOOK_MARKERS: [&[u8]; LITERAL_LOOK + 1] = [
    b"larp_look.L0", b"larp_look.L1", b"larp_look.L2", b"larp_look.L3", b"larp_look.L4",
    b"larp_look.L5", b"larp_look.L6", b"larp_look.L7", b"larp_look.L8", b"larp_look.L9",
    b"larp_look.L10", b"larp_look.L11", b"larp_look.L12", b"larp_look.L13",
    b"larp_look.L14", b"larp_look.L15", b"larp_look.L16", b"larp_look.L17",
];

const CAP_PROBE: &[u8] = b"larp_look.Cap";
const DRIVE_PLATFORM: &[u8] = b"platform_drive";

// One ASCII suffix per input keeps the lookup on the UI thread constant time.
fn cap_probe(number: u32) -> Option<Vec<u8>> {
    let source = PAD_ICONS.iter().chain(&DIRECTIONS).position(|&icon| icon == number)?;
    let mut name = CAP_PROBE.to_owned();
    name.push(b'A' + source as u8);
    Some(name)
}

fn cap_number(probe: &[u8]) -> Option<u8> {
    let [source] = *probe.strip_prefix(CAP_PROBE)? else { return None };
    (b'A'..b'A' + (16 + DIRECTIONS.len()) as u8).contains(&source).then(|| source - b'A')
}

/// The base of the live icon classes.
const LIVE_BASE: &[u8] = b"larp_live.LiveIcon";

/// The class name of icon `number` under `platform`.
pub(crate) fn icon_class(platform: &[u8], number: u32) -> Vec<u8> {
    let mut class = platform.to_vec();
    class.extend(ICON_CLASS.get(b"platform_xbsx".len()..).unwrap_or_default());
    class.extend(number.to_string().bytes());
    class
}

/// The icon numbers of one look that a movie made by [`with_alternates`]
/// exports, as bits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Exported {
    pub(crate) style: Option<Style>,
    pub(crate) numbers: u64,
}

/// Defines the live icon classes in `abc`: the markers, the base, and for
/// each number of `numbers` a live class whose instances hold an instance
/// of that icon in each look (`classes`: the class of each look of
/// [`LOOKS`]) and show the one whose marker the probe answers with, frame
/// by frame.
fn live_classes(abc: &mut Abc, numbers: &[(u32, Vec<Vec<u8>>)], any_key: bool) -> Option<()> {
    let object = abc.ancestry(&SPRITE_ASSET_ANCESTRY[..1]);
    let sprite = abc.ancestry(&SPRITE_ASSET_ANCESTRY[..6]);
    let markers: Vec<u32> = LOOK_MARKERS
        .iter()
        .map(|marker| abc.class_name(marker))
        .collect::<Option<_>>()?;
    for &marker in &markers {
        let constructor = Body {
            parameters: 0,
            max_stack: 1,
            locals: 1,
            code: Code::new().getlocal(0).pushscope().getlocal(0).constructsuper(0).returnvoid(),
        };
        abc.class(marker, &object, constructor, &[], Vec::new())?;
    }
    // Most icons retain their original three children. Only the small
    // group with alternate key caps needs the rest. No glyph work per frame.
    for (count, base_name) in [(3, LIVE_BASE), (LOOK_MARKERS.len(), &b"larp_live.GameplayIcon"[..])] {
        if !numbers.iter().any(|(_, classes)| classes.len() == count) {
            continue;
        }
        live_base(abc, numbers, &sprite, &markers[..count], base_name, any_key && count > 3)?;
    }
    Some(())
}

fn live_base(
    abc: &mut Abc,
    numbers: &[(u32, Vec<Vec<u8>>)],
    sprite: &[u32],
    markers: &[u32],
    base_name: &[u8],
    any_key: bool,
) -> Option<()> {
    let count = markers.len();
    let base = abc.class_name(base_name)?;
    let slots: Vec<_> = (0..count)
        .map(|n| abc.qname(b"", format!("larpLook{n}").as_bytes()))
        .collect();
    let probe_slot = abc.qname(b"", b"larpProbe");
    let current_slot = abc.qname(b"", b"larpCurrent");
    let frame = abc.qname(b"", b"larpFrame");
    let add_child = abc.qname(b"", b"addChild");
    let add_listener = abc.qname(b"", b"addEventListener");
    let enter_frame = abc.string(b"enterFrame");
    let domain = abc.qname(b"flash.system", b"ApplicationDomain");
    let current_domain = abc.qname(b"", b"currentDomain");
    let get_definition = abc.qname(b"", b"getDefinition");
    let visible = abc.qname(b"", b"visible");

    // constructor(looks..., probe): an instance of each, added as
    // children; the frame handler run now and on every frame (a weak
    // listener, so the icon is not kept alive by it).
    let mut code = Code::new().getlocal(0).pushscope().getlocal(0).constructsuper(0);
    for (index, &slot) in slots.iter().enumerate() {
        code = code.getlocal(0).getlocal(index as u8 + 1).construct(0).setproperty(slot);
    }
    for &slot in &slots {
        code = code.getlocal(0).getlocal(0).getproperty(slot).callpropvoid(add_child, 1);
    }
    code = code.getlocal(0).getlocal(count as u8 + 1).setproperty(probe_slot);
    code = code
        .getlocal(0)
        .pushstring(enter_frame)
        .getlocal(0)
        .getproperty(frame)
        .pushfalse()
        .pushbyte(0)
        .pushtrue()
        .callpropvoid(add_listener, 5)
        .getlocal(0)
        .pushnull()
        .callpropvoid(frame, 1)
        .returnvoid();
    let constructor = Body {
        parameters: count as u32 + 1,
        max_stack: 8,
        locals: count as u32 + 2,
        code,
    };
    // larpFrame(event): the look picked now is the marker the probe gives;
    // each look's instance is visible when it is that look's, the Xbox one
    // also when the probe gives neither other marker.
    let mut code = Code::new()
        .getlocal(0)
        .pushscope()
        .getlex(domain)
        .getproperty(current_domain)
        .getlocal(0)
        .getproperty(probe_slot)
        .callproperty(get_definition, 1)
        .setlocal(2)
        .getlocal(2)
        .getlocal(0)
        .getproperty(current_slot)
        .strictequals();
    // AVM2 iffalse +1 (relative signed 24-bit offset): skip the one-byte
    // returnvoid only when the marker has changed. Stable icons do a single
    // probe and comparison, with no repeated child visibility writes.
    code.0.extend([0x12, 1, 0, 0]);
    code = code.returnvoid().getlocal(0).getlocal(2).setproperty(current_slot);
    for look in 1..count {
        code = code
            .getlocal(0)
            .getproperty(slots[look])
            .getlocal(2)
            .getlex(markers[look])
            .strictequals()
            .setproperty(visible);
    }
    code = code.getlocal(0).getproperty(slots[0]).pushtrue();
    for &marker in &markers[1..] {
        code = code.getlocal(2).getlex(marker).strictequals().not().bitand();
    }
    let key_slot = abc.qname(b"", b"larpKey");
    if any_key {
        // An answer that is no marker is the class of a key's cap: the one cap
        // made when it is asked for, and none of the looks. (No answer at all
        // is the Xbox look, as without keys.)
        let remove_child = abc.qname(b"", b"removeChild");
        let mut is_key = Code::new().getlocal(2).convert_b();
        for &marker in markers {
            is_key = is_key.getlocal(2).getlex(marker).strictequals().not().bitand();
        }
        code.0.extend(is_key.convert_b().setlocal(3).getlocal(3).not().bitand().0);
        code = code.convert_b().setproperty(visible);
        let gone = Code::new()
            .getlocal(0).getlocal(0).getproperty(key_slot).callpropvoid(remove_child, 1)
            .getlocal(0).pushnull().setproperty(key_slot);
        let made = Code::new()
            .getlocal(0).getlocal(2).construct(0).setproperty(key_slot)
            .getlocal(0).getlocal(0).getproperty(key_slot).callpropvoid(add_child, 1);
        code = code.getlocal(0).getproperty(key_slot).convert_b();
        code = only_if_true(code, &gone)?.getlocal(3);
        code = only_if_true(code, &made)?.returnvoid();
    } else {
        code = code.convert_b().setproperty(visible).returnvoid();
    }
    let on_frame = Body {
        parameters: 1,
        max_stack: 6,
        locals: if any_key { 4 } else { 3 },
        code,
    };
    let mut members = slots;
    members.extend([probe_slot, current_slot]);
    if any_key {
        members.push(key_slot);
    }
    abc.class(base, sprite, constructor, &members, vec![(frame, on_frame)])?;

    let mut live_ancestry = sprite.to_vec();
    live_ancestry.push(base);
    for (number, classes) in numbers {
        if classes.len() != count {
            continue;
        }
        let name = abc.class_name(&icon_class(LIVE_PLATFORM, *number))?;
        let mut code = Code::new().getlocal(0).pushscope().getlocal(0);
        for class in classes {
            let class = abc.class_name(class)?;
            code = code.getlex(class);
        }
        let probe = if count == 3 { abc.string(LOOK_PROBE) } else { abc.string(&cap_probe(*number)?) };
        code = code.pushstring(probe).constructsuper(count as u32 + 1).returnvoid();
        let constructor = Body {
            parameters: 0,
            max_stack: count as u32 + 2,
            locals: 1,
            code,
        };
        abc.class(name, &live_ancestry, constructor, &[], Vec::new())?;
    }
    Some(())
}

/// `code` with `then` after it, run only when the value `code` leaves is true.
fn only_if_true(mut code: Code, then: &Code) -> Option<Code> {
    // AVM2 iffalse, with how far to go in three bytes.
    let [a, b, c, 0] = u32::try_from(then.0.len()).ok().filter(|&n| n < 1 << 23)?.to_le_bytes() else { return None };
    code.0.extend([0x12, a, b, c]);
    code.0.extend(&then.0);
    Some(code)
}

fn add_gameplay_caps(classes: &mut Vec<Vec<u8>>, number: u32, key_icons: u64, driving_icons: u64) {
    let keyboard = alternate_platform(Some(Style::KeyCaps));
    for source in FOOT_SOURCES {
        let icon = PAD_ICONS[usize::from(source)];
        let shown = if key_icons & (1 << icon) != 0 { icon } else { number };
        classes.push(icon_class(keyboard, shown));
    }
    // Exit already has the last on-foot look (Y).
    let driving = |icon| {
        if driving_icons & (1u64 << icon) != 0 {
            icon_class(DRIVE_PLATFORM, icon)
        } else {
            icon_class(keyboard, number)
        }
    };
    for &source in &DRIVE_SOURCES[1..] {
        classes.push(driving(PAD_ICONS[usize::from(source)]));
    }
    classes.push(match number {
        A_ICON => driving(LITERAL_A_ICON),
        LITERAL_A_ICON => icon_class(keyboard, number),
        _ => driving(number),
    });
}

/// `base` (an icon movie, as the title's or redrawn) with a copy of each
/// icon of every movie of `looks` (the title's icon movie and its redrawn
/// copies) exported again under that look's [`alternate_platform`], and a
/// live class for each icon ([`LIVE_PLATFORM`]) that shows the look picked
/// now, frame by frame. An icon is copied when it is one still frame of
/// shapes of its own; which were is returned, per look.
#[cfg_attr(
    not(any(windows, test)),
    expect(dead_code, reason = "only the Windows hook serves the icon movie")
)]
pub(crate) fn with_alternates(
    base: &[u8],
    looks: &[(Option<Style>, &[u8])],
    driving: Option<&[u8]>,
    keys: &KeyMovies,
) -> Result<(Vec<u8>, Vec<Exported>), Refusal> {
    let movie = Movie::parse(base).ok_or(Refusal::NotIconMovie)?;
    let read: Vec<(Option<Style>, Icons)> = looks
        .iter()
        .map(|&(style, bytes)| Ok((style, read_icons(bytes)?)))
        .collect::<Result<_, Refusal>>()?;
    let mut copies = Vec::new();
    let mut exported = Vec::with_capacity(read.len());
    for (style, icons) in &read {
        let mut sprites: HashMap<u32, u16> = HashMap::new();
        for (sprite, name) in icons.movie.classes().ok_or(Refusal::Unreadable)? {
            if let Some(number) = name.strip_prefix(ICON_CLASS).and_then(|_| icon_number(name)) {
                sprites.entry(number).or_insert(sprite);
            }
        }
        let mut numbers = 0u64;
        for &(number, _) in &icons.icons {
            let Some(&sprite) = sprites.get(&number) else {
                continue;
            };
            if number >= u64::BITS {
                continue;
            }
            let class = icon_class(alternate_platform(*style), number);
            copies.push(gfx::SpriteCopy { from: &icons.movie, sprite, class });
            numbers |= 1 << number;
        }
        exported.push(Exported { style: *style, numbers });
    }
    if copies.is_empty() {
        return Err(Refusal::NothingDrawn);
    }
    let driving = driving.and_then(|bytes| read_icons(bytes).ok());
    let mut driving_icons = 0u64;
    if let Some(icons) = &driving {
        for (sprite, name) in icons.movie.classes().ok_or(Refusal::Unreadable)? {
            let Some(number) = name.strip_prefix(ICON_CLASS).and_then(|_| icon_number(name)) else {
                continue;
            };
            if !matches!(number, 16 | 30..=32 | LITERAL_A_ICON | 35..=37)
                || driving_icons & (1 << number) != 0
            {
                continue;
            }
            let Some((_, shapes)) = icons.icons.iter().find(|&&(n, _)| n == number) else {
                continue;
            };
            // A missing key or glyph leaves the original Y picture in this
            // slot. Only copy it for A when the cap was actually drawn.
            if number == LITERAL_A_ICON {
                let Some((_, original)) = read.iter().find(|(style, _)| style.is_none()) else {
                    continue;
                };
                if shapes.iter().all(|&id| icons.movie.shape_look(id) == original.movie.shape_look(id)) {
                    continue;
                }
            }
            let class = icon_class(DRIVE_PLATFORM, number);
            copies.push(gfx::SpriteCopy { from: &icons.movie, sprite, class });
            driving_icons |= 1 << number;
        }
    }
    // The cap of each key, of the icon that shows it in its movie.
    let key_movies: Vec<(Icons, &[(u32, u16)])> =
        keys.iter().filter_map(|(bytes, keys)| Some((read_icons(bytes).ok()?, &**keys))).collect();
    let mut any_key = false;
    for (icons, keys) in &key_movies {
        for (sprite, name) in icons.movie.classes().ok_or(Refusal::Unreadable)? {
            let number = name.strip_prefix(ICON_CLASS).and_then(|_| icon_number(name));
            if let Some(&(_, key)) = keys.iter().find(|&&(of, _)| Some(of) == number) {
                let class = key_class(key);
                if !copies.iter().any(|copy| copy.class == class) {
                    copies.push(gfx::SpriteCopy { from: &icons.movie, sprite, class });
                    any_key = true;
                }
            }
        }
    }
    let mut abc = Abc::new();
    for copy in &copies {
        abc.sprite_asset(&copy.class).ok_or(Refusal::Unreadable)?;
    }
    // A live class for each icon some look has; a look without it shows the
    // first look that has it.
    let any = exported.iter().fold(0, |all, look| all | look.numbers);
    let key_icons = exported.iter().find(|look| look.style == Some(Style::KeyCaps))
        .map_or(0, |look| look.numbers);
    let live: Vec<_> = (0..u64::BITS)
        .filter(|number| any & (1 << number) != 0)
        .map(|number| {
            let first = exported
                .iter()
                .find(|look| look.numbers & (1 << number) != 0)
                .map_or(None, |look| look.style);
            let class = |style: Option<Style>| {
                let has = exported
                    .iter()
                    .any(|look| look.style == style && look.numbers & (1 << number) != 0);
                icon_class(alternate_platform(if has { style } else { first }), number)
            };
            let mut classes = LOOKS.map(class).to_vec();
            if key_icons & (1 << number) != 0 && PAD_ICONS.contains(&number) {
                add_gameplay_caps(&mut classes, number, key_icons, driving_icons);
            } else if any_key && DIRECTIONS.contains(&number) {
                classes.resize(LOOK_MARKERS.len(), classes[0].clone());
            }
            (number, classes)
        })
        .collect();
    live_classes(&mut abc, &live, any_key).ok_or(Refusal::Unreadable)?;
    let abc = abc.do_abc().ok_or(Refusal::Unreadable)?;
    let combined = movie.with_sprite_copies(&copies, &abc).ok_or(Refusal::Unreadable)?;
    Ok((combined, exported))
}

/// Hand-built movies for the tests of this module and of [`hook`].
#[cfg(test)]
pub(crate) mod fixtures {
    use super::ICONS;

    pub(crate) const END: u16 = 0;
    pub(crate) const SHOW_FRAME: u16 = 1;
    pub(crate) const PLACE_OBJECT_2: u16 = 26;
    pub(crate) const DEFINE_SHAPE_3: u16 = 32;
    pub(crate) const DEFINE_SPRITE: u16 = 39;
    pub(crate) const PLACE_OBJECT_3: u16 = 70;
    pub(crate) const SYMBOL_CLASS: u16 = 76;

    /// The first sprite id the fixtures give.
    pub(crate) const FIRST_SPRITE: u16 = 60_000;

    pub(crate) fn tag(code: u16, body: &[u8]) -> Vec<u8> {
        let mut bytes = ((code << 6) | 0x3F).to_le_bytes().to_vec();
        bytes.extend(u32::try_from(body.len()).unwrap().to_le_bytes());
        bytes.extend(body);
        bytes
    }

    /// A placement of `shape` at `depth`, with a matrix.
    pub(crate) fn place(depth: u16, shape: u16) -> Vec<u8> {
        let mut body = vec![0b110];
        body.extend(depth.to_le_bytes());
        body.extend(shape.to_le_bytes());
        tag(PLACE_OBJECT_2, &body)
    }

    /// A placement of `shape` at `depth` as a mask over deeper ones.
    pub(crate) fn mask(depth: u16, shape: u16) -> Vec<u8> {
        let mut body = vec![0x46];
        body.extend(depth.to_le_bytes());
        body.extend(shape.to_le_bytes());
        tag(PLACE_OBJECT_2, &body)
    }

    /// The body a hand-built movie gives the shape `id`.
    pub(crate) fn picture(id: u16) -> Vec<u8> {
        [id.to_le_bytes(), [0xAB, 0xCD]].concat()
    }

    /// A movie of `shapes`, then sprites of their own tags, then a class
    /// table naming characters.
    pub(crate) fn movie(
        shapes: &[u16],
        sprites: &[(u16, Vec<Vec<u8>>)],
        classes: &[(u16, String)],
    ) -> Vec<u8> {
        let mut bytes = b"GFX\x0b\0\0\0\0\0\0\x1e\x01\0".to_vec();
        for &shape in shapes {
            bytes.extend(tag(DEFINE_SHAPE_3, &picture(shape)));
        }
        for (id, own) in sprites {
            let mut body = [id.to_le_bytes(), [0, 0]].concat();
            body.extend(own.concat());
            body.extend(tag(END, &[]));
            bytes.extend(tag(DEFINE_SPRITE, &body));
        }
        let mut table = u16::try_from(classes.len()).unwrap().to_le_bytes().to_vec();
        for (id, name) in classes {
            table.extend(id.to_le_bytes());
            table.extend(name.bytes());
            table.push(0);
        }
        bytes.extend(tag(SYMBOL_CLASS, &table));
        bytes.extend(tag(END, &[]));
        let len = u32::try_from(bytes.len()).unwrap().to_le_bytes();
        bytes[4..8].copy_from_slice(&len);
        bytes
    }

    /// Every known icon with three shapes of its own, placed back to
    /// front: 100 times its number, and the two after it.
    pub(crate) fn known_icons() -> Vec<(u32, Vec<u16>)> {
        ICONS
            .iter()
            .map(|&(number, _)| {
                let first = 100 * u16::try_from(number).unwrap();
                (number, vec![first, first + 1, first + 2])
            })
            .collect()
    }

    /// The parts of a movie, for a test to change before it is built.
    pub(crate) struct Parts {
        pub(crate) shapes: Vec<u16>,
        pub(crate) sprites: Vec<(u16, Vec<Vec<u8>>)>,
        pub(crate) classes: Vec<(u16, String)>,
    }

    impl Parts {
        pub(crate) fn movie(&self) -> Vec<u8> {
            movie(&self.shapes, &self.sprites, &self.classes)
        }
    }

    /// The parts of a movie of `icons`, each a sprite placing its shapes at
    /// depths 1, 2 and so on, with a class named for its number.
    pub(crate) fn parts(icons: &[(u32, Vec<u16>)]) -> Parts {
        let mut shapes: Vec<u16> = icons
            .iter()
            .flat_map(|(_, shapes)| shapes.clone())
            .collect();
        shapes.sort_unstable();
        shapes.dedup();
        let sprite = |index: usize| FIRST_SPRITE + u16::try_from(index).unwrap();
        let sprites = icons
            .iter()
            .enumerate()
            .map(|(index, (_, shapes))| {
                let placed = (1..).zip(shapes).map(|(depth, &shape)| place(depth, shape));
                (sprite(index), placed.collect())
            })
            .collect();
        let classes = icons
            .iter()
            .enumerate()
            .map(|(index, (number, _))| (sprite(index), format!("platform_xbsx.input_icons.Main_Button_{number}")))
            .collect();
        Parts {
            shapes,
            sprites,
            classes,
        }
    }

    pub(crate) fn icon_movie(icons: &[(u32, Vec<u16>)]) -> Vec<u8> {
        parts(icons).movie()
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::collections::HashMap;
    use std::time::{Duration, Instant};

    use larp_core::pad::{PadControl, VK_BACK, VK_RETURN, fallback_key};
    use larp_formats::gfx::{Contour, Edge, Point};

    use super::fixtures::{
        DEFINE_SHAPE_3, PLACE_OBJECT_3, SHOW_FRAME, icon_movie, known_icons, mask, parts, picture,
        place, tag,
    };
    use super::{Glyph, ICONS, Refusal, controls, icon_number, input_labels, key_caps, key_label, label};

    #[test]
    fn direction_probes_use_only_matching_groups() {
        let groups = [vec![b'A', b'D'], vec![b'W', b'A', b'S', b'D']];
        let keys = [b'W', b'S', b'A', b'D'];
        assert_eq!(super::direction_cap(19, keys, &groups), Some(256));
        assert_eq!(super::direction_cap(17, keys, &groups), Some(257));
        assert_eq!(super::direction_cap(12, keys, &groups), Some(u16::from(b'W')));
        assert_eq!(super::direction_cap(10, keys, &groups), None);
        for (i, icon) in super::DIRECTIONS.into_iter().enumerate() {
            assert_eq!(super::cap_number(&super::cap_probe(icon).unwrap()), Some(16 + i as u8));
        }
    }

    #[test]
    fn gameplay_caps_follow_confirmed_bindings_and_leave_other_icons_alone() {
        use super::{KeyCapLayout, cap_number, cap_probe};
        let foot = KeyCapLayout::foot(|source| match source {
            6 => 10, 7 => 6, 10 => 5, 5 => 7, 11 => 12, 12 => 11, 9 => 8,
            other => other,
        });
        for (to, from) in [(10, 6), (6, 7), (5, 10), (7, 5), (12, 11), (11, 12), (8, 9), (4, 4), (13, 13)] {
            assert_eq!(foot.foot_label(to), Some(from));
            assert_eq!(foot.driving_label(to), (from == 4).then_some(4)); // shared enter/exit
        }
        assert_eq!(foot.marker(9), 0, "LT's key now presses LB");
        let collision = KeyCapLayout::foot(|_| 6);
        assert_eq!(collision.marker(6), 1);
        let last = KeyCapLayout::driving(|from| (from == 4).then_some(15));
        assert_eq!(last.driving_label(15), Some(4));
        assert_eq!(last.marker(15), foot.marker(4));
        for (source, icon) in super::PAD_ICONS.into_iter().enumerate() {
            assert_eq!(cap_number(&cap_probe(icon).unwrap()), Some(source as u8));
            assert_eq!(KeyCapLayout::default().marker(source as u8), 1);
        }
        assert_eq!(cap_number(b"larp_look.Capz"), None);
        assert_eq!(cap_number(b"larp_look.Capx0"), None);
        assert_eq!(cap_number(b"larp_look.Cap"), None);
        let car = KeyCapLayout::driving_with_literals(Some, &[7, 5]);
        assert_eq!(car.marker(7), super::LOOK_MARKERS.len() - 1);
        assert_eq!(car.driving_label(7), Some(7));
        assert_eq!(car.driving_label(5), Some(5));
        for source in super::DRIVE_SOURCES {
            assert_eq!(car.driving_label(source), Some(source));
        }
        let boat = KeyCapLayout::driving(|source| (source != 6).then_some(source));
        assert_eq!(boat.marker(6), 1, "no land handbrake on boats");
        assert_eq!(boat.driving_label(10), Some(10));
        let ambiguous = KeyCapLayout::driving_with_literals(|_| Some(7), &[7]);
        assert_eq!(ambiguous.marker(7), 1);
        assert_eq!(key_label(0x62), Some("Num2"));
    }

    #[test]
    fn a_partial_layout_does_not_show_the_jump_key_for_two_buttons() {
        use super::KeyCapLayout;
        let layout = |reload| KeyCapLayout::foot(|from| match from {
            6 => 10, 7 => 6, 10 => 5, 5 => reload,
            other => other,
        });
        let partial = layout(5);
        assert_eq!(partial.foot_label(6), Some(7)); // A gets Space
        assert_eq!(partial.marker(7), 0); // X has no keyboard route
        assert_eq!(partial.marker(5), 1); // B still works despite the collision
        assert_eq!(layout(7).foot_label(7), Some(5)); // R once the cycle is complete
        assert_eq!(KeyCapLayout::default().marker(7), 1); // menu X stays literal
    }

    #[test]
    fn look_prompts_match_the_stock_controls() {
        use PadControl as C;
        let move_right_stick = [C::RightStickUp, C::RightStickLeft];
        assert_eq!(input_labels(&move_right_stick), Some(vec!["I", "J"]));
        assert_eq!(input_labels(&[C::RightStick]), Some(vec!["H"]));
    }

    /// A square half an em wide on the baseline, clockwise with y up.
    fn square(_: char) -> Option<Glyph> {
        Some(Glyph {
            contours: vec![Contour {
                start: [0.0, 0.0],
                edges: [[0.0, 0.5], [0.5, 0.5], [0.5, 0.0], [0.0, 0.0]]
                    .map(Edge::Line)
                    .to_vec(),
            }],
            advance_ems: 0.6,
        })
    }

    /// A square glyph for each character of `text`.
    fn squares(text: &str) -> HashMap<char, Glyph> {
        text.chars()
            .filter_map(|character| Some((character, square(character)?)))
            .collect()
    }

    /// `movie` with `tag` as its first tag, after its 13-byte header.
    fn with_first_tag(movie: &[u8], tag: &[u8]) -> Vec<u8> {
        let mut bytes = [&movie[..13], tag, &movie[13..]].concat();
        let len = u32::try_from(bytes.len()).unwrap().to_le_bytes();
        bytes[4..8].copy_from_slice(&len);
        bytes
    }

    /// The tags of a fixture movie (all with long headers) after its
    /// 13-byte header: code and body.
    fn fixture_tags(movie: &[u8]) -> Vec<(u16, &[u8])> {
        let mut found = Vec::new();
        let mut at = 13;
        while at < movie.len() {
            let code = u16::from_le_bytes([movie[at], movie[at + 1]]) >> 6;
            let len = u32::from_le_bytes(movie[at + 2..at + 6].try_into().unwrap());
            let end = at + 6 + usize::try_from(len).unwrap();
            found.push((code, &movie[at + 6..end]));
            at = end;
        }
        found
    }

    /// The body of each shape tag of a fixture movie, by the shape's id.
    fn shape_bodies(movie: &[u8]) -> Vec<(u16, &[u8])> {
        fixture_tags(movie)
            .into_iter()
            .filter(|&(code, _)| code == DEFINE_SHAPE_3)
            .map(|(_, body)| (u16::from_le_bytes([body[0], body[1]]), body))
            .collect()
    }

    /// The fill a written shape has, after its id and 7 bytes of bounds.
    fn fill(body: &[u8]) -> &[u8] {
        &body[9..17]
    }

    const WHITE_FILL: [u8; 8] = [1, 0, 0xFF, 0xFF, 0xFF, 0xFF, 0, 0x10];
    const BLACK_FILL: [u8; 8] = [1, 0, 0, 0, 0, 0xFF, 0, 0x10];

    /// Checks that the shapes `redrawn` names were drawn anew and every
    /// other shape kept the fixtures' picture.
    fn redrawn_only(movie: &[u8], redrawn: impl Fn(u16) -> bool) {
        for (id, body) in shape_bodies(movie) {
            assert_eq!(body != picture(id), redrawn(id), "{id}");
        }
    }

    #[test]
    fn every_known_icon_becomes_a_white_cap_under_a_black_label() {
        let mut icons = known_icons();
        // An icon whose number is not a gamepad control keeps its picture.
        icons.push((3, vec![1, 2]));
        let original = icon_movie(&icons);

        let redrawn = key_caps(&original, &square).unwrap();

        let bodies = shape_bodies(&redrawn);
        assert_eq!(bodies.len(), 3 * ICONS.len() + 2);
        for (id, body) in bodies {
            let empty = [
                &id.to_le_bytes()[..],
                &[0x08, 0x00, 1, 0, 0, 0, 0, 0xFF, 0, 0x10, 0x00],
            ]
            .concat();
            match (id < 100, id % 100) {
                (true, _) => assert_eq!(body, picture(id), "{id}"),
                (false, 0) => assert_eq!(fill(body), WHITE_FILL, "{id}"),
                (false, 1) => assert_eq!(fill(body), BLACK_FILL, "{id}"),
                (false, _) => assert_eq!(body, empty, "{id}"),
            }
        }
        assert_eq!(
            redrawn[4..8],
            u32::try_from(redrawn.len()).unwrap().to_le_bytes()
        );
        // Sprites, classes and the end tag are as they were.
        let others = |movie| {
            fixture_tags(movie)
                .into_iter()
                .filter(|&(code, _)| code != DEFINE_SHAPE_3)
                .map(|(code, body)| (code, body.to_vec()))
                .collect::<Vec<_>>()
        };
        assert_eq!(others(&redrawn), others(&original));
    }

    #[test]
    fn a_movie_with_few_known_icons_is_not_the_icon_movie() {
        // 19 known numbers, the face buttons among them.
        let mut icons = known_icons();
        icons.retain(|&(number, _)| number >= 21);
        icons.truncate(19);
        icons.push((3, vec![1, 2]));

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
        assert_eq!(key_caps(b"GFX", &square), Err(Refusal::NotIconMovie));
    }

    #[test]
    fn a_movie_with_few_icons_of_two_shapes_is_not_the_icon_movie() {
        // Every number is known, but each icon is a single shape.
        let icons: Vec<(u32, Vec<u16>)> = known_icons()
            .into_iter()
            .map(|(number, shapes)| (number, shapes[..1].to_vec()))
            .collect();

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
    }

    #[test]
    fn a_movie_with_a_button_leaves_its_icons_alone() {
        // A button's records name characters too.
        let button = tag(34, &[1, 0, 0, 0, 0, 0]);
        let movie = with_first_tag(&icon_movie(&known_icons()), &button);

        assert_eq!(key_caps(&movie, &square), Err(Refusal::Unreadable));
    }

    #[test]
    fn a_movie_without_the_face_buttons_is_not_the_icon_movie() {
        let mut icons = known_icons();
        icons.retain(|&(number, _)| number != 33);

        assert_eq!(
            key_caps(&icon_movie(&icons), &square),
            Err(Refusal::NotIconMovie)
        );
    }

    #[test]
    fn a_movie_where_no_icon_can_be_drawn_is_left_alone() {
        assert_eq!(
            key_caps(&icon_movie(&known_icons()), &|_| None),
            Err(Refusal::NothingDrawn)
        );
    }

    #[test]
    fn many_classes_and_sprites_are_looked_up_once_each() {
        // Classes that each named every sprite would take minutes here.
        let mut parts = parts(&known_icons());
        for id in 1..=59_999u16 {
            parts.classes.push((id, "extra_4".to_owned()));
            parts.sprites.push((id, Vec::new()));
        }

        let movie = parts.movie();

        let started = Instant::now();
        let redrawn = key_caps(&movie, &square);

        assert!(redrawn.is_ok());
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "{:?}",
            started.elapsed()
        );
    }

    #[test]
    fn an_icon_that_shares_a_shape_with_any_sprite_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // A sprite with no class draws icon 4's back shape too.
        parts.sprites.push((100, vec![place(1, 400)]));

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_placing_something_other_than_a_shape_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // Icon 4's label is no shape of the movie.
        parts.shapes.retain(|&shape| shape != 401);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_whose_shape_is_defined_twice_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        parts.shapes.push(400);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn an_icon_with_a_mask_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        parts.sprites[0].1[2] = mask(3, 402);

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn the_back_shape_is_found_by_depth_not_by_tag_order_or_id() {
        let icons = known_icons();
        let mut parts = parts(&icons);
        // Every icon places its shapes in id order, at depths 3, 2 and 1.
        for ((_, own), (_, shapes)) in parts.sprites.iter_mut().zip(&icons) {
            *own = (1..=3)
                .rev()
                .zip(shapes)
                .map(|(depth, &shape)| place(depth, shape))
                .collect();
        }

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        for (id, body) in shape_bodies(&redrawn) {
            match id % 100 {
                2 => assert_eq!(fill(body), WHITE_FILL, "{id}"),
                1 => assert_eq!(fill(body), BLACK_FILL, "{id}"),
                _ => assert_eq!(body.len(), 13, "{id}"),
            }
        }
    }

    #[test]
    fn an_icon_that_changes_over_frames_keeps_its_picture() {
        let mut parts = parts(&known_icons());
        // Icon 4 places its last shape in a second frame.
        parts.sprites[0].1.insert(2, tag(SHOW_FRAME, &[]));

        let redrawn = key_caps(&parts.movie(), &square).unwrap();

        redrawn_only(&redrawn, |id| id / 100 != 4);
    }

    #[test]
    fn a_placement_that_cannot_be_read_leaves_the_movie_alone() {
        let mut parts = parts(&known_icons());
        parts
            .sprites
            .push((100, vec![tag(PLACE_OBJECT_3, &[0, 0, 1, 0])]));

        assert_eq!(key_caps(&parts.movie(), &square), Err(Refusal::Unreadable));
    }

    #[test]
    fn a_second_icon_with_a_number_keeps_its_picture() {
        let mut icons = known_icons();
        icons.push((30, vec![1, 2]));

        let redrawn = key_caps(&icon_movie(&icons), &square).unwrap();

        redrawn_only(&redrawn, |id| id >= 100);
    }

    #[test]
    fn an_icon_whose_key_has_no_glyph_keeps_its_picture() {
        let no_arrows = |character: char| {
            if ('\u{2190}'..='\u{2193}').contains(&character) {
                None
            } else {
                square(character)
            }
        };

        let redrawn = key_caps(&icon_movie(&known_icons()), &no_arrows).unwrap();

        // Icons 4 to 11 are the direction pad's, on the arrow keys.
        redrawn_only(&redrawn, |id| !(4..=11).contains(&(id / 100)));
    }

    #[test]
    fn the_enter_key_labels_the_a_button_and_backspace_the_b_button() {
        let only = |wanted: char| {
            move |character: char| {
                if character == wanted {
                    square(character)
                } else {
                    None
                }
            }
        };

        let enter = key_caps(&icon_movie(&known_icons()), &only('\u{21B5}')).unwrap();
        let backspace = key_caps(&icon_movie(&known_icons()), &only('\u{232B}')).unwrap();

        redrawn_only(&enter, |id| id / 100 == 30);
        redrawn_only(&backspace, |id| id / 100 == 31);
        assert_eq!(key_label(VK_RETURN), Some("\u{21B5}"));
        assert_eq!(key_label(VK_BACK), Some("\u{232B}"));
        assert_eq!(controls(30), Some(&[PadControl::A][..]));
        assert_eq!(controls(31), Some(&[PadControl::B][..]));
    }

    #[test]
    fn each_character_is_asked_for_once() {
        let asked = Cell::new(0);
        let counting = |character| {
            asked.set(asked.get() + 1);
            square(character)
        };

        key_caps(&icon_movie(&known_icons()), &counting).unwrap();

        // Arrows 4, letters 16, "Esc" and "Tab" 5 more, Enter and Backspace 2.
        assert_eq!(asked.get(), 27);
    }

    #[test]
    fn every_key_of_the_stand_in_pad_has_a_label() {
        for control in ICONS.iter().flat_map(|(_, controls)| controls.iter()) {
            assert!(key_label(fallback_key(*control)).is_some(), "{control:?}");
        }
        assert_eq!(key_label(0x1B), Some("Esc"));
        assert_eq!(key_label(b'Q'), Some("Q"));
        assert_eq!(key_label(0x70), Some("F1"));
        assert_eq!(key_label(0xFF), None);
    }

    #[test]
    fn mouse_caps_have_distinct_outlines_without_a_font() {
        let buttons = [1, 2, 4].map(|vk| {
            let marker = key_label(vk).unwrap();
            let c = marker.chars().next().unwrap();
            let glyph = super::mouse_glyph(c).unwrap();
            assert_eq!(glyph.contours.len(), 4);
            label(&[marker], &HashMap::from([(c, glyph)])).unwrap()
        });
        assert_ne!(buttons[0], buttons[1]);
        assert_ne!(buttons[0], buttons[2]);
        assert_ne!(buttons[1], buttons[2]);
    }

    #[test]
    fn bound_keys_name_each_control_by_its_first_key_with_a_label() {
        use super::labels_for;
        let bound = vec![
            (PadControl::A, vec![0x0E, 0x10, 0x0D]),
            (PadControl::RightTrigger, vec![0x01]),
            (PadControl::X, vec![0x20]),
            (PadControl::Y, vec![b'5']),
        ];
        assert_eq!(labels_for(Some(&bound), &[PadControl::A]), Some(vec!["Shift"]));
        assert_eq!(labels_for(Some(&bound), &[PadControl::RightTrigger]), Some(vec!["\u{e001}"]));
        assert_eq!(labels_for(Some(&bound), &[PadControl::X, PadControl::Y]), Some(vec!["Space", "5"]));
        // Not bound to keyboard keys (the right stick is the mouse): show Mouse key caps
        // instead of leaving the controller (R) stick icon.
        assert_eq!(labels_for(Some(&bound), &[PadControl::RightStickUp]), Some(vec!["M\u{2191}"]));
        assert_eq!(
            labels_for(
                Some(&bound),
                &[
                    PadControl::RightStickUp,
                    PadControl::RightStickLeft,
                    PadControl::RightStickDown,
                    PadControl::RightStickRight,
                ]
            ),
            Some(vec!["Mouse"])
        );
        // Unbound non-stick control still keeps its gamepad picture.
        assert_eq!(labels_for(Some(&bound), &[PadControl::View]), None);
        // Without bindings, the stand-in pad's keys.
        assert_eq!(labels_for(None, &[PadControl::A]), Some(vec!["\u{21B5}"]));
    }

    fn line(x: i32, y: i32) -> Edge {
        Edge::Line(Point { x, y })
    }

    #[test]
    fn one_character_is_centred_at_the_tallest_size() {
        // Half an em drawn 640 twips tall, around the middle of a 1280-twip
        // cell.
        assert_eq!(
            label(&["A"], &squares("A")),
            Some(vec![Contour {
                start: Point { x: 320, y: 960 },
                edges: vec![
                    line(320, 320),
                    line(960, 320),
                    line(960, 960),
                    line(320, 960)
                ],
            }])
        );
    }

    #[test]
    fn four_keys_are_set_in_two_rows_inside_the_margin() {
        let contours = label(&["A", "B", "C", "D"], &squares("ABCD")).unwrap();

        // 1.55 ems of height fill the 780 twips between the margins.
        let starts: Vec<Point> = contours.iter().map(|contour| contour.start).collect();
        assert_eq!(
            starts,
            [
                Point { x: 363, y: 502 },
                Point { x: 665, y: 502 },
                Point { x: 363, y: 1030 },
                Point { x: 665, y: 1030 },
            ]
        );
        assert_eq!(
            contours[0].edges,
            [
                line(363, 250),
                line(615, 250),
                line(615, 502),
                line(363, 502)
            ]
        );
    }

    #[test]
    fn two_keys_of_four_characters_stay_in_one_row() {
        let contours = label(&["Esc", "\u{21B5}"], &squares("Esc\u{21B5}")).unwrap();

        assert_eq!(contours.len(), 4);
        assert!(
            contours
                .iter()
                .all(|contour| contour.start.y == contours[0].start.y)
        );
    }

    #[test]
    fn a_label_with_a_character_without_a_glyph_is_not_drawn() {
        assert_eq!(label(&["A", "B"], &squares("A")), None);
        assert_eq!(label(&[], &squares("A")), None);
    }

    #[test]
    fn a_class_name_gives_the_number_after_its_last_underscore() {
        assert_eq!(icon_number(b"icon_12"), Some(12));
        assert_eq!(icon_number(b"a_b_7"), Some(7));
        assert_eq!(icon_number(b"7"), None);
        assert_eq!(icon_number(b"icon_"), None);
        assert_eq!(icon_number(b"icon_1a"), None);
        assert_eq!(icon_number(b""), None);
        assert_eq!(icon_number(b"icon_99999999999"), None);
    }

    #[test]
    fn live_a_and_x_select_separate_literal_and_handbrake_sprites() {
        use super::{KeyCapLayout, LITERAL_A_SLOT, Style, cap_number, cap_probe, draw_key_caps, labels_for};
        use larp_formats::gfx::Movie;

        let own = super::playstation::tests::title_like();
        let normal = [
            (PadControl::A, vec![0x10, VK_RETURN]),
            (PadControl::X, vec![0x20, b'X']),
            (PadControl::Y, vec![b'F']),
        ];
        let keys = draw_key_caps(&own, &square, &|c| labels_for(Some(&normal), c)).unwrap();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &keys)];
        let bindings = [
            (PadControl::A, vec![0x20]),
            (PadControl::X, vec![b'X']),
            (LITERAL_A_SLOT, vec![VK_RETURN]),
        ];
        let draw = |glyph: &dyn Fn(char) -> Option<Glyph>| {
            let driving = draw_key_caps(&own, glyph, &|c| labels_for(Some(&bindings), c)).unwrap();
            super::with_alternates(&keys, &looks, Some(&driving), &Vec::new()).unwrap().0
        };
        let combined = draw(&square);
        let movie = Movie::parse(&combined).unwrap();
        let classes = movie.classes().unwrap();
        let sprites = movie.sprites().unwrap();
        let driving_icons = classes.iter().filter(|(_, name)| name.starts_with(super::DRIVE_PLATFORM))
            .fold(0u64, |bits, (_, name)| bits | (1 << icon_number(name).unwrap()));
        let selected = |layout: KeyCapLayout, number| {
            let source = cap_number(&cap_probe(number).unwrap()).unwrap();
            let mut names = super::LOOKS
                .map(|style| super::icon_class(super::alternate_platform(style), number))
                .to_vec();
            super::add_gameplay_caps(&mut names, number, u64::MAX, driving_icons);
            let name = &names[layout.marker(source)];
            let &(id, _) = classes.iter().find(|(_, class)| *class == name.as_slice()).unwrap();
            let sprite = sprites.iter().find(|s| s.id == id).unwrap();
            let front = super::still_shapes(sprite).unwrap()[1];
            (name.clone(), movie.shape_look(front).unwrap())
        };
        let moved = KeyCapLayout::driving_with_literals(
            |from| Some(if from == 6 { 7 } else { from }), &[6, 7],
        );
        let land = KeyCapLayout::driving_with_literals(Some, &[6, 7]);
        let normal = KeyCapLayout::default();
        let partial = KeyCapLayout::foot(|from| match from {
            6 => 10, 7 => 6, 10 => 5, other => other,
        });
        assert_eq!(selected(partial, 30), selected(normal, 32));
        assert_eq!(selected(partial, 32).0, super::icon_class(super::alternate_platform(None), 32));
        let (literal, enter) = selected(moved, 30);
        assert_eq!(literal, super::icon_class(super::DRIVE_PLATFORM, 33));
        // The title draws its hold indicator separately. The same X icon
        // switches from Space to X while riding, unless handbrake owns X.
        let (riding_x, x_label) = selected(land, 32);
        assert_eq!(riding_x, super::icon_class(super::DRIVE_PLATFORM, 32));
        assert_eq!(x_label.high.y - x_label.low.y, super::TALLEST_ROW_TWIPS as i32);
        assert_ne!(x_label, selected(normal, 32).1);
        assert_eq!(selected(normal, 32).1, selected(land, 30).1);
        assert_eq!(selected(moved, 32), selected(land, 30));
        assert_eq!(selected(land, 30).0, super::icon_class(super::DRIVE_PLATFORM, 30));
        let collision = KeyCapLayout::driving_with_literals(|_| Some(6), &[6]);
        assert_eq!(selected(collision, 30), selected(normal, 30));
        assert_eq!(selected(moved, 33), selected(normal, 33));
        assert_ne!(enter, selected(normal, 30).1);
        assert_ne!(enter, selected(moved, 32).1);
        // The one square Enter glyph fills the row height. Shift and Space are wider.
        assert_eq!(enter.high.y - enter.low.y, super::TALLEST_ROW_TWIPS as i32);
        let missing = draw(&|ch| if ch == '\u{21B5}' { None } else { square(ch) });
        let missing = Movie::parse(&missing).unwrap();
        assert!(!missing.classes().unwrap().iter().any(|(_, name)| *name == literal.as_slice()));
    }

    #[test]
    fn the_served_icon_movie_exports_every_look_under_its_own_classes() {
        use larp_formats::gfx::{Change, Movie};

        use super::playstation::tests::title_like;
        use super::{ICON_CLASS, Style, alternate_platform, with_alternates};

        let own = title_like();
        let keys = Style::KeyCaps.redraw(&own, &square).unwrap();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &keys)];

        let (combined, exported) = with_alternates(&keys, &looks, Some(&keys), &Vec::new()).unwrap();

        let movie = Movie::parse(&combined).expect("a whole movie, its length in its header");
        let classes = movie.classes().unwrap();
        let sprites = movie.sprites().unwrap();
        let counts = movie.shape_counts();
        for icon in [16, 30, 31, 32, 35, 36, 37] {
            let drive = super::icon_class(super::DRIVE_PLATFORM, icon);
            let available = exported[1].numbers & (1 << icon) != 0;
            assert_eq!(classes.iter().any(|(_, class)| *class == drive.as_slice()), available);
        }
        for look in &exported {
            assert!(look.numbers.count_ones() >= 20, "{look:?}");
            for number in (0..u64::BITS).filter(|n| look.numbers & (1 << n) != 0) {
                let mut name = alternate_platform(look.style).to_vec();
                name.extend(&ICON_CLASS[b"platform_xbsx".len()..]);
                name.extend(number.to_string().bytes());
                let (sprite, _) = classes.iter().find(|(_, class)| *class == name.as_slice()).unwrap();
                // A sprite of its own, placing shapes of its own.
                let sprite = sprites.iter().find(|s| s.id == *sprite).unwrap();
                for placement in &sprite.placements {
                    if let Change::Place(shape) = placement.change {
                        assert_eq!(counts.get(&shape), Some(&1), "{name:?}");
                    }
                }
            }
        }
        // The title's own classes are kept, showing the base look.
        let base = Movie::parse(&keys).unwrap();
        for (id, class) in base.classes().unwrap() {
            assert!(classes.contains(&(id, class)));
        }
        assert_eq!(exported.iter().map(|look| look.style).collect::<Vec<_>>(), [None, Some(Style::KeyCaps)]);
    }

    #[test]
    fn a_cap_of_every_key_is_in_the_movie_and_the_key_said_is_shown() {
        use super::{KEYS_DRAWN, KeyCapLayout, Style, cap_label, every_key, key_class, show_keys, shown_key, with_alternates};
        use larp_formats::gfx::Movie;
        use std::sync::atomic::Ordering;

        let own = super::playstation::tests::title_like();
        let keys = Style::KeyCaps.redraw(&own, &square).unwrap();
        let looks: [(Option<Style>, &[u8]); 2] = [(None, &own), (Some(Style::KeyCaps), &keys)];
        let every = every_key(&own, &square);
        let plain = with_alternates(&keys, &looks, None, &Vec::new()).unwrap().0;
        let (combined, _) = with_alternates(&keys, &looks, None, &every).unwrap();
        let (plain, movie) = (Movie::parse(&plain).unwrap(), Movie::parse(&combined).unwrap());
        let (before, classes) = (plain.classes().unwrap(), movie.classes().unwrap());
        let labelled: Vec<u8> = (1..=u8::MAX).filter(|&key| cap_label(key).is_some()).collect();
        assert_eq!(classes.len(), before.len() + labelled.len(), "one cap a key, beside what was there");
        let sprites = movie.sprites().unwrap();
        let look = |key: u8| {
            let class = key_class(u16::from(key));
            let &(id, _) = classes.iter().find(|(_, name)| *name == class.as_slice()).unwrap_or_else(|| panic!("no cap of {key:#x}"));
            let front = super::still_shapes(sprites.iter().find(|s| s.id == id).unwrap()).unwrap()[1];
            movie.shape_look(front).unwrap()
        };
        for &key in &labelled {
            look(key);
        }
        // (The glyphs are all one square here: a longer label is a wider one.)
        assert!(look(b'G') == look(b'T') && look(b'G') != look(0x20));
        for key in [0x0E, 0x0F, 1, 2, 4, 5, 6, 0xA0, 0x60, 0xBC, 0xBE, b'1'] {
            assert!(labelled.contains(&key), "{key:#x}");
        }
        assert!(cap_label(0x7C).is_none(), "the helper keys above F12 are on no keyboard");

        KEYS_DRAWN[usize::from(b'G' / 64)].fetch_or(1 << (b'G' % 64), Ordering::Relaxed);
        let mut now = [0; 16];
        (now[6], now[13], now[15]) = (b'G', b'G', 0x7C);
        show_keys(Some(now));
        assert_eq!([6, 13, 15, 0].map(shown_key), [Some(71), Some(71), None, None]);
        assert_eq!(KeyCapLayout::default().marker(0), 1);
        show_keys(None);
        assert_eq!(shown_key(6), None);
    }
}
