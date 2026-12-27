//! The launcher's letters (Inter) and colours for the pictures painted on the processor: the
//! panels of this module and the settings menu of `larp-hle`. The overlay drawn by the card has
//! its own (`larp-ui`).
use std::sync::{LazyLock, Mutex, MutexGuard};

pub use larp_ingame_ui::shell::Colors;
use larp_ui::text::{ATLAS_SIZE, TextSystem, Weight};

static TYPE: LazyLock<Mutex<TextSystem>> = LazyLock::new(|| Mutex::new(TextSystem::new()));

/// The coverage as these pictures want it: they are mixed as the bytes are, not in linear light
/// as `larp-ui` does, which makes light letters on a dark ground thinner.
const BEND: f32 = 0.85;

fn system() -> MutexGuard<'static, TextSystem> {
    TYPE.lock().unwrap_or_else(|e| e.into_inner())
}

fn weight(strong: bool) -> Weight {
    if strong { Weight::Semibold } else { Weight::Regular }
}

/// The colours of the theme chosen in the launcher.
pub fn colors() -> &'static Colors {
    static COLORS: LazyLock<Colors> = LazyLock::new(Colors::chosen);
    &COLORS
}

/// Whether Inter (or its spare) can write all of `text`. The rest goes to Windows' own fonts.
pub fn can(text: &str) -> bool {
    let t = system();
    text.chars().all(|c| t.has_glyph(Weight::Regular, c))
}

/// `text` in runs: those Inter can write (true) and those it cannot.
pub fn runs(text: &str) -> Vec<(bool, &str)> {
    let t = system();
    let mut out: Vec<(bool, &str)> = Vec::new();
    let mut from = 0;
    let mut of = None;
    for (at, c) in text.char_indices() {
        let own = t.has_glyph(Weight::Regular, c);
        if of.is_some_and(|o| o != own) {
            out.push((!own, &text[from..at]));
            from = at;
        }
        of = Some(own);
    }
    if let Some(own) = of {
        out.push((own, &text[from..]));
    }
    out
}

pub fn width(text: &str, px: f32, strong: bool, tabular: bool) -> f32 {
    system().measure(text, weight(strong), px, tabular)
}

/// How far under a line's middle the letters stand, so that the capitals are centred on it.
pub fn drop(px: f32, strong: bool) -> f32 {
    system().cap_height(weight(strong), px) * 0.5
}

/// Draws `text` from `x` on, standing on `baseline`: `put` gets each pixel it touches and how
/// much of it is covered. Returns the text's width.
pub fn draw(
    text: &str,
    px: f32,
    strong: bool,
    tabular: bool,
    x: f32,
    baseline: f32,
    mut put: impl FnMut(i32, i32, f32),
) -> f32 {
    let mut t = system();
    if t.overflowed() {
        t.start_generation();
    }
    let mut placed = Vec::with_capacity(text.len());
    let width = t.layout(text, weight(strong), px, tabular, x, baseline, |g| placed.push(g));
    let pixels = t.atlas().pixels();
    for g in placed {
        let [u0, v0, u1, v1] = g.uv.map(i32::from);
        for v in v0..v1 {
            for u in u0..u1 {
                let cover = pixels[(v * ATLAS_SIZE as i32 + u) as usize];
                if cover > 0 {
                    put(g.x + u - u0, g.y + v - v0, (f32::from(cover) / 255.0).powf(BEND));
                }
            }
        }
    }
    width
}
