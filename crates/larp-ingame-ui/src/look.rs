//! The launcher's look for everything drawn over the game: its type sizes and its controls
//! (launcher/apps/larp-launcher/src/gui/kit.rs), without its springs. Plain dark surfaces, one
//! accent; the gradient only on progress. The theme recolours the tokens once a frame is laid out.
use larp_ui::primitives::Rect;
use larp_ui::text::{TextSystem, Weight};
use larp_ui::theme::{Rgba, TypeToken, vd};
use larp_ui::views::Painter;

/// The type scale: Inter, SemiBold for names, buttons and values, Regular for help.
pub mod ty {
    use super::TypeToken;

    const fn token(size: f32, line: f32, semibold: bool) -> TypeToken {
        TypeToken { size, line, semibold }
    }
    /// The page's name.
    pub const TITLE_L: TypeToken = token(24.0, 32.0, true);
    pub const TITLE_M: TypeToken = token(20.0, 26.0, true);
    /// A section's name.
    pub const SECTION: TypeToken = token(17.0, 24.0, true);
    /// A setting's name and notices.
    pub const LABEL: TypeToken = token(15.0, 21.0, true);
    /// Buttons, tabs and values.
    pub const BUTTON: TypeToken = token(14.0, 20.0, true);
    /// Running text.
    pub const CAPTION: TypeToken = token(14.0, 20.0, false);
    /// Small marks and help.
    pub const OVERLINE: TypeToken = token(13.0, 16.0, true);
    pub const HELP: TypeToken = token(13.0, 18.0, false);
}

pub const CARD_RADIUS: f32 = 14.0;
pub const ROW_RADIUS: f32 = 10.0;
/// Shade on raised things. No theme changes it.
pub const SHADE: Rgba = Rgba::hex(0x040006);
/// How far a button's face stands above its base.
const RISE: f32 = 2.0;

/// Draws the letters the overlay uses all the time, so that a new one does not cost a frame its
/// time later. Once for each size of the screen.
pub fn warm(text: &mut TextSystem, scale: f32, on_light: bool) {
    let names = if on_light { Weight::OnLight } else { Weight::Semibold };
    let figures = "0123456789.,-+/%×·: FPSmsGB";
    let all = || (' '..='~').chain("·×—…".chars());
    // (Loading captions have a dark shadow, and are light in every theme.)
    for weight in [names, Weight::Regular, Weight::RegularOnLight] {
        text.warm(weight, 13.0 * scale, all());
    }
    for (weight, size) in [(names, 15.0), (names, 20.0), (Weight::Semibold, 15.0)] {
        text.warm(weight, size * scale, figures.chars());
    }
}

fn fade(c: Rgba, f: f32) -> Rgba {
    c.with_alpha((f32::from(c.a) * f.clamp(0.0, 1.0)).round() as u8)
}

/// How round a control this high is.
pub fn round(h: f32) -> f32 {
    (h * 0.30).min(12.0)
}

/// A plain panel.
pub fn card(p: &mut Painter, r: Rect) {
    p.rect(r, fade(vd::SURFACE_BASE, 0.92), CARD_RADIUS);
    p.border(r, fade(vd::BORDER_HAIRLINE, 0.75), 1.0, CARD_RADIUS, None);
}

/// A hollow in the page, for fields and tracks.
pub fn well(p: &mut Painter, r: Rect, radius: f32) {
    p.rect(r, fade(vd::SURFACE_VOID, 0.8), radius);
    p.border(r, fade(vd::BORDER_HAIRLINE, 0.9), 1.0, radius, None);
}

/// Keyboard and controller focus: a bright double ring.
pub fn ring(p: &mut Painter, r: Rect, radius: f32) {
    let c = vd::ACCENT_MAGENTA;
    p.border(r.inset(-3.0, -3.0), c, 2.0, radius + 3.0, Some((fade(c, 0.25), 8.0)));
    p.border(r.inset(-1.0, -1.0), vd::TEXT_PRIMARY, 1.5, radius + 1.0, None);
}

