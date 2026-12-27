//! UI themes: the after-layout recolouring, and the theme grid on SETTINGS › UI (a card with a
//! mini preview per theme, plus Customize, Import theme file and Open themes folder).
use super::kit::*;
use super::paint::*;
use super::*;
use larp_settings::theme::{self as themes, Palette, palette};

/// User themes are `*.theme.ini` files here (the `.ini` lets the file picker show them).
pub(crate) const THEME_EXT: &str = themes::FILE_EXT;
const COLS: usize = 4;
const CARD_H: f32 = 156.;
const GAP: f32 = 12.;
pub(crate) const HEAD: f32 = 64.;
pub(crate) const FOOT: f32 = 64.;

// Translate the launcher's original paint tokens after layout, preserving opacity.
fn tint(color: Rgba, theme: &Palette) -> Rgba {
    let rgb = match color.with_alpha(255) {
        WHITE => theme.text,
        SUB => theme.muted,
        CYAN => theme.accent,
        PINK => theme.secondary,
        DARK => theme.on_accent,
        PANEL => theme.surface,
        LINE => theme.border,
        BASE => theme.bg,
        ALERT => {
            return Rgba::hex(theme.surface)
                .mix_srgb(BAD, 0.16)
                .with_alpha(color.a);
        }
        c if GRAD.contains(&c) => {
            let [a, b] = [theme.accent, theme.secondary].map(Rgba::hex);
            return (if c == GRAD[0] {
                a
            } else if c == GRAD[1] {
                a.mix_srgb(b, 0.5)
            } else {
                b
            })
            .with_alpha(color.a);
        }
        c if [
            0x36314c, 0x14353e, 0x193846, 0x173040, 0x2a2542, 0x232c4a, 0x15303c,
        ]
        .map(Rgba::hex)
        .contains(&c) =>
        {
            theme.raised
        }
        c if c == OK && theme.id == "light" => 0x13794d,
        c if c == WARN && theme.id == "light" => 0x8a5200,
        c if c == BAD && theme.id == "light" => 0xb8143c,
        _ => return color,
    };
    Rgba::hex(rgb).with_alpha(color.a)
}

pub(super) fn apply(packet: &mut FramePacket, id: &str) {
    let theme = palette(id);
    packet.map_colors(|c| tint(c, theme));
}

/// The grid's height for the current theme count, header and buttons included.
pub(crate) fn grid_height() -> f32 {
    let n = themes::all().len();
    let rows = n.div_ceil(COLS) as f32;
    HEAD + rows * (CARD_H + GAP) + FOOT
}

/// Colours inside a preview must not be recoloured by the active theme, so nudge any that
/// happen to equal a paint token by one step.
fn raw(c: u32) -> Rgba {
    let tokens = [WHITE, SUB, CYAN, PINK, DARK, PANEL, LINE, BASE, ALERT];
    let mut v = Rgba::hex(c);
    if tokens.contains(&v) || GRAD.contains(&v) || v == SURFACE_HI || v == OK {
        v.b = v.b.wrapping_add(1);
    }
    v
}

impl AppState {
    pub(crate) fn themes_dir(&self) -> PathBuf {
        self.root.join("themes")
    }
    /// Read `themes\*.theme.ini` and register them.
    pub(crate) fn load_user_themes(&mut self) {
        themes::clear_user();
        for error in themes::load_dir(&self.themes_dir()) {
            self.log(&error);
        }
    }
    pub(crate) fn import_theme(&mut self, src: &Path) -> Result<()> {
        let text = fs::read_to_string(src).context("Cannot read the theme file")?;
        let p = themes::parse_theme_file(&text, &themes::THEMES[0]).map_err(|e| anyhow::anyhow!(e))?;
        let dir = self.themes_dir();
        fs::create_dir_all(&dir)?;
        fs::write(dir.join(format!("{}{THEME_EXT}", p.id)), themes::to_theme_file(&p))?;
        self.load_user_themes();
        let id = p.id.to_string();
        self.save_now(&format!("Theme “{}” imported", p.name), |c| {
            c.ui.ui_theme = id;
            Ok(())
        })
    }
    pub(crate) fn pick_theme(&mut self, i: usize) -> Result<()> {
        ensure!(self.writable(), "Read only");
        let Some(t) = themes::all().get(i).copied() else {
            return Ok(());
        };
        if t.id == palette(&self.cfg.ui.ui_theme).id {
            return Ok(());
        }
        let id = t.id.to_string();
        self.save_now(&format!("{} theme", t.name), |c| {
            c.ui.ui_theme = id;
            Ok(())
        })
    }
    pub(crate) fn theme_action(&mut self, id: u32) -> Result<Action> {
        let dir = self.themes_dir();
        match id {
            THEME_CUSTOM => {
                // Copy the current theme into an editable file and open it.
                fs::create_dir_all(&dir)?;
                let mut p = *palette(&self.cfg.ui.ui_theme);
                let base = p.id.trim_end_matches("-custom").to_string();
                let new_id = format!("{base}-custom");
                let path = dir.join(format!("{new_id}{THEME_EXT}"));
                if !path.exists() {
                    let name = format!("{} (custom)", p.name.trim_end_matches(" (custom)"));
                    p.id = Box::leak(new_id.clone().into_boxed_str());
                    p.name = Box::leak(name.into_boxed_str());
                    p.blurb = "Your own colours — edit this file";
                    fs::write(&path, themes::to_theme_file(&p))?;
                }
                self.load_user_themes();
                self.save_now("Custom theme made · edit the file, then reopen the launcher", |c| {
                    c.ui.ui_theme = new_id;
                    Ok(())
                })?;
                Ok(Action::Open(path))
            }
            THEME_IMPORT => Ok(Action::ImportTheme),
            _ => {
                fs::create_dir_all(&dir)?;
                Ok(Action::Open(dir))
            }
        }
    }

