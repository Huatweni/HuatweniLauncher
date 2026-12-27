//! The 3.0 widget kit: raised, softly lit buttons, switches, steppers, sliders, segmented
//! choices, cards, menus and status marks. Every widget registers its own hit and focus ring.
//!
//! Quiet on purpose: plain dark surfaces, one accent, and the logo's two colours only on START,
//! PLAY and progress. The depth is small: a face standing on a thin base. Under the pointer a
//! control rises by a pixel and glows softly, pressed it goes down and dark, and keyboard or
//! controller focus is a bright double ring. All of it is drawn from springs that settle, so a
//! window nobody touches draws nothing.
//!
//! Colours: use only the tokens below. The active theme recolours them after layout
//! (`theme_picker::apply`), so a page painted with them follows every theme.
use super::paint::*;
use super::*;

pub(crate) use super::paint::LINE;
pub(crate) const BG: Rgba = BASE;
pub(crate) const SURFACE: Rgba = PANEL;
/// Maps to the theme's "raised" colour.
pub(crate) const SURFACE_HI: Rgba = Rgba::hex(0x232c4a);
pub(crate) const TEXT: Rgba = WHITE;
pub(crate) const TEXT_DIM: Rgba = SUB;
pub(crate) const TEXT_MUTE: Rgba = SUB.with_alpha(150);
pub(crate) const ACCENT: Rgba = CYAN;
pub(crate) const ON_ACCENT: Rgba = DARK;
pub(crate) const OK: Rgba = Rgba::hex(0x5be49b);
pub(crate) const WARN: Rgba = AMBER;
/// Errors and removing things. Fixed, so no theme can make an error look friendly.
pub(crate) const BAD: Rgba = Rgba::hex(0xff5c7c);
/// Light and shade on raised things. No theme changes them.
pub(crate) const LIGHT: Rgba = Rgba::hex(0xffffff);
pub(crate) const SHADE: Rgba = Rgba::hex(0x040006);
/// How far a button's face stands above its base.
const RISE: f32 = 2.;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Tone {
    /// Solid bright fill, dark label: START, PLAY, the next step of the setup and an update.
    Primary,
    /// The main action of a page: raised like the others, with a line in the accent.
    Main,
    /// Raised fill.
    Secondary,
    /// Outline only.
    Ghost,
    /// Red-tinted, for removing or resetting things.
    Danger,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Size {
    Title,
    H,
    Body,
    Small,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Ink {
    Main,
    Dim,
    Mute,
    Accent,
    Ok,
    Warn,
    Bad,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Dir {
    Left,
    Right,
    Up,
    Down,
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Check {
    Ok,
    Warn,
    Bad,
}

/// The type scale: Inter, SemiBold for names, buttons and what is chosen, Regular for help.
/// Sizes in use: 24, 20, 17, 15, 14 and 13. Labels are centred with `Painter::text_mid` and its
/// two sisters, never with a baseline typed by hand.
pub(crate) fn tok(size: Size) -> TypeToken {
    let (size, semibold) = match size {
        Size::Title => (24., true),
        Size::H => (17., true),
        Size::Body => (14.5, false),
        Size::Small => (13., false),
    };
    TypeToken {
        size,
        line: size * 1.4,
        semibold,
    }
}
pub(crate) fn bold(size: f32) -> TypeToken {
    TypeToken {
        size,
        line: size * 1.4,
        semibold: true,
    }
}
pub(crate) fn ink(i: Ink) -> Rgba {
    match i {
        Ink::Main => TEXT,
        Ink::Dim => TEXT_DIM,
        Ink::Mute => TEXT_MUTE,
        Ink::Accent => ACCENT,
        Ink::Ok => OK,
        Ink::Warn => WARN,
        Ink::Bad => BAD,
    }
}
/// A thin arrow head centred on `(cx, cy)`, pointing along `dir`. `half` is half its long side.
pub(crate) fn chevron(p: &mut Painter, cx: f32, cy: f32, half: f32, dir: Dir, w: f32, c: Rgba) {
    let d = half * 0.5;
    let at = |along: f32, across: f32| match dir {
        Dir::Left => [cx - along, cy + across],
        Dir::Right => [cx + along, cy + across],
        Dir::Up => [cx + across, cy - along],
        Dir::Down => [cx + across, cy + along],
    };
    lines(p, &[at(-d, -half), at(d, 0.), at(-d, half)], w, c);
}
/// A line through `points`, its joints round.
pub(crate) fn lines(p: &mut Painter, points: &[[f32; 2]], w: f32, c: Rgba) {
    for ab in points.windows(2) {
        p.segment(ab[0], ab[1], w, c);
    }
}
/// Cut `s` with an ellipsis so it fits `w`.
pub(crate) fn clip_text(p: &mut Painter, s: &str, w: f32, token: TypeToken) -> String {
    if p.measure(s, token, false) <= w {
        return s.to_string();
    }
    let room = w - p.measure("…", token, false);
    let mut t: String = s.chars().take(200).collect();
    while !t.is_empty() && p.measure(&t, token, false) > room {
        t.pop();
    }
    t.push('…');
    t
}

/// A soft halo of `px` around `r`, nothing inside it.
pub(crate) fn halo(p: &mut Painter, r: Rect, radius: f32, c: Rgba, px: f32) {
    if c.a > 0 {
        p.border(r, c.with_alpha(0), 1., radius, Some((c, px)));
    }
}
/// The shadow of something standing `height` above the page.
pub(crate) fn shadow(p: &mut Painter, r: Rect, radius: f32, height: f32) {
    let r = Rect::new(r.x + 2., r.y + height * 0.55, (r.w - 4.).max(1.), r.h);
    halo(p, r, radius, SHADE.alpha(0.40), height * 1.5);
}
/// A plain panel standing a little above the page.
pub(crate) fn plate(p: &mut Painter, r: Rect, radius: f32, height: f32) {
    if height > 0. {
        shadow(p, r, radius, height);
    }
    p.rect(r, SURFACE, radius);
    p.border(r, LINE.alpha(0.55), 1., radius, None);
}
/// The thin line of light on an upper edge.
pub(crate) fn edge(p: &mut Painter, r: Rect, radius: f32, a: f32) {
    let w = r.w - radius * 2.;
    if w > 4. {
        let l = LIGHT.alpha(0.);
        p.gradient(Rect::new(r.x + radius, r.y + 0.5, w, 1.), [l, LIGHT.alpha(a), l], 90., 0.);
    }
}
/// A hollow in the page, for fields and tracks.
pub(crate) fn well(p: &mut Painter, r: Rect, radius: f32) {
    p.rect(r, BG.alpha(0.8), radius);
    p.border(r, LINE.alpha(0.7), 1., radius, None);
}
/// The one bright face on a page: START and PLAY, in the logo's colours. `glow` 0..1.
pub(crate) fn primary_fill(p: &mut Painter, r: Rect, glow: f32) {
    let radius = (r.h * 0.26).min(12.);
    halo(p, r, radius, ACCENT.alpha(0.12 + 0.24 * glow), 8. + 8. * glow);
    face(p, r, radius, 1., true);
}
/// An accent face over its darker base, `up` 0..1 standing.
fn face(p: &mut Painter, r: Rect, radius: f32, up: f32, bright: bool) {
    // Only the foot of the base shows, so the upper corners stay clean.
    let base = Rect::new(r.x, r.y + RISE, r.w, r.h - RISE);
    p.rect(base, ACCENT, radius);
    p.rect(base, SHADE.alpha(0.45), radius);
    let top = Rect::new(r.x, r.y + RISE * (1. - up), r.w, r.h - RISE);
    if bright {
        p.gradient(top, GRAD, 90., radius);
    } else {
        p.rect(top, ACCENT, radius);
    }
    edge(p, top, radius, 0.30);
}
/// 0..1 with a soft start and end.
pub(crate) fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    t * t * (3. - 2. * t)
}

impl AppState {
    fn kspring(&mut self, id: u32, ch: u32, target: f32, token: SpringToken) -> f32 {
        let key = 0x4000_0000 + (ch << 24) + (id & 0x00ff_ffff);
        self.spring(key, target, target, token)
    }
    fn pressed(&self, id: u32) -> bool {
        self.down.is_some_and(|(d, _)| d == id)
    }
    /// A 0..1 amount that fades. The springs stop within half a unit, so they run to 100.
    pub(crate) fn fade(&mut self, id: u32, ch: u32, on: bool, token: SpringToken) -> f32 {
        (self.kspring(id, ch, if on { 100. } else { 0. }, token) / 100.).clamp(0., 1.)
    }
    /// 0..1 hover amount, eased.
    pub(crate) fn hover_t(&mut self, id: u32) -> f32 {
        let on = self.highlighted(id);
        self.fade(id, 1, on, SPRING_SHEET)
    }
    /// 0..1 how far a control is pushed in.
    pub(crate) fn press_t(&mut self, id: u32) -> f32 {
        let on = id != 0 && self.pressed(id);
        // (Channels 6 and 7 are the menus' and the tabs' own springs.)
        self.fade(id, 9, on, SPRING_FOCUS)
    }
    pub(crate) fn text(&mut self, p: &mut Painter, s: &str, x: f32, y: f32, size: Size, i: Ink) {
        p.text(s, x, y, tok(size), ink(i), false);
    }
    pub(crate) fn heading(&mut self, p: &mut Painter, x: f32, y: f32, s: &str) {
        p.text(s, x, y, tok(Size::Title), TEXT, false);
    }
    /// A raised button.
    pub(crate) fn btn(&mut self, p: &mut Painter, id: u32, r: Rect, label: &str, tone: Tone) {
        self.btn_on(p, id, r, label, tone, BG)
    }
    pub(crate) fn btn_on(&mut self, p: &mut Painter, id: u32, r: Rect, label: &str, tone: Tone, _under: Rgba) {
        let top = self.btn_body(p, id, r, tone);
        let token = bold(match r.h {
            h if h >= 52. => 17.,
            h if h >= 44. => 15.,
            _ => 14.,
        });
        let ink = match tone {
            Tone::Primary => ON_ACCENT,
            Tone::Danger => BAD,
            _ => TEXT,
        };
        let (cx, cy) = (top.x + top.w * 0.5, top.y + top.h * 0.5);
        // Signs are drawn, so they sit in the very middle.
        match label {
            "+" | "−" | "-" => {
                p.segment([cx - 5., cy], [cx + 5., cy], 1.8, ink);
                if label == "+" {
                    p.segment([cx, cy - 5.], [cx, cy + 5.], 1.8, ink);
                }
            }
            "‹" => chevron(p, cx, cy, 5., Dir::Left, 1.8, ink),
            "›" => chevron(p, cx, cy, 5., Dir::Right, 1.8, ink),
            _ => {
                p.heavy = tone == Tone::Primary;
                let t = clip_text(p, label, r.w - (r.h * 0.7).min(r.w * 0.4), token);
                p.text_mid(&t, cx, cy, token, ink);
                p.heavy = false;
            }
        }
    }
    /// A button without its label: returns the face to draw on, which moves when it is pressed.
    pub(crate) fn btn_body(&mut self, p: &mut Painter, id: u32, r: Rect, tone: Tone) -> Rect {
        let h = ease(self.hover_t(id));
        let down = self.press_t(id);
        let up = 1. - down;
        let radius = (r.h * 0.30).min(13.);
        // Under the pointer it rises by a pixel; pressed it stands on its base.
        let r2 = Rect::new(r.x, r.y - h * up, r.w, r.h + h * up);
        let top = Rect::new(r2.x, r2.y + RISE * down, r2.w, r2.h - RISE);
        match tone {
            Tone::Primary => {
                halo(p, r2, radius, ACCENT.alpha((0.10 + 0.24 * h) * up), 8. + 8. * h);
                face(p, r2, radius, up, matches!(id, PLAY | PLAY_CARET));
                if h > 0.01 {
                    p.rect(top, LIGHT.alpha(0.10 * h), radius);
                }
            }
            Tone::Main | Tone::Secondary | Tone::Danger => {
                let c = if tone == Tone::Danger { BAD } else { ACCENT };
                halo(p, r2, radius, c.alpha(0.20 * h * up), 4. + 6. * h);
                let base = Rect::new(r2.x, r2.y + RISE, r2.w, r2.h - RISE);
                p.rect(base, SURFACE_HI, radius);
                p.rect(base, SHADE.alpha(0.40), radius);
                p.rect(top, SURFACE_HI, radius);
                if h > 0.01 {
                    p.rect(top, c.alpha(0.10 * h), radius);
                }
                let line = if tone == Tone::Main { ACCENT.alpha(0.75) } else { LINE };
                p.border(top, line, 1., radius, None);
                if h > 0.01 {
                    p.border(top, c.alpha(0.7 * h), 1., radius, None);
                }
            }
            Tone::Ghost => {
                if h > 0.01 {
                    p.rect(top, SURFACE_HI.alpha(0.8 * h), radius);
                }
                p.border(top, LINE, 1., radius, None);
                if h > 0.01 {
                    p.border(top, ACCENT.alpha(0.6 * h), 1., radius, None);
                }
            }
        }
        if down > 0.01 {
            // Pressed: it goes dark.
            p.rect(top, SHADE.alpha(0.25 * down), radius);
        }
        if id != 0 {
            p.hit(id, Part::Button, r);
            self.ring(p, id, r);
        }
        top
    }
    /// A flat pill for dense rows (tags, small choices).
    pub(crate) fn chip(&mut self, p: &mut Painter, id: u32, r: Rect, label: &str, on: bool) {
        let h = ease(self.hover_t(id));
        let radius = r.h * 0.5;
        if on {
            p.rect(r, ACCENT, radius);
        } else {
            p.rect(r, SURFACE_HI.alpha(0.6 + 0.4 * h), radius);
            p.border(r, LINE, 1., radius, None);
        }
        // Dark letters on the accent look thinner than they are.
        p.heavy = on;
        let token = bold(13.);
        let t = clip_text(p, label, r.w - 16., token);
        p.text_mid(&t, r.x + r.w * 0.5, r.y + r.h * 0.5, token, if on { ON_ACCENT } else { TEXT });
        p.heavy = false;
        if id != 0 {
            p.hit(id, Part::Button, r);
            self.ring(p, id, r);
        }
    }
    /// Keyboard and controller focus: a bright double ring (the pointer has its own effects).
    pub(crate) fn ring(&mut self, p: &mut Painter, id: u32, r: Rect) {
        if self.mode == InputMode::Pointer || !self.highlighted(id) {
            return;
        }
        let radius = (r.h * 0.30).min(13.);
        p.border(r.inset(-3., -3.), GRAD[2], 2., radius + 3., Some((GRAD[2].alpha(0.25), 8.)));
        p.border(r.inset(-1., -1.), TEXT, 1.5, radius + 1., None);
    }
    /// An on/off switch, 46 x 24.
    pub(crate) fn switch(&mut self, p: &mut Painter, id: u32, x: f32, y: f32, on: bool) {
        self.switch_draw(p, id, x, y, on);
        if id != 0 {
            let r = Rect::new(x, y, 46., 24.);
            p.hit(id, Part::Toggle, r.inset(-4., -6.));
            self.ring(p, id, r);
        }
    }
    /// The switch without its hit (for rows that register the whole row).
    pub(crate) fn switch_draw(&mut self, p: &mut Painter, id: u32, x: f32, y: f32, on: bool) {
        let t = self.fade(id, 2, on, SPRING_SHEET);
        let h = ease(self.hover_t(id));
        let r = Rect::new(x, y, 46., 24.);
        well(p, r, 12.);
        if t > 0.01 {
            p.rect(r, ACCENT.alpha(t), 12.);
        }
        if h > 0.01 {
            p.border(r, ACCENT.alpha(0.8 * h), 1., 12., None);
        }
        let knob = Rect::new(x + 3. + t * 22., y + 3., 18., 18.);
        halo(p, Rect::new(knob.x, knob.y + 1.5, 18., 18.), 9., SHADE.alpha(0.6), 4.);
        p.rect_free(knob, TEXT_DIM.alpha(1. - t), 9.);
        p.rect_free(knob, ON_ACCENT.alpha(t), 9.);
    }
    /// `‹ value ›` whose click arrives as `id`.
    pub(crate) fn stepper(&mut self, p: &mut Painter, id: u32, r: Rect, value: &str, idx: usize, count: usize) {
        self.stepper_draw(p, id, r, value, idx, count);
        p.hit_stepper(id, r, r.x + r.w * 0.5);
        self.ring(p, id, r);
    }
    /// The same without its hit (a settings row has its own). With one dot per choice under the value; the click's `dir` is -1 or +1.
    pub(crate) fn stepper_draw(
        &mut self,
        p: &mut Painter,
        id: u32,
        r: Rect,
        value: &str,
        idx: usize,
        count: usize,
    ) {
        let h = ease(self.hover_t(id));
        let radius = (r.h * 0.3).min(10.);
        well(p, r, radius);
        if h > 0.01 {
            p.border(r, ACCENT.alpha(0.6 * h), 1., radius, None);
        }
        let cy = r.y + r.h * 0.5;
        let dim = |on: bool| if on { TEXT_DIM } else { TEXT_MUTE.alpha(0.35) };
        chevron(p, r.x + 16., cy, 4., Dir::Left, 1.6, dim(idx > 0 || count > 2));
        chevron(p, r.right() - 16., cy, 4., Dir::Right, 1.6, dim(idx + 1 < count || count > 2));
        let token = bold(14.);
        let t = clip_text(p, value, r.w - 56., token);
        let slide = self.kspring(id, 3, idx as f32, SPRING_SNAP);
        let off = (slide - idx as f32).clamp(-1., 1.) * 10.;
        // With the dots under it the value moves up, so both together stand in the middle.
        let dots = count > 1 && count <= 12;
        p.text_mid(&t, r.x + r.w * 0.5 - off, if dots { cy - 4. } else { cy }, token, TEXT);
        if dots {
            let dw = 7.;
            let gap = 3.;
            let total = count as f32 * dw + (count - 1) as f32 * gap;
            let x0 = r.x + (r.w - total) * 0.5;
            let pos = slide.clamp(0., (count - 1) as f32);
            for i in 0..count {
                p.rect(Rect::new(x0 + i as f32 * (dw + gap), cy + 8., dw, 2.), TEXT_MUTE.alpha(0.45), 1.);
            }
            p.rect(Rect::new(x0 + pos * (dw + gap), cy + 8., dw, 2.), ACCENT, 1.);
        }
    }
    /// A slider: `t` in 0..1, the value right of the track, ending 88 past it.
    pub(crate) fn slider(&mut self, p: &mut Painter, id: u32, track: Rect, t: f32, value: &str) {
        let t = (self.kspring(id, 4, t.clamp(0., 1.) * 100., SPRING_SNAP) / 100.).clamp(0., 1.);
        let h = ease(self.hover_t(id));
        let cy = track.y + track.h * 0.5;
        well(p, Rect::new(track.x, cy - 3.5, track.w, 7.), 3.5);
        let kx = track.x + track.w * t;
        if t > 0.005 {
            let fill = Rect::new(track.x, cy - 3.5, (track.w * t).max(7.), 7.);
            p.rect(fill, ACCENT, 3.5);
        }
        let kr = 8. + 1.5 * h;
        halo(p, Rect::new(kx - kr, cy - kr + 1.5, kr * 2., kr * 2.), kr, SHADE.alpha(0.6), 5.);
        halo(p, Rect::new(kx - kr, cy - kr, kr * 2., kr * 2.), kr, ACCENT.alpha(0.30 * h), 8.);
        let knob = Rect::new(kx - kr, cy - kr, kr * 2., kr * 2.);
        p.rect_free(knob, TEXT, kr);
        p.text_right_mid(value, track.right() + 88., cy, bold(14.), TEXT, true);
    }
    /// Joined choices; the selected one is raised. Clicks arrive as `base_id + i`.
    pub(crate) fn segmented(&mut self, p: &mut Painter, base_id: u32, r: Rect, items: &[&str], sel: usize) {
        if items.is_empty() {
            return;
        }
        let w = r.w / items.len() as f32;
        let pos = self.kspring(base_id, 5, sel as f32 * 100., SPRING_SNAP) / 100.;
        let radius = (r.h * 0.3).min(12.);
        well(p, r, radius);
        let cell = Rect::new(r.x + pos * w + 3., r.y + 3., w - 6., r.h - 6.);
        p.rect(cell, SURFACE_HI, radius - 2.);
        p.border(cell, ACCENT.alpha(0.8), 1., radius - 2., None);
        for (i, s) in items.iter().enumerate() {
            let cell = Rect::new(r.x + i as f32 * w, r.y, w, r.h);
            let id = base_id + i as u32;
            let h = ease(self.hover_t(id));
            let on = (pos - i as f32).abs() < 0.5;
            if !on && h > 0.01 {
                p.rect(cell.inset(3., 3.), SURFACE_HI.alpha(0.8 * h), radius - 2.);
            }
            let token = bold(14.);
            let t = clip_text(p, s, w - 12., token);
            let c = if on || h > 0.5 { TEXT } else { TEXT_DIM };
            p.text_mid(&t, cell.x + w * 0.5, cell.y + cell.h * 0.5, token, c);
            p.hit(id, Part::Button, cell);
            self.ring(p, id, cell);
        }
    }
    /// A panel. `selected` gives it a lit edge and a glow.
    pub(crate) fn card(&mut self, p: &mut Painter, r: Rect, selected: bool) {
        plate(p, r, 14., 0.);
        if selected {
            p.rect(r, ACCENT.alpha(0.03), 14.);
            p.border(r, ACCENT, 1.5, 14., None);
        }
    }
    /// A card that can be clicked: it rises and glows under the pointer and sinks when pressed.
    /// Returns where its content goes.
    pub(crate) fn live_card(&mut self, p: &mut Painter, id: u32, r: Rect, selected: bool) -> Rect {
        let h = ease(self.hover_t(id));
        let down = self.press_t(id);
        let r2 = Rect::new(r.x, r.y - 3. * h * (1. - down) + 1.5 * down, r.w, r.h);
        halo(p, r2, 14., ACCENT.alpha(0.18 * h * (1. - 0.6 * down)), 4. + 8. * h);
        plate(p, r2, 14., 8. * h * (1. - 0.7 * down));
        let tint = if selected { 0.03 } else { 0. } + 0.015 * h;
        if tint > 0.005 {
            p.rect(r2, ACCENT.alpha(tint), 14.);
        }
        if selected {
            p.border(r2, ACCENT, 1.5, 14., None);
        } else if h > 0.01 {
            p.border(r2, ACCENT.alpha(0.7 * h), 1., 14., None);
        }
        if down > 0.01 {
            p.rect(r2, SHADE.alpha(0.18 * down), 14.);
        }
        p.hit(id, Part::Button, r);
        self.ring(p, id, r);
        r2
    }
    /// A round status mark: tick, warning or cross.
    pub(crate) fn status(&mut self, p: &mut Painter, x: f32, y: f32, c: Check) {
        let r = Rect::new(x, y, 20., 20.);
        match c {
            Check::Ok => {
                p.rect(r, OK.alpha(0.18), 10.);
                p.check(x + 4., y + 4., 12., OK);
            }
            Check::Warn => {
                p.rect(r, WARN.alpha(0.18), 10.);
                p.segment([x + 10., y + 5.8], [x + 10., y + 10.8], 2., WARN);
                p.rect_free(Rect::new(x + 8.9, y + 13., 2.2, 2.2), WARN, 1.1);
            }
            Check::Bad => {
                p.rect(r, BAD.alpha(0.18), 10.);
                p.segment([x + 6., y + 6.], [x + 14., y + 14.], 2., BAD);
                p.segment([x + 14., y + 6.], [x + 6., y + 14.], 2., BAD);
            }
        }
    }
    /// A thin progress bar; `t` in 0..1, or negative for an indeterminate sweep.
    pub(crate) fn progress(&mut self, p: &mut Painter, r: Rect, t: f32) {
        let radius = r.h * 0.5;
        well(p, r, radius);
        let fill = if t < 0. {
            self.animate = true;
            let ph = (self.now() * 0.55).fract() as f32;
            let w = r.w * 0.28;
            Rect::new(r.x + (r.w - w) * (0.5 - 0.5 * (ph * std::f32::consts::TAU).cos()), r.y, w, r.h)
        } else {
            Rect::new(r.x, r.y, (r.w * t.clamp(0., 1.)).max(r.h), r.h)
        };
        if t != 0. {
            p.gradient(fill, GRAD, 90., radius);
        }
    }
    /// A pop-up list under (or above, near the bottom) `anchor`. Clicks arrive as `base_id + i`.
    /// Draw it last so it sits on top.
    pub(crate) fn menu(&mut self, p: &mut Painter, base_id: u32, anchor: Rect, items: &[&str]) -> Rect {
        let hints = vec![""; items.len()];
        self.menu_hints(p, base_id, anchor, items, &hints)
    }
    /// The same with a small line of help under each entry that has one.
    pub(crate) fn menu_hints(&mut self, p: &mut Painter, base_id: u32, anchor: Rect, items: &[&str], hints: &[&str]) -> Rect {
        let row = if hints.iter().any(|h| !h.is_empty()) { 52. } else { 36. };
        let w = anchor.w.max(240.);
        let h = items.len() as f32 * row + 12.;
        let key = 0x4600_0000 + (base_id & 0x00ff_ffff);
        let open = ease(self.spring(key, 0., 100., SPRING_FOCUS) / 100.);
        let below = anchor.bottom() + 6. + h < super::paint::CANVAS_H - 10.;
        let y = if below { anchor.bottom() + 8. } else { anchor.y - 8. - h };
        let drift = (1. - open) * if below { -10. } else { 10. };
        let r = Rect::new(anchor.x, y + drift, w, h);
        shadow(p, r, 14., 16. * open);
        p.rect(r, SURFACE_HI, 14.);
        p.border(r, LINE, 1., 14., None);
        for (i, s) in items.iter().enumerate() {
            let id = base_id + i as u32;
            let cell = Rect::new(r.x + 6., r.y + 6. + i as f32 * row, w - 12., row);
            let h = ease(self.hover_t(id));
            if h > 0.01 {
                p.rect(cell, ACCENT.alpha(0.16 * h), 9.);
            }
            let hint = hints.get(i).copied().unwrap_or("");
            let cy = cell.y + row * 0.5;
            let name = clip_text(p, s, w - 36., bold(14.));
            let up = if hint.is_empty() { 0. } else { 9.5 };
            p.text_left_mid(&name, cell.x + 12., cy - up, bold(14.), TEXT, false);
            if !hint.is_empty() {
                let hint = clip_text(p, hint, w - 36., tok(Size::Small));
                p.text_left_mid(&hint, cell.x + 12., cy + 9.5, tok(Size::Small), TEXT_DIM, false);
            }
            p.hit(id, Part::Button, cell);
            self.ring(p, id, cell);
        }
        r
    }
}