/// A raised face standing on a thin base. Returns the face, whose middle is the label's.
pub fn raised(p: &mut Painter, r: Rect) -> Rect {
    let radius = round(r.h);
    let base = Rect::new(r.x, r.y + RISE, r.w, r.h - RISE);
    let face = Rect::new(r.x, r.y, r.w, r.h - RISE);
    p.rect(base, vd::SURFACE_RAISED, radius);
    p.rect(base, fade(SHADE, 0.40), radius);
    p.rect(face, vd::SURFACE_RAISED, radius);
    p.border(face, vd::BORDER_HAIRLINE, 1.0, radius, None);
    face
}

pub fn button(p: &mut Painter, r: Rect, label: &str, focused: bool) {
    let face = raised(p, r);
    p.text_mid(label, face.x + face.w * 0.5, face.y + face.h * 0.5, ty::BUTTON, vd::TEXT_PRIMARY);
    if focused {
        ring(p, r, round(r.h));
    }
}

/// A button in the accent, for the one thing to do next.
pub fn accent_button(p: &mut Painter, r: Rect, label: &str) {
    let radius = round(r.h);
    let base = Rect::new(r.x, r.y + RISE, r.w, r.h - RISE);
    let face = Rect::new(r.x, r.y, r.w, r.h - RISE);
    p.rect(base, vd::ACCENT_CYAN, radius);
    p.rect(base, fade(SHADE, 0.45), radius);
    p.rect(face, vd::ACCENT_CYAN, radius);
    on_accent(p, |p| p.text_mid(label, face.x + face.w * 0.5, face.y + face.h * 0.5, ty::BUTTON, vd::ON_ACCENT));
}

/// Text on the accent: its ink stands the other way round than the page's.
pub fn on_accent(p: &mut Painter, draw: impl FnOnce(&mut Painter)) {
    let was = std::mem::take(&mut p.on_light);
    draw(p);
    p.on_light = was;
}

/// A small choice; the one that is on is filled.
pub fn chip(p: &mut Painter, r: Rect, label: &str, on: bool) {
    let radius = r.h * 0.5;
    let (cx, cy) = (r.x + r.w * 0.5, r.y + r.h * 0.5);
    if on {
        p.rect(r, vd::ACCENT_CYAN, radius);
        on_accent(p, |p| p.text_mid(label, cx, cy, ty::OVERLINE, vd::ON_ACCENT));
    } else {
        p.rect(r, fade(vd::SURFACE_RAISED, 0.6), radius);
        p.border(r, vd::BORDER_HAIRLINE, 1.0, radius, None);
        p.text_mid(label, cx, cy, ty::OVERLINE, vd::TEXT_PRIMARY);
    }
}

/// A thin arrow head centred on `(cx, cy)`, pointing right or left. `half` is half its height.
pub fn chevron(p: &mut Painter, cx: f32, cy: f32, half: f32, right: bool, w: f32, c: Rgba) {
    let d = if right { half * 0.5 } else { -half * 0.5 };
    p.segment([cx - d, cy - half], [cx + d, cy], w, c);
    p.segment([cx + d, cy], [cx - d, cy + half], w, c);
}

/// An on/off switch, 46 x 24, ending at `right`.
pub fn switch(p: &mut Painter, right: f32, cy: f32, on: bool) -> Rect {
    let r = Rect::new(right - 46.0, cy - 12.0, 46.0, 24.0);
    if on {
        p.rect(r, vd::ACCENT_CYAN, 12.0);
    } else {
        well(p, r, 12.0);
    }
    let knob = Rect::new(r.x + if on { 25.0 } else { 3.0 }, cy - 9.0, 18.0, 18.0);
    p.rect(knob, if on { vd::ON_ACCENT } else { vd::TEXT_SECONDARY }, 9.0);
    r
}

