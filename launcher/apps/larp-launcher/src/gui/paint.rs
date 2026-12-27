use super::kit::{self, ACCENT, BAD, SURFACE_HI, ease, halo, plate, well};
use super::*;

pub(crate) const WHITE: Rgba = Rgba::hex(0xf7f5ff);
pub(crate) const SUB: Rgba = Rgba::hex(0xb3b8d6);
pub(crate) const CYAN: Rgba = Rgba::hex(0x45e0ff);
pub(crate) const PINK: Rgba = Rgba::hex(0xff5c9e);
/// Warnings. One step off GRAD[0], which the theme recolours.
pub(crate) const AMBER: Rgba = Rgba::hex(0xffb455);
pub(super) const BASE: Rgba = Rgba::hex(0x0a0d1a);
pub(crate) const PANEL: Rgba = Rgba::hex(0x141a2e);
pub(crate) const LINE: Rgba = Rgba::hex(0x2b3554);
pub(crate) const DARK: Rgba = Rgba::hex(0x1a0812);
pub(super) const ALERT: Rgba = Rgba::hex(0x4a1730);
/// The light of the main action: the theme's accent, halfway, its second colour.
pub(crate) const GRAD: [Rgba; 3] = [
    Rgba::hex(0xffb454),
    Rgba::hex(0xff6f8e),
    Rgba::hex(0xd65cff),
];
/// The canvas: a 176 wide sidebar, 1184 wide pages with 24 px around them, and under it all the
/// bottom bar.
pub(crate) const CANVAS_W: f32 = 1408.;
pub(crate) const CANVAS_H: f32 = 814.;
pub(crate) const LIST_TOP: f32 = 176.;
/// List-style pages are painted at y = -PAGE_LIFT, so LIST_TOP lands under the sub tabs.
const PAGE_LIFT: f32 = 96.;
/// Pages laid out for the full 800-tall canvas start this far down (their titles go under
/// the sub tabs, which name the page now).
const OLD_TOP: f32 = -34.;
/// The settings lists end 16 px above the bottom bar.
pub(crate) const LIST_BOTTOM: f32 = super::shell::BOTTOM_TOP - 16. + PAGE_LIFT;
const LIST_X: f32 = 48.;
const LIST_W: f32 = 764.;
/// A setting: its name, and under it in one line what it does.
const ROW_H: f32 = 46.;
const ROW_STRIDE: f32 = 47.;
const HEAD_H: f32 = 38.;
/// Room under a group's last row, before the next group.
const GROUP_GAP: f32 = 12.;
const WARP_H: f32 = 112.;
const SIDE_X: f32 = 844.;
const SIDE_W: f32 = 388.;

pub(super) fn ty(size: f32) -> TypeToken {
    let size = match size as u32 {
        0..=13 => 13.,
        14 => 14.,
        15..=16 => 15.,
        17..=19 => 17.,
        20..=23 => 20.,
        _ => 24.,
    };
    super::kit::bold(size)
}
pub(crate) fn fit(p: &mut Painter, s: &str, w: f32, size: f32) -> String {
    super::kit::clip_text(p, s, w, ty(size))
}
pub(super) fn mid(p: &mut Painter, s: &str, x: f32, cy: f32, size: f32, c: Rgba) {
    p.text_left_mid(s, x, cy, ty(size), c, false);
}
pub(crate) fn boxy(p: &mut Painter, r: Rect, c: Rgba) {
    let _ = c;
    plate(p, r, 14., 8.);
}
/// Scale and the pages' origin for a window: `(s, content_x, content_y)` in canvas units.
/// Pages paint at `content_x + 48`, 1184 wide, centred in the room right of the sidebar.
pub(crate) fn canvas(w: u32, h: u32) -> (f32, f32, f32) {
    let s = (w as f32 / CANVAS_W).min(h as f32 / CANVAS_H).max(0.05);
    let spare = ((w as f32 / s - CANVAS_W) / 2.).max(0.);
    (s, super::shell::SIDEBAR_W - 24. + spare, 0.)
}
fn readable_mib(mib: usize) -> String {
    format!("{:.0} GB", mib as f64 / 1024.)
}
/// The page behind everything: the theme's dark ground with one very soft light from the top
/// right. Made of one curve across and one down, so even a 4K window's takes a moment, once.
fn night(w: u32, h: u32, theme: &larp_settings::theme::Palette) -> Image {
    let mut out = Image::new(w, h);
    let rgb = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8].map(f32::from);
    let (ground, light) = (rgb(theme.bg), rgb(theme.accent));
    let bell = |v: f32, mid: f32, wide: f32| (-((v - mid) / wide).powi(2)).exp();
    let across: Vec<f32> = (0..w).map(|x| bell(x as f32 / w as f32, 0.85, 0.45)).collect();
    // A little grain, or the soft light would show in steps.
    let mut noise = 0x2545_f491u32;
    for (y, line) in out.rgba.chunks_exact_mut((w as usize * 4).max(1)).enumerate() {
        let down = 0.07 * bell(y as f32 / h as f32, -0.1, 0.6);
        for (px, x) in line.chunks_exact_mut(4).zip(&across) {
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let grain = (noise >> 24) as f32 / 256.;
            for c in 0..3 {
                px[c] = (ground[c] + (light[c] - ground[c]) * x * down + grain).min(255.) as u8;
            }
            px[3] = 255;
        }
    }
    out
}
/// Save folders and backups listed at most.
const SAVE_ROWS: usize = 4;