    /// The theme grid, `top` is where its header starts.
    pub(crate) fn theme_grid(&mut self, p: &mut Painter, x: f32, top: f32, w: f32) {
        p.text_left_mid("Theme", x, top + 20., bold(17.), TEXT, false);
        p.text_left_mid(
            "Colours of the launcher, the counter and the menu in the game. Themes are small files you can share.",
            x,
            top + 43.,
            tok(Size::Small),
            TEXT_MUTE,
            false,
        );
        let all = themes::all();
        let active = palette(&self.cfg.ui.ui_theme).id;
        let cw = (w - GAP * (COLS as f32 - 1.)) / COLS as f32;
        for (i, t) in all.iter().enumerate() {
            let (c, r) = (i % COLS, i / COLS);
            let card = Rect::new(x + c as f32 * (cw + GAP), top + HEAD + r as f32 * (CARD_H + GAP), cw, CARD_H);
            self.theme_card(p, THEME_CARD + i as u32, card, t, t.id == active);
        }
        let rows = all.len().div_ceil(COLS) as f32;
        let by = top + HEAD + rows * (CARD_H + GAP) + 8.;
        let name = palette(&self.cfg.ui.ui_theme).name;
        let custom = format!("Customize “{name}”");
        let cw1 = (p.measure(&custom, bold(14.), false) + 56.).min(330.);
        self.btn(p, THEME_CUSTOM, Rect::new(x, by, cw1, 40.), &custom, Tone::Main);
        self.btn(p, THEME_IMPORT, Rect::new(x + cw1 + 12., by, 200., 40.), "Import theme file…", Tone::Secondary);
        self.btn(p, THEME_FOLDER, Rect::new(x + cw1 + 224., by, 200., 40.), "Open themes folder", Tone::Ghost);
    }

    fn theme_card(&mut self, p: &mut Painter, id: u32, r: Rect, t: &Palette, on: bool) {
        let hit = r;
        let r = self.live_card(p, id, r, on);
        // The mini preview: a sidebar with three bars, two message bubbles and a colour strip.
        let pv = Rect::new(r.x + 10., r.y + 10., r.w - 20., 88.);
        p.rect(pv, raw(t.bg), 6.);
        let side = Rect::new(pv.x, pv.y, pv.w * 0.26, pv.h);
        p.rect_corners(side, raw(t.surface), [6., 0., 0., 6.]);
        for (j, wf) in [0.7, 0.55, 0.62].iter().enumerate() {
            let c = if j == 0 { raw(t.accent) } else { raw(t.muted) };
            p.rect(Rect::new(side.x + 8., side.y + 12. + j as f32 * 11., (side.w - 16.) * wf, 4.), c, 2.);
        }
        let bx = side.right() + 10.;
        let bw = pv.right() - bx - 10.;
        let b1 = Rect::new(bx, pv.y + 10., bw * 0.62, 18.);
        p.rect(b1, raw(t.raised), 5.);
        p.rect(Rect::new(b1.x + 7., b1.y + 6., 6., 6.), raw(t.secondary), 3.);
        p.text_left_mid("Aa", b1.x + 18., b1.y + b1.h / 2., bold(13.), raw(t.text), false);
        let b2 = Rect::new(pv.right() - 10. - bw * 0.5, pv.y + 33., bw * 0.5, 18.);
        p.rect(b2, raw(t.accent), 5.);
        let heavy = p.heavy;
        p.heavy = true;
        p.text_mid("Hi", b2.x + b2.w / 2., b2.y + b2.h / 2., bold(13.), raw(t.on_accent));
        p.heavy = heavy;
        let b3 = Rect::new(bx, pv.y + 56., bw * 0.5, 16.);
        p.rect(b3, raw(t.surface), 5.);
        p.rect(Rect::new(b3.x + 7., b3.y + 5., 6., 6.), Rgba::hex(0x3ddc96), 3.);
        p.text_left_mid("ok", b3.x + 18., b3.y + b3.h / 2., bold(13.), raw(t.text), false);
        let sy = pv.bottom() - 7.;
        p.rect(Rect::new(bx, sy, bw * 0.45, 3.), raw(t.accent), 1.5);
        p.rect(Rect::new(bx + bw * 0.48, sy, bw * 0.28, 3.), raw(t.secondary), 1.5);
        p.rect(Rect::new(bx + bw * 0.79, sy, bw * 0.21, 3.), raw(0xff5d6c), 1.5);
        // Name and blurb.
        let name = clip_text(p, t.name, r.w - 24., bold(15.));
        p.text_left_mid(&name, r.x + 12., r.y + 114., bold(15.), TEXT, false);
        let blurb = clip_text(p, t.blurb, r.w - 24., tok(Size::Small));
        p.text_left_mid(&blurb, r.x + 12., r.y + 135., tok(Size::Small), TEXT_MUTE, false);
        if on {
            let d = Rect::new(r.right() - 34., r.y + 16., 18., 18.);
            p.rect(d, ACCENT, 9.);
            p.check(d.x + 4., d.y + 4., 10., ON_ACCENT);
        }
        // Over the preview's own shapes, so that the whole card stays one button.
        self.ring(p, id, hit);
    }
}

#[test]
fn palette_preserves_alpha_and_picker_values() {
    for &(id, _) in larp_settings::theme::CHOICES {
        let t = palette(id);
        assert_eq!(t.id, id);
        assert_eq!(
            tint(CYAN.with_alpha(73), t),
            Rgba::hex(t.accent).with_alpha(73)
        );
        assert_eq!(tint(WHITE, t), Rgba::hex(t.text));
    }
}