/// `‹ value ›`, with a dash for each choice under the value. Returns the two arrows' places.
pub fn stepper(p: &mut Painter, r: Rect, value: &str, at: u16, last: u16, color: Rgba) -> (Rect, Rect) {
    let radius = round(r.h).min(10.0);
    let cy = r.y + r.h * 0.5;
    well(p, r, radius);
    chevron(p, r.x + 16.0, cy, 4.0, false, 1.6, vd::TEXT_SECONDARY);
    chevron(p, r.right() - 16.0, cy, 4.0, true, 1.6, vd::TEXT_SECONDARY);
    // With the dashes under it the value moves up, so both together stand in the middle.
    let dashes = (1..12).contains(&last);
    p.push_clip(Rect::new(r.x + 26.0, r.y, (r.w - 52.0).max(0.0), r.h));
    p.text_mid(value, r.x + r.w * 0.5, if dashes { cy - 4.0 } else { cy }, ty::BUTTON, color);
    if dashes {
        let (w, gap) = (7.0, 3.0);
        let n = f32::from(last) + 1.0;
        let x0 = r.x + (r.w - n * w - (n - 1.0) * gap) * 0.5;
        for i in 0..=last {
            let c = if i == at { vd::ACCENT_CYAN } else { fade(vd::TEXT_SECONDARY, 0.45) };
            p.rect(Rect::new(x0 + f32::from(i) * (w + gap), cy + 8.0, w, 2.0), c, 1.0);
        }
    }
    p.pop_clip();
    (Rect::new(r.x + 6.0, r.y, 20.0, r.h), Rect::new(r.right() - 26.0, r.y, 20.0, r.h))
}

/// A slider's track with its knob; `f` and the default `d` in 0..1. Returns the knob's middle.
pub fn slider(p: &mut Painter, track: Rect, f: f32, d: f32) -> f32 {
    let cy = track.y + track.h * 0.5;
    let line = Rect::new(track.x, cy - 3.5, track.w, 7.0);
    well(p, line, 3.5);
    p.rect(Rect::new(track.x + track.w * d - 1.0, cy - 8.0, 2.0, 16.0), fade(vd::TEXT_SECONDARY, 0.6), 1.0);
    if f > 0.005 {
        p.rect(Rect::new(line.x, line.y, (line.w * f).max(7.0), line.h), vd::ACCENT_CYAN, 3.5);
    }
    let kx = track.x + track.w * f;
    p.rect_free(Rect::new(kx - 8.0, cy - 8.0, 16.0, 16.0), vd::TEXT_PRIMARY, 8.0);
    kx
}

/// Joined choices, the chosen one raised; `pos` may stand between two while it slides.
pub fn segmented(p: &mut Painter, r: Rect, items: &[&str], pos: f32) {
    let w = r.w / items.len().max(1) as f32;
    let radius = round(r.h);
    well(p, r, radius);
    let cell = Rect::new(r.x + pos * w + 3.0, r.y + 3.0, w - 6.0, r.h - 6.0);
    p.rect(cell, vd::SURFACE_RAISED, radius - 2.0);
    p.border(cell, fade(vd::ACCENT_CYAN, 0.8), 1.0, radius - 2.0, None);
    for (i, s) in items.iter().enumerate() {
        let on = (pos - i as f32).abs() < 0.5;
        let c = if on { vd::TEXT_PRIMARY } else { vd::TEXT_SECONDARY };
        p.text_mid(s, r.x + w * (i as f32 + 0.5), r.y + r.h * 0.5, ty::BUTTON, c);
    }
}

/// A thin progress bar in the launcher's colours, `f` in 0..1.
pub fn progress(p: &mut Painter, r: Rect, f: f32) {
    let radius = r.h * 0.5;
    well(p, r, radius);
    if f > 0.001 {
        p.gradient(Rect::new(r.x, r.y, (r.w * f.min(1.0)).max(r.h), r.h), vd::SUNSET_STOPS, 90.0, radius);
    }
}