impl AppState {
    /// The night behind the pages: made once for a size and theme, not again for every frame.
    fn background(&mut self, w: u32, h: u32) {
        let theme = self.cfg.ui.ui_theme.clone();
        if (self.backdrop.width, self.backdrop.height) == (w, h) && self.backdrop_theme == theme {
            return;
        }
        self.backdrop = night(w, h, larp_settings::theme::palette(&theme));
        self.backdrop_theme = theme;
        self.bg_revision += 1;
    }
    fn reduced(&self) -> bool {
        self.cfg.ui.reduce_motion || self.os_reduce || self.smoke
    }
    pub(crate) fn spring(&mut self, id: u32, start: f32, target: f32, token: SpringToken) -> f32 {
        let now = self.now();
        let reduced = self.reduced();
        let sp = self
            .springs
            .entry(id)
            .or_insert_with(|| Spring::at_rest(start as f64, token, now));
        if reduced {
            *sp = Spring::at_rest(target as f64, token, now)
        }
        if sp.target != target as f64 {
            sp.retarget(target as f64, now)
        }
        self.animate |= !sp.is_settled(now);
        sp.sample(now, None) as f32
    }
    pub(crate) fn mark(&mut self, p: &mut Painter, id: u32, r: Rect) {
        if !self.highlighted(id) {
            return;
        }
        if self.mode == InputMode::Pointer {
            p.border(r, ACCENT.alpha(0.9), 1.5, 10., Some((ACCENT.alpha(0.40), 10.)));
            return;
        }
        self.ring(p, id, r);
    }
    pub(crate) fn button(&mut self, p: &mut Painter, id: u32, r: Rect, s: &str, active: bool) {
        let tone = if id == PLAY || id == NEXT || id == DONE {
            super::kit::Tone::Primary
        } else if active {
            super::kit::Tone::Main
        } else {
            super::kit::Tone::Secondary
        };
        self.btn(p, id, r, s, tone);
    }
    fn toggle(&mut self, p: &mut Painter, id: u32, x: f32, y: f32, on: bool) {
        self.switch_draw(p, id, x + 8., y + 3., on);
    }
    /// A three-stop switch (off, game only, everything): a knob slides between the stops,
    /// and each stop can be clicked.
    fn toggle3(&mut self, p: &mut Painter, x: f32, y: f32, w: f32, stop: usize) {
        let step = w / 3.;
        let t = stop as f32 * step;
        let dx = self.spring(1000 + PRESENCE, t, t, SPRING_TOGGLE);
        well(p, Rect::new(x, y, w, 30.), 11.);
        let knob = Rect::new(x + 3. + dx, y + 3., step - 6., 24.);
        if stop == 0 {
            p.rect(knob, SURFACE_HI, 9.);
        } else {
            p.rect(knob, ACCENT, 9.);
        }
        for (i, name) in ["Off", "Game", "Full"].iter().enumerate() {
            let cx = x + step * (i as f32 + 0.5);
            let c = if i != stop { SUB } else if stop == 0 { WHITE } else { DARK };
            p.text_mid(name, cx, y + 15., ty(13.), c);
            p.hit(PRESENCE_STOP + i as u32, Part::Button, Rect::new(x + step * i as f32, y - 4., step, 38.));
        }
    }
    /// Sub pages name themselves in the sub-tab row now, and their Back button sits there too
    /// (see `shell::top_bar`), so this only keeps the old call sites.
    pub(crate) fn back(&mut self, _p: &mut Painter, _x: f32, _y: f32, _title: &str) {}
    fn cards(&mut self, p: &mut Painter, x: f32, y: f32, enabled: bool) {
        let selected = self.selected();
        let recommended = self.recommended();
        for (i, (_, name, subtitle)) in PRESETS.iter().enumerate() {
            let pitch = 1102. / PRESETS.len() as f32;
            let r = Rect::new(x + i as f32 * pitch, y, pitch - 14., 124.);
            let on = selected == Some(i);
            let rec = recommended == i;
            let r = if enabled { self.live_card(p, PRESET + i as u32, r, on) } else { self.card(p, r, on); r };
            if rec {
                mid(p, "RECOMMENDED", r.x + 17., r.y + 22., 12., AMBER);
            }
            let y = r.y;
            mid(p, name, r.x + 17., y + 52., 20., WHITE);
            p.wrap(subtitle, r.x + 17., y + 84., r.w - 34., TypeToken { size: 13., line: 18., semibold: false }, SUB);
        }
    }
    pub fn paint(&mut self, spec: OutputSpec) -> Result<()> {
        if self.update_panel.is_some() && self.splash.is_none() && self.launch.is_none() {
            return self.paint_update_panel(spec);
        }
        self.paint_page(spec)
    }
    pub(super) fn paint_page(&mut self, spec: OutputSpec) -> Result<()> {
        use super::shell::{BOTTOM_TOP, CONTENT_TOP};
        let (w, h) = (spec.width, spec.height);
        let (s, x, _) = canvas(w, h);
        self.background(w, h);
        self.seq += 1;
        self.animate = false;
        let mut packet = std::mem::take(&mut self.packet);
        let mut text = self.text.take().unwrap();
        if text.overflowed() {
            // The glyph atlas filled up last frame: start a fresh one.
            text.start_generation();
        }
        text.set_scale(s);
        packet.reset(spec, self.seq);
        let mut p = Painter::new(&mut packet, &mut text);
        p.s = s;
        let ground = larp_settings::theme::palette(&self.cfg.ui.ui_theme).bg;
        p.on_light = Rgba::hex(ground).relative_luminance() > 0.4;
        p.begin_slot(SLOT_MIDDLE);
        let (fw, fh) = (w as f32 / s, h as f32 / s);
        if self.splash.is_some() {
            p.rect(Rect::new(0., 0., fw, fh), BASE, 0.);
            self.paint_splash(&mut p, fw, fh);
        }
        // Not `else`: when the splash exit ends during this frame the page is painted at once,
        // so no blank frame is shown and no extra redraw is needed.
        if self.splash.is_none() {
            // Pages come in from below, out of the dark, while the one before is already gone.
            let slide = self.spring(900, 34., 0., SPRING_SHEET);
            if let Page::Setup(n) = self.page {
                let sx = (fw - 1280.) / 2.;
                let sy = (fh - 800.) / 2.;
                self.setup(&mut p, sx, sy + slide, n)
            } else {
                // The dock and the side panel stand over the page, with their shadow on it.
                let area = Rect::new(0., CONTENT_TOP - 4., fw, BOTTOM_TOP - CONTENT_TOP);
                p.push_clip(area);
                let lifted = -PAGE_LIFT + slide;
                let old = OLD_TOP + slide;
                match self.page {
                    Page::Home => self.home_page(&mut p, x, slide),
                    Page::Graphics
                    | Page::Display
                    | Page::Upscaling
                    | Page::Expert
                    | Page::Controls
                    | Page::Audio
                    | Page::Overlay => self.list(&mut p, x, lifted),
                    Page::Tools => self.tools(&mut p, x, lifted),
                    Page::Hotkeys => self.hotkeys(&mut p, x, old),
                    Page::Changelog => self.changelog(&mut p, x, old),
                    Page::Shader => self.shader(&mut p, x, old),
                    Page::Saves => {
                        let a = super::shell::content(x);
                        self.saves(&mut p, Rect::new(a.x, a.y + slide, a.w, a.h))
                    }
                    Page::Snapshots => self.history(&mut p, x, old),
                    Page::Performance => self.performance(&mut p, x, old),
                    Page::Mods => {
                        let sub = self.sub;
                        let a = super::shell::content(x);
                        self.mods_page(&mut p, sub, Rect::new(a.x, a.y + slide, a.w, a.h))
                    }
                    Page::System => {
                        let sub = self.sub;
                        let a = super::shell::content(x);
                        self.system_page(&mut p, sub, Rect::new(a.x, a.y + slide, a.w, a.h))
                    }
                    Page::Launching => self.launching_view(&mut p, x, OLD_TOP),
                    Page::Crash => self.crash_view(&mut p, x, old),
                    Page::Setup(_) => {}
                }
                if slide > 0.5 {
                    p.rect(area, BASE.alpha((slide / 34.).clamp(0., 1.) * 0.9), 0.);
                }
                p.pop_clip();
                self.top_bar(&mut p, x, fw);
                self.sidebar(&mut p, fh);
                self.bottom_bar(&mut p, x, fw, fh);
                if self.page.tab() == Some(1) {
                    self.search_results(&mut p, x, fw);
                }
                if self.external && self.page != Page::Home {
                    self.external_strip(&mut p, x);
                }
            }
            if let Some(error) = self.save_error.clone()
                && !self.external
            {
                let top = if matches!(self.page, Page::Setup(_)) {
                    24.
                } else {
                    CONTENT_TOP + 6.
                };
                let error = fit(&mut p, &error, 1152., 15.);
                let r = Rect::new(x + 48., top, 1184., 32.);
                halo(&mut p, r, 10., BAD.alpha(0.35), 12.);
                p.rect(r, ALERT, 10.);
                p.border(r, BAD.alpha(0.6), 1., 10., None);
                p.text_mid(&error, r.x + r.w * 0.5, r.y + r.h * 0.5, ty(16.), BAD);
            }
            if self.now() >= self.until {
                self.until = 0.;
            }
            if self.until > 0. && self.task.is_none() && self.menu.is_none() {
                let off = self.spring(901, 30., 0., SPRING_TOAST);
                // Setup keeps its buttons at the foot, so the message goes above the steps there.
                let top = if matches!(self.page, Page::Setup(_)) { 28. } else { BOTTOM_TOP - 70. };
                let r = Rect::new(x + 350., top + off, 580., 52.);
                kit::shadow(&mut p, r, 14., 16.);
                p.rect(r, SURFACE_HI, 14.);
                p.border(r, LINE, 1., 14., None);
                p.rect(Rect::new(r.x + 16., r.y + 22., 8., 8.), ACCENT, 4.);
                let undo = self.undo.is_some();
                let t = fit(&mut p, &self.message.clone(), if undo { 420. } else { 530. }, 15.);
                p.text_left_mid(&t, r.x + 36., r.y + r.h * 0.5, super::kit::bold(15.), WHITE, false);
                if undo {
                    self.btn_on(
                        &mut p,
                        UNDO,
                        Rect::new(r.right() - 108., r.y + 8., 98., 36.),
                        "Undo",
                        super::kit::Tone::Main,
                        super::kit::SURFACE_HI,
                    )
                }
            }
        }
        self.frame(&mut p, fw, fh);
        let err = p.error();
        self.animate |= text.overflowed();
        packet.finish();
        theme_picker::apply(&mut packet, &self.cfg.ui.ui_theme);
        packet.require_atlas(text.atlas());
        self.packet = packet;
        self.text = Some(text);
        ensure!(err.is_none(), "Paint failed {err:?}");
        self.packet
            .validate(spec)
            .map_err(|e| anyhow::anyhow!("Packet {e:?}"))?;
        Ok(())
    }
    fn external_strip(&mut self, p: &mut Painter, x: f32) {
        let r = Rect::new(x + 48., super::shell::CONTENT_TOP + 4., 1184., 36.);
        p.rect(r, ALERT, 10.);
        p.border(r, BAD.alpha(0.6), 1., 10., None);
        mid(
            p,
            "lmb.toml changed outside the launcher",
            r.x + 16.,
            r.y + r.h * 0.5,
            16.,
            BAD,
        );
        self.button(
            p,
            EXT_RELOAD,
            Rect::new(r.right() - 262., r.y + 3., 120., 30.),
            "Reload",
            false,
        );
        self.button(
            p,
            EXT_KEEP,
            Rect::new(r.right() - 134., r.y + 3., 130., 30.),
            "Keep mine",
            false,
        );
    }
    fn banner_strip(&mut self, p: &mut Painter, r: Rect, b: &Banner) {
        let c = if b.alert { BAD } else { ACCENT };
        p.rect(r, if b.alert { ALERT } else { SURFACE_HI }, 12.);
        p.border(r, c.alpha(0.6), 1., 12., None);
        p.rect(Rect::new(r.x + 1., r.y + 8., 3., r.h - 16.), c, 1.5);
        let mut right = r.right() - 4.;
        for (id, text) in b.buttons.iter().rev() {
            let bw = (p.measure(text, ty(15.), false) + 28.).min(330.);
            right -= bw;
            self.button(p, *id, Rect::new(right, r.y + (r.h - 30.) * 0.5, bw, 30.), text, false);
            right -= 6.;
        }
        let room = right - r.x - 24.;
        if r.h > 38. {
            let token = ty(14.);
            let height = p.wrapped_height(&b.text, room, token);
            let cy = r.y + (r.h - height + token.line) * 0.5;
            let baseline = p.mid_baseline(token, cy);
            p.wrap(&b.text, r.x + 14., baseline, room, token, WHITE);
            return;
        }
        let t = fit(p, &b.text, room, 15.);
        mid(
            p,
            &t,
            r.x + 14.,
            r.y + r.h * 0.5,
            15.,
            if b.alert { BAD } else { WHITE },
        );
    }
    pub(crate) fn subtitle(&self) -> String {
        let name = match self.selected() {
            Some(i) => PRESETS[i].1.to_string(),
            None => "Custom settings".to_string(),
        };
        let custom = if self.customized() {
            " · custom changes"
        } else {
            ""
        };
        format!("{name}{custom}")
    }
    /// What the current settings do, as short chips under the play button.
    pub(crate) fn spec_chips(&self) -> Vec<String> {
        let g = &self.cfg.graphics;
        let mut out = Vec::new();
        if !g.upscaler.is_empty() && g.upscaler != "off" {
            let mode = if g.upscaler_mode.is_empty() { String::new() } else { format!(" {}", g.upscaler_mode) };
            out.push(format!("{}{mode}", g.upscaler.to_uppercase()));
        }
        match g.frame_generation.as_str() {
            "" | "off" => {}
            fg => out.push(format!("{} frame gen", fg.replace('x', "×"))),
        }
        match self.cfg.overrides.get("LARP_FRAME_CAP").map(String::as_str) {
            Some(cap) if cap != "0" => out.push(format!("{cap} fps lock")),
            _ if self.cfg.display.frame_rate > 0 => out.push(format!("{} fps", self.cfg.display.frame_rate)),
            _ => {}
        }
        out
    }
    /// HOME: notices on top, then the quality presets (gui/presets.rs).
    fn home_page(&mut self, p: &mut Painter, x: f32, slide: f32) {
        let a = super::shell::content(x);
        let mut top = a.y + slide;
        let mut slots = 0.;
        for b in self.banners() {
            let rows = if b.buttons.iter().any(|(id, _)| *id == UPDATE_DISMISS) {
                2.
            } else {
                1.
            };
            if slots + rows > 2. {
                break;
            }
            let h = 38. + (rows - 1.) * 24.;
            self.banner_strip(p, Rect::new(a.x, top, a.w, h), &b);
            top += h + 8.;
            slots += rows;
        }
        let area = Rect::new(a.x, top, a.w, a.bottom() - top);
        self.presets_page(p, 0, area);
    }
    fn consent(&mut self, p: &mut Painter, r: Rect) {
        boxy(p, r, PANEL);
        mid(p, "Close Steam for me", r.x + 16., r.y + r.h * 0.5, 17., WHITE);
        let on = self.close_steam;
        self.toggle(p, CONSENT, r.right() - 72., r.y + 8., on);
        p.hit(CONSENT, Part::Toggle, r);
        self.mark(p, CONSENT, r);
    }
    fn hardware(&self) -> [(&'static str, String); 3] {
        let hw = &self.hw;
        [
            (
                "GRAPHICS",
                hw.gpu.clone().unwrap_or("System adapter".into()),
            ),
            (
                "VIDEO MEMORY",
                hw.dedicated_mib
                    .map(|n| format!("{:.1} GB", n as f64 / 1024.))
                    .unwrap_or("Unknown".into()),
            ),
            (
                "DISPLAY",
                hw.resolution
                    .clone()
                    .zip(hw.refresh)
                    .map(|(r, h)| format!("{r}  ·  {h} Hz"))
                    .unwrap_or("No active display".into()),
            ),
        ]
    }
    fn setup(&mut self, p: &mut Painter, x: f32, y: f32, n: u8) {
        let left = x + 96.;
        plate(p, Rect::new(x + 48., y + 70., 1184., 696.), 22., 22.);
        p.logo(Rect::new(x + 1082., y + 84., 96., 76.), 1.);
        mid(p, "HUATWENI LAUNCHER · SETUP", left, y + 104., 17., ACCENT);
        for (i, name) in SETUP_STEPS.iter().enumerate() {
            let step = i as u8 + 1;
            let r = Rect::new(left + i as f32 * 246., y + 124., 232., 38.);
            let ink = match step.cmp(&n) {
                std::cmp::Ordering::Less => CYAN,
                std::cmp::Ordering::Equal => WHITE,
                std::cmp::Ordering::Greater => SUB,
            };
            p.text_mid( &format!("{step}  {name}"), r.x + r.w * 0.5, r.y + 16., ty(15.), ink);
            let bar = Rect::new(r.x, r.bottom() - 6., r.w, 5.);
            if step <= n {
                p.gradient(bar, GRAD, 90., 2.5);
            } else {
                well(p, bar, 2.5);
            }
            // Later steps open once there is a game.
            if step <= n || self.game.is_some() {
                let id = SETUP_TAB + i as u32;
                p.hit(id, Part::Button, r);
                self.mark(p, id, r);
            }
        }
        let back = if n == 1 && !self.cfg.meta.setup_done {
            "Quit"
        } else {
            "‹ Back"
        };
        self.button(p, BACK, Rect::new(left, y + 690., 150., 56.), back, false);
        match n {
            1 => {
                mid(p, "Choose your game", left, y + 201., 24., WHITE);
                for (i, (k, v)) in self.hardware().iter().enumerate() {
                    let hx = left + i as f32 * 362.;
                    mid(p, k, hx, y + 245., 12., SUB);
                    let t = fit(p, v, 340., 16.);
                    mid(p, &t, hx, y + 270., 16., WHITE);
                }
                let current = self
                    .game
                    .as_ref()
                    .and_then(|g| g.parent())
                    .map(Path::to_path_buf);
                let titles = self.titles.clone();
                for (i, dir) in titles.iter().take(3).enumerate() {
                    let r = Rect::new(left, y + 300. + i as f32 * 78., 1088., 66.);
                    let on = current.as_deref() == Some(dir.as_path());
                    let id = TITLE + i as u32;
                    let r = self.live_card(p, id, r, on);
                    let name = dir
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let name = fit(p, &name, r.w - 40., 17.);
                    mid(p, &name, r.x + 20., r.y + 22., 19., WHITE);
                    let small = super::kit::tok(super::kit::Size::Small);
                    let path = super::kit::clip_text(p, &dir.display().to_string(), 1040., small);
                    p.text_left_mid(&path, r.x + 20., r.y + 44., small, SUB, false);
                }
                let below = y + 300. + titles.len().min(3) as f32 * 78.;
                if titles.is_empty() {
                    p.text_left_mid(
                        "No game found automatically. Browse to the folder that holds the game.",
                        left,
                        below + 24.,
                        super::kit::tok(super::kit::Size::Body),
                        SUB,
                        false,
                    );
                }
                let by = if titles.is_empty() {
                    below + 44.
                } else {
                    below
                };
                self.button(
                    p,
                    BROWSE,
                    Rect::new(left, by, 240., 50.),
                    "Browse folder…",
                    false,
                );
                if let Some(dir) = current.filter(|c| !titles.contains(c)) {
                    let body = super::kit::tok(super::kit::Size::Body);
                    let t = super::kit::clip_text(p, &format!("Selected · {}", dir.display()), 820., body);
                    p.text_left_mid(&t, left + 260., by + 25., body, CYAN, false);
                }
                self.button(
                    p,
                    NEXT,
                    Rect::new(left + 904., y + 690., 184., 56.),
                    "NEXT",
                    false,
                );
            }
            2 => {
                use super::kit::{Ink, Size, Tone};
                mid(p, "Bring your saves", left, y + 201., 24., WHITE);
                p.text_left_mid(
                    "Import saves from another port, or skip this. You can also do it later under SAVES. Saves already here are backed up first.",
                    left,
                    y + 237.,
                    super::kit::tok(Size::Body),
                    SUB,
                    false,
                );
                let top = y + 262.;
                let h = self.found_saves(p, left, top, 540.);
                self.save_hints(p, left + 556., top, 532., 1);
                let by = top + h + 16.;
                self.btn(p, SAVE_PICK, Rect::new(left, by, 236., 46.), "Import from folder…", Tone::Secondary);
                let (note, ink) = if self.task.is_some() {
                    ("Importing saves…".to_string(), Ink::Dim)
                } else {
                    (self.save_note.clone(), Ink::Ok)
                };
                let note = super::kit::clip_text(p, &note, 264., super::kit::tok(Size::Body));
                p.text_left_mid(&note, left + 256., by + 23., super::kit::tok(Size::Body), super::kit::ink(ink), false);
                self.btn(p, SETUP_SKIP, Rect::new(left + 740., y + 690., 148., 56.), "Skip", Tone::Ghost);
                self.button(p, NEXT, Rect::new(left + 904., y + 690., 184., 56.), "NEXT", false);
            }
            3 => {
                mid(p, "Pick a quality preset", left, y + 201., 24., WHITE);
                let gb = self
                    .hw
                    .dedicated_mib
                    .map_or("your".to_string(), readable_mib);
                mid(
                    p,
                    &format!(
                        "Recommended for your {gb} GPU: {}",
                        PRESETS[self.recommended()].1
                    ),
                    left,
                    y + 256.,
                    18.,
                    AMBER,
                );
                p.text_left_mid(
                    "You can change this any time on Home.",
                    left,
                    y + 290.,
                    super::kit::tok(super::kit::Size::Body),
                    SUB,
                    false,
                );
                self.cards(p, left, y + 330., true);
                self.button(
                    p,
                    NEXT,
                    Rect::new(left + 904., y + 690., 184., 56.),
                    "NEXT",
                    false,
                );
            }
            _ => {
                mid(p, "Ready to explore Leonida", left, y + 201., 24., WHITE);
                let sub = fit(p, &self.subtitle(), 1000., 18.);
                mid(p, &sub, left, y + 256., 18., SUB);
                if !self.steam.is_empty() && !self.installed {
                    let r = Rect::new(left, y + 300., 560., 46.);
                    boxy(p, r, PANEL);
                    mid(p, "Add to Steam", r.x + 16., r.y + r.h * 0.5, 17., WHITE);
                    let on = self.first_steam;
                    self.toggle(p, STEAM, r.right() - 72., r.y + 8., on);
                    p.hit(STEAM, Part::Toggle, r);
                    self.mark(p, STEAM, r);
                    if self.first_steam {
                        self.consent(p, Rect::new(left, y + 358., 560., 46.));
                    }
                }
                self.button(
                    p,
                    DONE,
                    Rect::new(left + 680., y + 690., 200., 56.),
                    "Finish",
                    false,
                );
                self.button(
                    p,
                    PLAY,
                    Rect::new(left + 896., y + 690., 192., 56.),
                    "PLAY",
                    false,
                );
            }
        }
    }
    fn item_height(item: Item) -> f32 {
        match item {
            Item::Themes => theme_picker::grid_height(),
            Item::Head(_) => HEAD_H + GROUP_GAP,
            Item::Row(i) if ROWS[i].key == "native_renderer" => ROW_STRIDE + 106.,
            Item::Row(_) => ROW_STRIDE,
            Item::Warp => WARP_H,
        }
    }
    fn list(&mut self, p: &mut Painter, x: f32, y: f32) {
        let items = self.items();
        let total: f32 = items.iter().map(|i| Self::item_height(*i)).sum();
        let view = LIST_BOTTOM - LIST_TOP;
        self.scroll_max = (total - view).max(0.);
        if std::mem::take(&mut self.reveal) {
            let mut top = 0.;
            for item in &items {
                let hh = Self::item_height(*item);
                let id = match item {
                    Item::Themes => 0,
                    Item::Row(i) if ROWS[*i].key == "native_renderer" && (INSTALL_NATIVE..=CLEAR_NATIVE).contains(&self.focus) => self.focus,
                    Item::Row(i) => ROW + *i as u32,
                    Item::Head(Section::Audio) if matches!(self.focus, MUSIC_START | MUSIC_LOAD) => self.focus,
                    Item::Warp => WARP_FG_OFF,
                    Item::Head(_) => 0,
                };
                if id == self.focus || (*item == Item::Warp && self.focus == WARP_BYPASS) {
                    if top < self.scroll {
                        self.scroll = top;
                    } else if top + hh > self.scroll + view {
                        self.scroll = top + hh - view;
                    }
                    break;
                }
                top += hh;
            }
        }
        self.scroll = self.scroll.clamp(0., self.scroll_max);
        let target = self.scroll;
        let sc = self.spring(902, target, target, SPRING_GENTLE);
        let clip = Rect::new(x + LIST_X - 14., y + LIST_TOP, LIST_W + 28., view);
        p.push_clip(clip);
        // Each heading and its rows stand on one panel.
        let mut top = y + LIST_TOP - sc;
        let mut at = 0;
        while at < items.len() {
            let mut end = at + 1;
            while end < items.len() && !matches!(items[end], Item::Head(_) | Item::Themes) {
                end += 1;
            }
            let hh: f32 = items[at..end].iter().map(|i| Self::item_height(*i)).sum();
            if matches!(items[at], Item::Head(_)) && top + hh >= y + LIST_TOP && top <= y + LIST_BOTTOM {
                plate(p, Rect::new(x + LIST_X, top + 10., LIST_W, hh - 6.), 14., 7.);
            }
            top += hh;
            at = end;
        }
        let mut top = y + LIST_TOP - sc;
        for item in items {
            let hh = Self::item_height(item);
            if top + hh >= y + LIST_TOP && top <= y + LIST_BOTTOM {
                match item {
                    Item::Themes => self.theme_grid(p, x + LIST_X, top, LIST_W),
                    Item::Head(section) => self.section_head(p, x, top, section),
                    Item::Row(i) => self.row(p, x, top, i),
                    Item::Warp => self.warp(p, x, top),
                }
            }
            top += hh;
        }
        p.pop_clip();
        if self.scroll_max > 0. {
            let bar = view * view / (view + self.scroll_max);
            let at = (view - bar) * (sc / self.scroll_max).clamp(0., 1.);
            let track = Rect::new(x + LIST_X + LIST_W + 13., y + LIST_TOP, 5., view);
            well(p, track, 2.5);
            p.gradient(Rect::new(track.x, track.y + at, 5., bar), [LINE; 3], 180., 2.5);
        }
        self.side(p, x, y);
    }
    fn section_head(&mut self, p: &mut Painter, x: f32, top: f32, section: Section) {
        use super::kit::bold;
        if section == Section::Audio {
            for (id, offset, title) in [
                (MUSIC_START, 110., "Choose bootup MP3"),
                (MUSIC_LOAD, 320., "Choose loading MP3"),
            ] {
                self.button(p, id, Rect::new(x + LIST_X + offset, top + 15., 200., 30.), title, false);
            }
        }
        let bar = Rect::new(x + LIST_X + 10., top + 22., 4., 16.);
        p.rect(bar, ACCENT, 2.);
        p.text_left_mid(section.title(), x + LIST_X + 22., top + 30., bold(17.), WHITE, false);
        // On the Expert page: how many of a group's values are not the preset's.
        let n = if self.page == Page::Expert { self.changes(section) } else { 0 };
        if n > 0 {
            let badge = format!("{n} changed");
            let bw = p.measure(&badge, bold(13.), false) + 20.;
            let br = Rect::new(x + LIST_X + LIST_W - bw - 18., top + 19., bw, 22.);
            p.rect(br, AMBER.alpha(0.18), 11.);
            p.text_mid(&badge, br.x + bw * 0.5, br.y + br.h * 0.5, bold(13.), AMBER);
        }
    }
    fn warp(&mut self, p: &mut Painter, x: f32, top: f32) {
        let r = Rect::new(x + LIST_X, top + 4., LIST_W, WARP_H - 10.);
        let r = r.inset(10., 0.);
        p.rect(r, ALERT, 12.);
        p.border(r, BAD.alpha(0.6), 1., 12., None);
        mid(
            p,
            "Frame Warp conflicts with frame generation",
            r.x + 16.,
            r.y + 22.,
            17.,
            BAD,
        );
        let detail = "Turn frame generation off, or allow both with the experimental bypass.";
        let d = fit(p, detail, LIST_W - 32., 14.);
        p.text_left_mid(&d, r.x + 16., r.y + 46., ty(14.), WHITE, false);
        self.button(
            p,
            WARP_FG_OFF,
            Rect::new(r.x + 16., r.y + 62., 170., 34.),
            "Disable FG",
            false,
        );
        self.button(
            p,
            WARP_BYPASS,
            Rect::new(r.x + 198., r.y + 62., 280., 34.),
            "Allow experimental bypass",
            false,
        );
    }
    fn row(&mut self, p: &mut Painter, x: f32, top: f32, i: usize) {
        use super::kit::{Size, bold, clip_text, tok};
        let row = ROWS[i];
        let id = ROW + i as u32;
        let r = Rect::new(x + LIST_X + 6., top, LIST_W - 12., ROW_H);
        if row.key == "native_renderer" {
            let root = &self.root;
            let info = updater::native::manifest().map(|m| {
                let state = if !updater::native::installed(root) { "Not installed" }
                    else if updater::native::current(root, &m) { "Installed" }
                    else { "Update needed - using Classic" };
                format!("{state}   /   {} MiB download   /   {} GiB free needed for setup", m.size.div_ceil(1<<20), updater::native::space(root))
            }).unwrap_or_else(|| "Local build".into());
            mid(p, &info, r.x + 16., top + 66., 14., CYAN);
            mid(p, "First start takes several minutes (about 7 on a fast PC). The rest finishes after you close the game.", r.x + 16., top + 88., 14., WHITE);
            let mut left = r.x + 16.;
            for (action, text) in self.native_buttons() {
                let width = if action == INSTALL_NATIVE { 108. } else if action == REMOVE_NATIVE { 166. } else { 212. };
                self.button(p, action, Rect::new(left, top + 101., width, 36.), text, false);
                left += width + 8.;
            }
        }
        let enabled = self.enabled(i);
        let a = if enabled { 1. } else { 0.42 };
        let h = ease(self.hover_t(id));
        p.rect(Rect::new(r.x + 10., r.y - 0.5, r.w - 20., 1.), LINE.alpha(0.35 * (1. - h)), 0.);
        if h > 0.01 {
            // The row under the pointer comes forward a little.
            p.rect(r, ACCENT.alpha(0.03 * h), 10.);
        }
        // Wide controls leave less room for the words.
        let words = r.w - 32. - match row.kind {
            Kind::Toggle => 70.,
            Kind::Slider { .. } => 306.,
            Kind::Text => 330.,
            Kind::Choice(v) if v.len() > 25 => 396.,
            _ => 250.,
        };
        let title = super::rows::title(row);
        let t = clip_text(p, title, words - 14., bold(15.));
        p.text_left_mid(&t, r.x + 16., r.y + 14., bold(15.), WHITE.alpha(a), false);
        if self.row_changed(i) {
            // Not what the preset sets.
            let tw = p.measure(&t, bold(15.), false);
            p.rect(Rect::new(r.x + 25. + tw, r.y + 11., 6., 6.), AMBER.alpha(a), 3.);
        }
        let hint = clip_text(p, super::rows::hint(row), words, tok(Size::Small));
        p.text_left_mid(&hint, r.x + 16., r.y + 32., tok(Size::Small), SUB.alpha(0.86 * a), false);
        let control = Rect::new(r.right() - 238., r.y + 7., 226., 32.);
        if !enabled {
            p.hit(id, Part::Label, r);
            self.ring(p, id, r);
            let v = clip_text(p, &self.value_label(i), 226., bold(14.));
            p.text_right_mid(&v, r.right() - 12., r.y + r.h * 0.5, bold(14.), SUB.alpha(a), false);
            return;
        }
        let typing = self
            .typing
            .as_ref()
            .filter(|(t, _)| *t == i)
            .map(|(_, s)| s.clone());
        match row.kind {
            Kind::Toggle => {
                let on = (row.get)(&self.cfg) == "on";
                p.hit(id, Part::Toggle, r);
                self.switch_draw(p, id, r.right() - 58., r.y + 11., on);
            }
            Kind::Slider { min, max, .. } => {
                let raw = (row.get)(&self.cfg);
                let v = raw.parse::<i32>().unwrap_or(min);
                let track = Rect::new(r.right() - 290., r.y + 17., 190., 12.);
                let f = ((v - min) as f32 / (max - min).max(1) as f32).clamp(0., 1.);
                p.hit(id, Part::Row, r);
                let shown = row.label(&raw);
                self.slider(p, id, track, f, &shown);
                p.hit(id, Part::SliderTrack, track.inset(0., -6.));
            }
            Kind::Text => {
                let shown = match &typing {
                    Some(s) => format!("{s}|"),
                    None => {
                        let v = (row.get)(&self.cfg);
                        if v.is_empty() { "None".into() } else { v }
                    }
                };
                let field = Rect::new(r.right() - 332., r.y + 7., 320., 32.);
                well(p, field, 9.);
                if typing.is_some() {
                    p.border(field, ACCENT, 1.5, 9., Some((ACCENT.alpha(0.3), 8.)));
                }
                let v = clip_text(p, &shown, 296., tok(Size::Body));
                p.text_left_mid(&v, field.x + 12., field.y + field.h * 0.5, tok(Size::Body), WHITE, false);
                p.hit(id, Part::Row, r);
                p.hit(id, Part::Value, field);
            }
            _ => {
                let shown = match &typing {
                    Some(s) => format!("{s}| fps · Enter"),
                    None => self.value_label(i),
                };
                p.hit(id, Part::Row, r);
                let choices = self.choices(i);
                let current = (row.get)(&self.cfg);
                let idx = choices.iter().position(|(k, _)| *k == current).unwrap_or(0);
                let count = if matches!(row.kind, Kind::FrameRate) { 1 } else { choices.len() };
                self.stepper_draw(p, id, control, &shown, idx, count);
                let left = Rect::new(control.x, control.y, control.w * 0.5, control.h);
                let right = Rect::new(control.x + control.w * 0.5, control.y, control.w * 0.5, control.h);
                p.hit(id, Part::StepLeft, left);
                p.hit(id, Part::StepRight, right);
                // Long F10 ranges can have hundreds of levels. Keep the arrows for single steps.
                if matches!(row.kind, Kind::Choice(values) if values.len() > 25) {
                    let track = Rect::new(control.x - 151., r.y + 17., 135., 12.);
                    self.slider(p, id, track, idx as f32 / (count - 1) as f32, "");
                    p.hit(id, Part::SliderTrack, track.inset(0., -6.));
                }
            }
        }
        self.ring(p, id, r);
    }
    /// Whether a row differs from what the active preset (or the defaults) would set.
    fn row_changed(&self, i: usize) -> bool {
        let mut base = LmbConfig::default();
        if let Some(k) = self.selected() {
            let _ = base.apply_profile(PRESETS[k].0);
        }
        (ROWS[i].get)(&self.cfg) != (ROWS[i].get)(&base)
    }
    fn side(&mut self, p: &mut Painter, x: f32, y: f32) {
        let focus = if self.mode == InputMode::Pointer {
            self.hover.unwrap_or(self.focus)
        } else {
            self.focus
        };
        let row = (ROW..TITLE)
            .contains(&focus)
            .then(|| (focus - ROW) as usize)
            .and_then(|i| ROWS.get(i));
        let small = TypeToken { size: 13.5, line: 20., semibold: false };
        let title = row.map_or("Settings", |row| super::rows::title(*row));
        let help = row.map_or(
            "Point at a setting to read what it does and what it costs. Changes save by themselves. Undo is in the message at the bottom.",
            |row| row.help,
        );
        let title_type = super::kit::bold(17.);
        let inner = SIDE_W - 40.;
        let title_h = p.wrapped_height(title, inner, title_type);
        let help_h = p.wrapped_height(help, inner, small);
        let tags = row.map_or(vec![], |row| super::rows::effects(*row));
        // The panel keeps one height for short texts, so that it does not jump about.
        let height = (title_h + help_h + 58. + if tags.is_empty() { 0. } else { 40. }).max(208.);
        let r = Rect::new(x + SIDE_X, y + LIST_TOP + 2., SIDE_W, height);
        plate(p, r, 16., 12.);
        p.wrap(title, r.x + 20., r.y + 34., inner, title_type, WHITE);
        let mut line = r.y + 34. + title_h;
        p.wrap(help, r.x + 20., line, inner, small, SUB);
        line += help_h;
        let mut left = r.x + 20.;
        for (text, tone) in tags {
            let c = match tone {
                super::rows::Effect::Cost => AMBER,
                super::rows::Effect::Gain => super::kit::OK,
                super::rows::Effect::Note => SUB,
            };
            let w = p.measure(text, super::kit::bold(13.), false) + 20.;
            if left + w > r.right() - 16. {
                break;
            }
            let tag = Rect::new(left, line - 4., w, 24.);
            p.rect(tag, c.alpha(0.14), 12.);
            p.border(tag, c.alpha(0.5), 1., 12., None);
            p.text_mid(text, tag.x + w * 0.5, tag.y + tag.h * 0.5, super::kit::bold(13.), c);
            left += w + 8.;
        }
        if row.is_some_and(|row| row.key.starts_with("hdr_")) && !self.cfg.display.hdr {
            mid(p, "Turn on HDR to change this.", r.x + 20., r.bottom() - 18., 14., AMBER);
        }
        if !matches!(self.page, Page::Upscaling | Page::Graphics) {
            return;
        }
        let mut top = r.bottom() + 16.;
        let guards = self.guardrails.clone();
        for (g, guard) in guards.iter().enumerate() {
            let color = match guard.severity {
                frontier::GuardrailSeverity::Conflict => BAD,
                frontier::GuardrailSeverity::Warning => AMBER,
                frontier::GuardrailSeverity::Info => CYAN,
            };
            let width = SIDE_W - 32.;
            let title_type = TypeToken {
                line: 21.,
                ..ty(17.)
            };
            let detail_type = TypeToken {
                line: 20.,
                ..ty(16.)
            };
            let title_h = p.wrapped_height(&guard.title, width, title_type);
            let detail_h = p.wrapped_height(&guard.detail, width, detail_type);
            let buttons_top = title_h + detail_h + 15.;
            let height = buttons_top + guard.fixes.len() as f32 * 40. + 10.;
            if top + height > y + LIST_BOTTOM {
                break;
            }
            let gr = Rect::new(x + SIDE_X, top, SIDE_W, height);
            plate(p, gr, 14., 8.);
            p.border(gr, color.alpha(0.6), 1., 14., None);
            let left = gr.x + 16.;
            p.wrap(&guard.title, left, top + 25., width, title_type, color);
            p.wrap(
                &guard.detail,
                left,
                top + 28. + title_h,
                width,
                detail_type,
                SUB,
            );
            for (f, fix) in guard.fixes.iter().enumerate() {
                self.button(
                    p,
                    GUARD + g as u32 * 4 + f as u32,
                    Rect::new(left, top + buttons_top + f as f32 * 40., width, 34.),
                    &fix.label,
                    false,
                );
            }
            top += height + 10.;
        }
    }
    /// A tool: its name, what it does, and room for a switch or two at the foot.
    fn tile(&mut self, p: &mut Painter, id: u32, r: Rect, title: &str, what: &str, state: &str) -> Rect {
        use super::kit::{Size, bold, clip_text, tok};
        let r = self.live_card(p, id, r, false);
        let mark = Rect::new(r.x + 8., r.y + 20., 4., 18.);
        p.rect(mark, ACCENT, 2.);
        let t = clip_text(p, title, r.w - 60., bold(17.));
        p.text_left_mid(&t, r.x + 18., r.y + 29., bold(17.), WHITE, false);
        p.wrap(what, r.x + 18., r.y + 62., r.w - 36., TypeToken { size: 13., line: 18., semibold: false }, SUB);
        if !state.is_empty() {
            let t = clip_text(p, state, r.w - 36., tok(Size::Small));
            p.text_left_mid(&t, r.x + 18., r.bottom() - 23., tok(Size::Small), ACCENT, false);
        }
        r
    }
    /// A small switch with its words at the foot of a tool.
    fn tile_switch(&mut self, p: &mut Painter, id: u32, r: Rect, words: &str, on: bool) {
        let at = Rect::new(r.x + 10., r.bottom() - 44., r.w - 20., 36.);
        let h = ease(self.hover_t(id));
        p.rect(at, SURFACE_HI.alpha(0.35 + 0.35 * h), 10.);
        p.text_left_mid(words, at.x + 10., at.y + at.h * 0.5, super::kit::bold(13.), WHITE, false);
        self.switch_draw(p, id, at.right() - 56., at.y + 6., on);
        p.hit(id, Part::Toggle, at);
        self.ring(p, id, at);
    }
    pub(super) fn heap_line(&self) -> String {
        match &self.heap {
            Some(r) => match r.state {
                nv_heap::State::Offer => format!(
                    "Raise to {} MB{}",
                    r.target,
                    r.last_read
                        .map_or(String::new(), |v| format!(" · now {v} MB"))
                ),
                nv_heap::State::Adequate | nv_heap::State::Verified => {
                    format!("OK · {} MB", r.last_read.unwrap_or(r.target))
                }
                state => format!("{state:?} · Retry"),
            },
            None => self.heap_status.clone(),
        }
    }
    /// TOOLS: nine things to do, and what is left to tidy up below them.
    fn tools(&mut self, p: &mut Painter, x: f32, y: f32) {
        let y = y + LIST_TOP;
        let cache = self.cache_dir().display().to_string();
        let steam = if self.installed {
            "Already in Steam. Press to renew it"
        } else if self.steam.is_empty() {
            "Sign into Steam once first"
        } else {
            ""
        };
        let changed = self.cfg.overrides.len();
        let extra = match changed {
            0 => String::new(),
            n => format!("{n} expert {} in [overrides]", if n == 1 { "value" } else { "values" }),
        };
        let game = self
            .game
            .as_ref()
            .and_then(|g| g.parent())
            .map(|d| d.display().to_string())
            .unwrap_or_else(|| "Not chosen yet".into());
        let feed = if self.cfg.ui.update_feed.trim().is_empty() { "Set update_feed in lmb.toml first" } else { "" };
        let mode = self.presence_mode();
        let tiles: [(u32, &str, &str, &str); 9] = [
            (STEAM, "Add to Steam", "Puts the game in your Steam library, with pictures.", steam),
            (DESKTOP, "Desktop shortcut", "Starts the game straight from your desktop.", ""),
            (GAME, "Game folder", "Change where the game is.", &game),
            (SHADERS, "Shader cache", "Move, open or clear the prepared shaders.", &cache),
            (HISTORY, "Earlier settings", "Every change is kept. Go back to any of them.", ""),
            (REPORT, "Bug report", "Packs the logs into one file you can send.", ""),
            (LMB_FILE, "Settings file", "Opens lmb.toml, with everything you can set here.", &extra),
            (PRESENCE, "Discord status", "What your friends see: nothing, the game, or all of it.", ""),
            (TEST_BUILDS, "Test builds", "Offers versions that are not finished yet as well.", feed),
        ];
        const H: f32 = 142.;
        for (n, (id, title, what, state)) in tiles.iter().enumerate() {
            let (col, row) = ((n % 3) as f32, (n / 3) as f32);
            let r = Rect::new(x + 48. + col * 399., y + row * (H + 14.), 386., H);
            let state = if *id == STEAM { "" } else { *state };
            let r = self.tile(p, *id, r, title, what, state);
            match *id {
                STEAM => {
                    let on = self.close_steam;
                    self.tile_switch(p, CONSENT, r, "Close Steam for me", on);
                    let note = if self.steam.len() > 1 {
                        let name = format!("Account {} of {}", self.account + 1, self.steam.len());
                        self.chip(p, ACCOUNT, Rect::new(r.right() - 150., r.y + 14., 136., 26.), &name, false);
                        steam.split(". ").next().unwrap_or("")
                    } else {
                        steam
                    };
                    p.text_left_mid(note, r.x + 18., r.y + 79., super::kit::tok(super::kit::Size::Small), ACCENT, false);
                }
                REPORT => {
                    let on = self.include_save;
                    self.tile_switch(p, INCLUDE_SAVE, r, "Add my newest save", on);
                }
                PRESENCE => {
                    let stop = PRESENCE_MODES.iter().position(|m| *m == mode).unwrap_or(2);
                    self.toggle3(p, r.x + 14., r.bottom() - 42., r.w - 28., stop);
                }
                TEST_BUILDS => {
                    let on = self.cfg.ui.test_builds;
                    self.switch_draw(p, *id, r.right() - 62., r.y + 17., on);
                }
                _ => {}
            }
        }
        let below = y + 3. * (H + 14.) + 4.;
        let mut left = x + 48.;
        if let Some(clean) = self.cleanup.label(true) {
            let armed = self.cleanup.armed();
            let (id, text) = if armed { (CONFIRM_CLEAN, "Click again to confirm".to_string()) } else { (CLEAN, clean) };
            self.button(p, id, Rect::new(left, below, 386., 42.), &text, armed);
            left += 399.;
        }
        if let Some(path) = self.last_report.clone() {
            let t = fit(p, &format!("Last report: {}", path.display()), x + 1080. - left, 15.);
            mid(p, &t, left, below + 21., 15., SUB);
            self.button(p, REPORT_REVEAL, Rect::new(x + 1092., below, 140., 42.), "Show file", false);
        }
    }
    fn shader(&mut self, p: &mut Painter, x: f32, y: f32) {
        let y = y + 96.;
        let dir = self.cache_dir();
        let r = Rect::new(x + 48., y, 1184., 210.);
        plate(p, r, 16., 10.);
        let custom = !self.cfg.meta.cache_dir.trim().is_empty();
        mid(p, if custom { "Your folder" } else { "Default folder" }, r.x + 22., r.y + 28., 15., SUB);
        let t = fit(p, &dir.display().to_string(), r.w - 44., 18.);
        mid(p, &t, r.x + 22., r.y + 56., 18., WHITE);
        let buttons = [
            (CACHE_PICK, "Choose folder…"),
            (CACHE_OPEN, "Open folder"),
            (CACHE_CLEAR, "Clear cache"),
            (CACHE_RESET, "Back to default"),
        ];
        for (i, (id, text)) in buttons.iter().enumerate() {
            let tone = if *id == CACHE_CLEAR { super::kit::Tone::Danger } else { super::kit::Tone::Secondary };
            self.btn(p, *id, Rect::new(r.x + 22. + i as f32 * 288., r.y + 84., 276., 46.), text, tone);
        }
        p.wrap(
            "Prepared shaders make the game start faster and run without small stops. After clearing, the next start prepares them again, which takes some minutes. Close the game first.",
            r.x + 22.,
            r.y + 162.,
            r.w - 44.,
            TypeToken { size: 13.5, line: 20., semibold: false },
            SUB,
        );
        let at = Rect::new(x + 48., r.bottom() + 18., 560., 46.);
        if let Some(clean) = self.cleanup.label(false) {
            let armed = self.cleanup.armed();
            self.button(p, if armed { CONFIRM_CLEAN } else { CLEAN }, at, &clean, armed);
        } else if let Some(old) = self.old_cache() {
            let name = old.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            self.button(p, OLD_CACHE, at, &format!("Delete old shader cache · {name}"), false);
        }
    }
    /// SAVES: save folders found on this PC, the backups made here, and where to look.
    fn saves(&mut self, p: &mut Painter, a: Rect) {
        use super::kit::{Ink, Size, Tone};
        p.text_left_mid("Save manager", a.x, a.y + 27., super::kit::tok(Size::Title), WHITE, false);
        let kept = saves::home::home(&self.root);
        let place = if kept == self.root {
            "Your saves are kept in the launcher's own data folder.".into()
        } else {
            let folder = kept.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            format!(r"Your saves are kept in %APPDATA%\{folder}, safe when this folder goes.")
        };
        let place = super::kit::clip_text(p, &place, a.w - 628., super::kit::tok(Size::Body));
        p.text_left_mid(&place, a.x, a.y + 55., super::kit::tok(Size::Body), super::kit::ink(Ink::Dim), false);
        self.btn(p, SAVE_FOLDER, Rect::new(a.right() - 612., a.y + 16., 146., 46.), "Open folder", Tone::Ghost);
        self.btn(p, SAVE_PICK, Rect::new(a.right() - 454., a.y + 16., 236., 46.), "Import from folder…", Tone::Secondary);
        self.btn(p, SAVE_BACKUP, Rect::new(a.right() - 206., a.y + 16., 206., 46.), "Back up now", Tone::Main);
        let backups: Vec<String> = self
            .backups
            .iter()
            .take(SAVE_ROWS)
            .map(|d| format!("{}|", d.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()))
            .collect();
        let w = (a.w - 16.) / 2.;
        let top = a.y + 84.;
        let found = self.found_saves(p, a.x, top, w);
        let empty = "No backups yet. Back up now makes the first one.";
        let made = self.save_card(p, Rect::new(a.x + w + 16., top, w, 0.), ("Backups", empty), &backups, BACKUP, "Restore");
        self.save_hints(p, a.x, top + found.max(made) + 14., a.w, 2);
    }
    /// The save folders found on this PC, each with Import. Returns the card's height.
    fn found_saves(&mut self, p: &mut Painter, x: f32, y: f32, w: f32) -> f32 {
        let rows: Vec<String> = self
            .save_sources
            .iter()
            .take(SAVE_ROWS)
            .map(|s| format!("{}|{} saves · {}", s.label, s.slot_count, legacy_cache::readable(s.total_bytes)))
            .collect();
        let words = ("Found save folders", "No other saves found. Use Import from folder…");
        self.save_card(p, Rect::new(x, y, w, 0.), words, &rows, SAVE_SOURCE, "Import")
    }
    /// A titled list of `name|detail` rows with a button each. Returns the card's height.
    fn save_card(
        &mut self,
        p: &mut Painter,
        at: Rect,
        (title, empty): (&str, &str),
        rows: &[String],
        base: u32,
        action: &str,
    ) -> f32 {
        use super::kit::{Ink, Size, Tone, clip_text, tok};
        let h = 56. + rows.len().max(1) as f32 * 54.;
        let card = Rect::new(at.x, at.y, at.w, h);
        self.card(p, card, false);
        p.text_left_mid(title, card.x + 22., card.y + 26., super::kit::tok(Size::H), super::kit::ink(Ink::Main), false);
        if rows.is_empty() {
            let empty = clip_text(p, empty, card.w - 44., tok(Size::Body));
            p.text_left_mid(&empty, card.x + 22., card.y + 77., super::kit::tok(Size::Body), super::kit::ink(Ink::Dim), false);
        }
        for (i, row) in rows.iter().enumerate() {
            let y = card.y + 50. + i as f32 * 54.;
            p.rect(Rect::new(card.x + 22., y, card.w - 44., 1.), LINE, 0.);
            let (name, detail) = row.split_once('|').unwrap_or((row, ""));
            let name = clip_text(p, name, card.w - 200., tok(Size::Body));
            p.text_left_mid(&name, card.x + 22., y + if detail.is_empty() { 27. } else { 17. }, super::kit::tok(Size::Body), super::kit::ink(Ink::Main), false);
            p.text_left_mid(detail, card.x + 22., y + 37., super::kit::tok(Size::Small), super::kit::ink(Ink::Dim), false);
            self.btn(p, base + i as u32, Rect::new(card.right() - 152., y + 9., 130., 36.), action, Tone::Secondary);
        }
        h
    }
    /// Where other ports keep their saves, in one or two columns.
    fn save_hints(&mut self, p: &mut Painter, x: f32, y: f32, w: f32, columns: usize) {
        use super::kit::{Ink, Size, clip_text, tok};
        const ROW_H: f32 = 44.;
        // The tip takes the cell after the last port.
        let cells = saves::SAVE_HINTS.len() + 1;
        let card = Rect::new(x, y, w, 56. + cells.div_ceil(columns) as f32 * ROW_H);
        self.card(p, card, false);
        p.text_left_mid("Where other ports keep their saves", card.x + 22., card.y + 26., super::kit::tok(Size::H), super::kit::ink(Ink::Main), false);
        let cell_w = (card.w - 44.) / columns as f32;
        let tip = ("Hidden folder?", "Type %APPDATA% in the folder window. A port's main folder works too.");
        for (i, (port, place)) in saves::SAVE_HINTS.into_iter().chain([tip]).enumerate() {
            let cx = card.x + 22. + (i % columns) as f32 * cell_w;
            let cy = card.y + 48. + (i / columns) as f32 * ROW_H;
            p.text_left_mid(port, cx, cy + 11., super::kit::tok(Size::Body), super::kit::ink(Ink::Main), false);
            let place = clip_text(p, place, cell_w - 8., tok(Size::Small));
            p.text_left_mid(&place, cx, cy + 30., super::kit::tok(Size::Small), super::kit::ink(Ink::Dim), false);
        }
    }
    fn history(&mut self, p: &mut Painter, x: f32, y: f32) {
        let y = y + 96.;
        let rows: Vec<_> = self.snapshots.iter().skip(self.offset).take(PAGE_SIZE).cloned().collect();
        if rows.is_empty() {
            mid(p, "No earlier settings yet. They appear here after your first change.", x + 48., y + 34., 17., SUB);
        }
        for (i, snap) in rows.iter().enumerate() {
            let r = Rect::new(x + 48., y + i as f32 * 74., 1184., 64.);
            plate(p, r, 14., 7.);
            if snap.pinned {
                p.rect(Rect::new(r.x + 20., r.y + 29., 8., 8.), AMBER, 4.);
            }
            let summary = if snap.summary.is_empty() { "Settings saved" } else { snap.summary.as_str() };
            let t = fit(p, summary, 940., 16.);
            mid(p, &t, r.x + 38., r.y + 21., 16., WHITE);
            mid(p, &snap.display_time, r.x + 38., r.y + 43., 13., SUB);
            self.button(p, RESTORE + i as u32, Rect::new(r.right() - 158., r.y + 12., 142., 40.), "Restore", false);
        }
        let foot = y + PAGE_SIZE as f32 * 74. + 6.;
        if self.offset > 0 {
            self.button(p, PREV, Rect::new(x + 48., foot, 160., 42.), "Newer", false);
        }
        if self.offset + PAGE_SIZE < self.snapshots.len() {
            self.button(p, MORE, Rect::new(x + 1072., foot, 160., 42.), "Older", false);
        }
    }
    /// While the game starts: how far, and something to read. No word about shaders.
    fn launching_view(&mut self, p: &mut Painter, x: f32, y: f32) {
        use super::kit::{Size, bold, clip_text, tok};
        let r = Rect::new(x + 250., y + 200., 780., 380.);
        plate(p, r, 22., 8.);
        p.logo(Rect::new(r.x + r.w * 0.5 - 60., r.y + 22., 120., 95.), 1.);
        let cx = r.x + r.w * 0.5;
        let (phase, fraction) = match &self.launch {
            Some(l) => (l.phase(), l.fraction()),
            None => ("Finishing".into(), Some(1.)),
        };
        let percent = fraction.map(|f| (f * 100.) as u8);
        let big = percent.map_or(phase.clone(), |f| format!("{f}%"));
        let big = clip_text(p, &big, r.w - 100., bold(24.));
        p.text_mid(&big, cx, r.y + 154., bold(24.), WHITE);
        self.progress(p, Rect::new(r.x + 60., r.y + 190., r.w - 120., 12.), fraction.unwrap_or(-1.));
        let line = self.captions.update(percent.unwrap_or(0), self.now());
        let line = clip_text(p, line, r.w - 100., tok(Size::Small));
        p.text_mid(&line, cx, r.y + 225., tok(Size::Small), SUB);
        p.text_mid(
            "The launcher steps aside when the game window opens and comes back when you quit.",
            cx,
            r.y + 279.,
            tok(Size::Small),
            SUB.alpha(0.7),
        );
        self.btn(p, CANCEL, Rect::new(cx - 80., r.bottom() - 70., 160., 46.), "Cancel", super::kit::Tone::Danger);
    }
    fn crash_view(&mut self, p: &mut Painter, x: f32, y: f32) {
        let Some(diag) = self.crash.clone() else {
            return;
        };
        let r = Rect::new(x + 48., y + 96., 1184., 620.);
        let (left, inner) = (r.x + 28., r.w - 56.);
        let body = TypeToken { size: 14.5, line: 22., semibold: false };
        let words = p.wrapped_height(&diag.summary, inner, body);
        let shaders = if diag.faulting_pipelines.is_empty() { 0. } else { 60. };
        let fixes = self.crash_fixes();
        let height = 168. + words + shaders + fixes.len().div_ceil(3) as f32 * 62.;
        let r = Rect::new(r.x, r.y, r.w, height);
        plate(p, r, 18., 8.);
        p.border(r, BAD.alpha(0.5), 1., 18., None);
        mid(p, "The game closed unexpectedly", left, r.y + 40., 16., BAD);
        let t = fit(p, &diag.title, inner, 28.);
        mid(p, &t, left, r.y + 78., 28., WHITE);
        p.text_left_mid(&format!("Exit code {}", diag.code_hex), left, r.y + 106., super::kit::tok(super::kit::Size::Body), SUB, false);
        p.wrap(&diag.summary, left, r.y + 138., inner, body, WHITE);
        let mut top = r.y + 138. + words;
        if !diag.faulting_pipelines.is_empty() {
            mid(p, "Shaders it was drawing with", left, top + 12., 15., AMBER);
            let mut shown = diag.faulting_pipelines.iter().take(4).cloned().collect::<Vec<_>>().join("  ");
            if diag.faulting_pipelines.len() > 4 {
                shown.push_str(&format!("  +{} more", diag.faulting_pipelines.len() - 4));
            }
            p.text_left_mid(&shown, left, top + 31., ty(14.), WHITE, true);
            top += shaders;
        }
        for (i, fix) in fixes.iter().enumerate() {
            let (col, row) = ((i % 3) as f32, (i / 3) as f32);
            let r = Rect::new(left + col * 380., top + 4. + row * 62., 368., 48.);
            self.button(p, CRASH + i as u32, r, fix.label(), fix.recommended(&diag));
        }
    }
}

#[test]
fn the_night_is_opaque_and_follows_the_theme() {
    let of = |id| night(320, 180, larp_settings::theme::palette(id));
    let (a, b) = (of("graphite"), of("light"));
    assert!(a.rgba.chunks_exact(4).chain(b.rgba.chunks_exact(4)).all(|p| p[3] == 255));
    let mean = |i: &Image| i.rgba.iter().map(|v| u32::from(*v)).sum::<u32>() / i.rgba.len() as u32;
    assert!(mean(&a) < 90 && mean(&b) > 190, "{} {}", mean(&a), mean(&b));
    assert_eq!(a.rgba, of("graphite").rgba);
}
