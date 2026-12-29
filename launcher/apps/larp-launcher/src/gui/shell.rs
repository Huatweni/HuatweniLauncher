//! The window's frame: the window buttons and the line along its edge, the logo and main tabs on
//! a panel down the left side, the sub tabs and setting search along the top, and the dock at the
//! bottom (status, PLAY with its menu).
use super::kit::*;
use super::paint::{AMBER, GRAD, canvas};
use super::*;

pub(crate) const SIDEBAR_W: f32 = 176.;
/// The panel itself, painted from the window's left edge. Everything on it stands in one column
/// with the same room left and right, and icons, card and version text share one left edge.
const PANEL_W: f32 = SIDEBAR_W - 4.;
const PANEL_PAD: f32 = 12.;
const COLUMN_W: f32 = PANEL_W - 2. * PANEL_PAD;
const COLUMN_INSET: f32 = 14.;
/// The dock's height, and the version button in it, level with PLAY.
const DOCK_H: f32 = 72.;
const VERSION_H: f32 = 48.;
fn version_rect(fh: f32) -> Rect {
    Rect::new(PANEL_PAD, fh - (DOCK_H + VERSION_H) * 0.5, COLUMN_W, VERSION_H)
}
pub(crate) const SUB_H: f32 = 52.;
/// Where page content starts and the bottom bar begins (canvas units).
pub(crate) const CONTENT_TOP: f32 = SUB_H + 4.;
pub(crate) const BOTTOM_TOP: f32 = 742.;

/// The window buttons, top right: ids and their size. Windows shows no bar of its own.
pub(crate) const WIN_MIN: u32 = 50;
pub(crate) const WIN_MAX: u32 = 51;
pub(crate) const WIN_CLOSE: u32 = 52;
const WIN_W: f32 = 44.;
const WIN_H: f32 = 34.;
/// Room at the top right that belongs to the window buttons.
pub(crate) const WIN_ROOM: f32 = 3. * WIN_W + 10.;

/// What of the window a point is on, for Windows to drag, size and snap by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FramePart {
    Page,
    Caption,
    Maximize,
}

/// The area a page module paints into.
pub(crate) fn content(x: f32) -> Rect {
    Rect::new(x + 48., CONTENT_TOP + 8., 1184., BOTTOM_TOP - CONTENT_TOP - 16.)
}

/// The five main tabs' pictures, 18 x 18, all in the same thin line with round ends.
fn nav_icon(p: &mut Painter, i: usize, x: f32, y: f32, c: Rgba) {
    const W: f32 = 1.6;
    let at = |dx: f32, dy: f32| [x + dx, y + dy];
    match i {
        // A house.
        0 => {
            lines(p, &[at(1.2, 8.6), at(9., 1.8), at(16.8, 8.6)], W, c);
            lines(p, &[at(3.6, 7.), at(3.6, 16.2), at(14.4, 16.2), at(14.4, 7.)], W, c);
            lines(p, &[at(7., 16.), at(7., 11.2), at(11., 11.2), at(11., 16.)], W, c);
        }
        // Three sliders. The lines stop at the knobs.
        1 => {
            for (cx, cy) in [(6., 3.), (12., 9.), (5., 15.)] {
                p.segment(at(1., cy), at(cx - 2.4, cy), W, c);
                p.segment(at(cx + 2.4, cy), at(17., cy), W, c);
                p.border_free(Rect::new(x + cx - 2.8, y + cy - 2.8, 5.6, 5.6), c, W, 2.8);
            }
        }
        // Three tiles and a plus.
        2 => {
            for (dx, dy) in [(1., 1.), (10.4, 1.), (1., 10.4)] {
                p.border_free(Rect::new(x + dx, y + dy, 6.6, 6.6), c, W, 1.8);
            }
            p.segment(at(13.7, 10.8), at(13.7, 16.6), W, c);
            p.segment(at(10.8, 13.7), at(16.6, 13.7), W, c);
        }
        // A disk.
        3 => {
            let edge = [
                at(2.6, 1.8), at(12.6, 1.8), at(16.2, 5.4), at(16.2, 15.4), at(15.4, 16.2),
                at(2.6, 16.2), at(1.8, 15.4), at(1.8, 2.6), at(2.6, 1.8),
            ];
            lines(p, &edge, W, c);
            lines(p, &[at(5.4, 2.), at(5.4, 6.), at(11., 6.), at(11., 2.)], W, c);
            lines(p, &[at(5., 16.), at(5., 10.6), at(13., 10.6), at(13., 16.)], W, c);
        }
        // A chip.
        _ => {
            p.border_free(Rect::new(x + 3., y + 3., 12., 12.), c, W, 2.6);
            p.border_free(Rect::new(x + 6.6, y + 6.6, 4.8, 4.8), c, W, 1.2);
            for k in [6.4, 11.6] {
                p.segment(at(k, 0.8), at(k, 3.), W, c);
                p.segment(at(k, 15.), at(k, 17.2), W, c);
                p.segment(at(0.8, k), at(3., k), W, c);
                p.segment(at(15., k), at(17.2, k), W, c);
            }
        }
    }
}

impl AppState {
    pub(crate) fn sub_tabs(&self) -> &'static [&'static str] {
        match self.page.tab() {
            Some(0) => presets::PRESETS_TABS,
            Some(1) => &SETTINGS_TABS,
            Some(2) => mods::MODS_TABS,
            Some(3) => &["Saves"],
            Some(4) => system::SYSTEM_TABS,
            _ => &[],
        }
    }
    fn sub_selected(&self) -> Option<usize> {
        match self.page.tab() {
            Some(0) | Some(3) => Some(0),
            Some(1) => self.page.settings_tab(),
            Some(4) if self.page == Page::Performance => Some(3),
            Some(2) | Some(4) => Some(self.sub),
            _ => None,
        }
    }

    /// Where a point of the window is: on one of its buttons, on the empty bar at the top (which
    /// moves the window), or on the page. `x`, `y` in pixels.
    pub fn frame_part(&self, x: f32, y: f32) -> FramePart {
        let (s, _, _) = canvas(self.packet.width(), self.packet.height());
        match self.hits.test(x, y, self.displayed, self.mask) {
            Some(h) if h.node == WIN_MAX => FramePart::Maximize,
            Some(_) => FramePart::Page,
            None if y < SUB_H * s => FramePart::Caption,
            None => FramePart::Page,
        }
    }

    /// The window's own buttons and the line along its edge. Painted over everything.
    pub(crate) fn frame(&mut self, p: &mut Painter, fw: f32, fh: f32) {
        if !self.maximized {
            // One thin line round the window's own corners.
            p.border(Rect::new(0., 0., fw, fh), LINE, 1., 8., None);
        }
        let left = fw - WIN_ROOM + 4.;
        for (i, id) in [WIN_MIN, WIN_MAX, WIN_CLOSE].into_iter().enumerate() {
            let r = Rect::new(left + i as f32 * WIN_W, (SUB_H - WIN_H) * 0.5, WIN_W - 4., WIN_H);
            let h = ease(self.hover_t(id));
            let down = self.press_t(id);
            let c = if id == WIN_CLOSE { BAD } else { ACCENT };
            let up = Rect::new(r.x, r.y - h * (1. - down) + down, r.w, r.h);
            // Only the sign, until the pointer comes.
            if h > 0.01 {
                halo(p, up, 10., c.alpha(0.22 * h), 8. * h);
                p.rect(up, c.alpha(if id == WIN_CLOSE { 0.80 } else { 0.18 } * h), 10.);
            }
            if down > 0.01 {
                p.rect(up, SHADE.alpha(0.35 * down), 10.);
            }
            let ink = if h > 0.5 { TEXT } else { TEXT_DIM };
            let (cx, cy) = (up.x + up.w * 0.5, up.y + up.h * 0.5);
            match id {
                WIN_MIN => p.segment([cx - 5., cy], [cx + 5., cy], 1.5, ink),
                WIN_MAX if self.maximized => {
                    p.border_free(Rect::new(cx - 5.75, cy - 2.75, 8.5, 8.5), ink, 1.5, 2.);
                    let back = [
                        [cx - 2., cy - 5.], [cx + 4., cy - 5.], [cx + 5., cy - 4.], [cx + 5., cy + 2.],
                    ];
                    lines(p, &back, 1.5, ink);
                }
                WIN_MAX => p.border_free(Rect::new(cx - 5.5, cy - 5.5, 11., 11.), ink, 1.5, 2.5),
                _ => {
                    p.segment([cx - 5., cy - 5.], [cx + 5., cy + 5.], 1.5, ink);
                    p.segment([cx + 5., cy - 5.], [cx - 5., cy + 5.], 1.5, ink);
                }
            }
            p.hit(id, Part::Label, r);
        }
    }

    /// A press on one of the window's buttons, on any screen.
    pub(crate) fn frame_input(&mut self, input: &Input) -> Option<Action> {
        let (Input::Move(x, y) | Input::Down(x, y) | Input::Up(x, y)) = *input else {
            return None;
        };
        let over = self
            .hits
            .test(x, y, self.displayed, self.mask)
            .map(|h| h.node)
            .filter(|n| (WIN_MIN..=WIN_CLOSE).contains(n));
        let held = self.down.map(|d| d.0).filter(|n| (WIN_MIN..=WIN_CLOSE).contains(n));
        // A drag or press that began elsewhere stays with what it began on.
        let foreign = self.slider_drag.is_some() || (self.down.is_some() && held.is_none());
        if foreign || (over.is_none() && held.is_none()) {
            return None;
        }
        self.mode = InputMode::Pointer;
        self.hover = over;
        self.pointer = Some((x, y));
        match input {
            Input::Down(..) => self.down = over.map(|id| (id, Part::Label)),
            Input::Up(..) => {
                self.down = None;
                if held.is_some() && held == over {
                    return Some(match over {
                        Some(WIN_MIN) => Action::Hide,
                        Some(WIN_MAX) => Action::Maximize,
                        _ => Action::Quit,
                    });
                }
            }
            _ => {}
        }
        Some(Action::None)
    }

    /// The logo and the main tabs, on a panel standing at the left edge.
    pub(crate) fn sidebar(&mut self, p: &mut Painter, fh: f32) {
        p.rect(Rect::new(0., 0., PANEL_W, fh), SURFACE, 0.);
        p.rect(Rect::new(PANEL_W - 1., 0., 1., fh), LINE.alpha(0.6), 0.);
        // The logo in its own light.
        p.logo(Rect::new(PANEL_PAD, 22., COLUMN_W - 20., 88.), 1.);

        let live = !matches!(self.page, Page::Setup(_) | Page::Launching | Page::Crash);
        let current = self.page.tab();
        let rect = |i: usize| Rect::new(PANEL_PAD, 132. + i as f32 * 50., COLUMN_W, 44.);
        let slide = current.map(|c| self.spring(0x4700_0001, rect(c).y, rect(c).y, SPRING_SNAP));
        if let Some(y) = slide {
            let r = Rect::new(rect(0).x, y, rect(0).w, 44.);
            p.rect(r, SURFACE_HI, 11.);
            p.gradient(Rect::new(r.x, y + 12., 3., 20.), GRAD, 180., 1.5);
        }
        for (i, t) in MAIN_TABS.iter().enumerate() {
            let id = NAV + i as u32;
            let r = rect(i);
            let on = current == Some(i) && slide.is_some_and(|y| (y - r.y).abs() < r.h * 0.5);
            let h = if live { ease(self.hover_t(id)) } else { 0. };
            let down = self.press_t(id);
            let at = Rect::new(r.x, r.y + down * 1.5, r.w, r.h);
            if !on && h > 0.01 {
                p.rect(at, SURFACE_HI.alpha(0.6 * h), 11.);
            }
            let c = if on || h > 0.5 { TEXT } else { TEXT_DIM };
            let cy = at.y + at.h * 0.5;
            nav_icon(p, i, at.x + COLUMN_INSET, cy - 9., if on { ACCENT } else { c });
            p.text_left_mid(t, at.x + COLUMN_INSET + 30., cy, bold(14.), c, false);
            if live {
                p.hit(id, Part::Tab, r);
                self.ring(p, id, r);
            }
        }

        // The graphics card, quietly, over the version.
        let vr = version_rect(fh);
        let (tx, room) = (vr.x + COLUMN_INSET, vr.w - 2. * COLUMN_INSET);
        if let Some(gpu) = self.hw.gpu.clone() {
            let gpu = gpu.replace("NVIDIA GeForce ", "").replace("AMD Radeon ", "Radeon ");
            let gpu = clip_text(p, &gpu, room, tok(Size::Small));
            // One line stands where the second would, next to the button.
            let memory = self.hw.dedicated_mib;
            let cy = vr.y - 20. - if memory.is_some() { 18. } else { 0. };
            p.text_left_mid(&gpu, tx, cy, tok(Size::Small), TEXT_DIM, false);
            if let Some(m) = memory {
                let vram = format!("{:.0} GB memory", m as f64 / 1024.);
                p.text_left_mid(&vram, tx, vr.y - 20., tok(Size::Small), TEXT_MUTE, false);
            }
        }
        self.version_button(p, vr);
    }

    /// The version, with the updates menu behind it.
    fn version_button(&mut self, p: &mut Painter, r: Rect) {
        let live = !matches!(self.page, Page::Setup(_));
        let at = self.btn_body(p, if live { VERSION_BTN } else { 0 }, r, Tone::Ghost);
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        let (tx, cy) = (at.x + COLUMN_INSET, at.y + at.h * 0.5);
        let room = at.w - 2. * COLUMN_INSET;
        let version = clip_text(p, &version, room - 16., bold(14.));
        p.text_left_mid(&version, tx, cy - 9., bold(14.), TEXT, false);
        let (line, ink) = if self.update.is_some() {
            ("Update available", AMBER)
        } else if self.update_job.is_some() || self.releases_job.is_some() {
            ("Checking…", TEXT_MUTE)
        } else {
            ("Updates & news", TEXT_MUTE)
        };
        let line = clip_text(p, line, room, tok(Size::Small));
        p.text_left_mid(&line, tx, cy + 9.5, tok(Size::Small), ink, false);
        chevron(p, at.right() - COLUMN_INSET - 4., cy - 9., 4., Dir::Up, 1.6, TEXT_DIM);
    }

    /// Sub tabs and search. `fw` is the full window width in canvas units.
    pub(crate) fn top_bar(&mut self, p: &mut Painter, x: f32, fw: f32) {
        let live = !matches!(self.page, Page::Setup(_) | Page::Launching | Page::Crash);
        // Sub tabs in a hollow, the open one raised out of it.
        let tabs = self.sub_tabs();
        let sel = self.sub_selected();
        let mid = SUB_H * 0.5;
        // The first name starts exactly where the page under it does.
        let mut at = x + 48. - 13.;
        let mut rects = Vec::with_capacity(tabs.len());
        for t in tabs {
            let w = p.measure(t, bold(14.), false) + 26.;
            rects.push(Rect::new(at, mid - 15., w, 30.));
            at += w + 2.;
        }
        if tabs.len() > 1 {
            if let Some(r) = sel.and_then(|i| rects.get(i)).copied() {
                let ux = self.spring(0x4700_0003, r.x, r.x, SPRING_SNAP);
                let uw = self.spring(0x4700_0004, r.w, r.w, SPRING_SNAP);
                p.rect(Rect::new(ux + 13., r.bottom() + 2., uw - 26., 2.), ACCENT, 1.);
            }
        }
        for (i, t) in tabs.iter().enumerate() {
            let r = rects[i];
            let id = SUB_NAV + i as u32;
            let on = sel == Some(i);
            let h = if live { ease(self.hover_t(id)) } else { 0. };
            if tabs.len() == 1 {
                p.text_left_mid(t, x + 48., mid, bold(20.), TEXT, false);
            } else {
                if !on && h > 0.01 {
                    p.rect(r, SURFACE_HI.alpha(0.8 * h), 9.);
                }
                let c = if on || h > 0.5 { TEXT } else { TEXT_DIM };
                p.text_mid(t, r.x + r.w * 0.5, mid, bold(14.), c);
            }
            if live {
                p.hit(id, Part::Tab, r);
                self.ring(p, id, r);
            }
        }
        // Everything right of the tabs ends before the window's own buttons.
        let right = (x + 1232.).min(fw - WIN_ROOM - 8.);
        let back = match self.page {
            Page::Shader | Page::Snapshots => Some("‹ Back to Tools"),
            Page::Performance => Some("‹ Back to Logs"),
            Page::Controls => Some("‹ Keyboard & mouse"),
            Page::Changelog => Some("‹ Back"),
            _ => None,
        };
        if let Some(label) = back.filter(|_| live) {
            self.btn(p, BACK, Rect::new(right - 180., mid - 17., 180., 34.), label, Tone::Ghost);
        } else if live && self.page.tab() == Some(1) {
            self.search_box(p, Rect::new(right - 214., mid - 17., 214., 34.));
        }
    }

    fn search_box(&mut self, p: &mut Painter, r: Rect) {
        let h = ease(self.hover_t(SEARCH));
        let open = self.search.is_some();
        well(p, r, 11.);
        if open || h > 0.01 {
            let a = if open { 1. } else { h };
            halo(p, r, 11., ACCENT.alpha(0.32 * a), 9.);
            p.border(r, ACCENT.alpha(0.9 * a), 1., 11., None);
        }
        // A small magnifier: a ring and a handle.
        let cy = r.y + r.h * 0.5;
        p.border_free(Rect::new(r.x + 12., cy - 6.5, 10.5, 10.5), TEXT_DIM, 1.5, 5.25);
        p.segment([r.x + 21.4, cy + 2.9], [r.x + 25., cy + 6.5], 1.6, TEXT_DIM);
        let (s, c) = match &self.search {
            Some(q) if !q.is_empty() => (format!("{q}|"), TEXT),
            Some(_) => ("Type to search…".to_string(), TEXT_MUTE),
            None => ("Find a setting".to_string(), TEXT_MUTE),
        };
        let s = clip_text(p, &s, r.w - 46., bold(14.));
        p.text_left_mid(&s, r.x + 34., cy, bold(14.), c, false);
        p.hit(SEARCH, Part::Button, r);
        self.ring(p, SEARCH, r);
    }

    /// Settings rows whose title or help matches the search, best (title) matches first.
    pub(crate) fn found(&self) -> Vec<usize> {
        let Some(q) = self.search.as_deref().map(str::trim).filter(|q| !q.is_empty()) else {
            return vec![];
        };
        let q = q.to_ascii_lowercase();
        let mut out: Vec<(u8, usize)> = ROWS
            .iter()
            .enumerate()
            .filter(|(i, _)| self.visible(*i) || self.on_key_page(*i))
            .filter_map(|(i, r)| {
                if rows::title(*r).to_ascii_lowercase().contains(&q) || r.title.to_ascii_lowercase().contains(&q) {
                    Some((0, i))
                } else if r.help.to_ascii_lowercase().contains(&q) || rows::hint(*r).to_ascii_lowercase().contains(&q) || r.key.contains(&q) {
                    Some((1, i))
                } else {
                    None
                }
            })
            .collect();
        out.sort();
        out.into_iter().map(|(_, i)| i).take(8).collect()
    }
    /// The mouse settings TrueKeys has are on the keyboard page instead of in a list.
    fn on_key_page(&self, i: usize) -> bool {
        self.hk.own_mouse && matches!(ROWS[i].key, "mouse_sens" | "ads_sens" | "mouse_invert_y")
    }
    pub(crate) fn jump_to_found(&mut self, n: usize) {
        let Some(&i) = self.found().get(n) else {
            return;
        };
        if self.on_key_page(i) {
            self.goto(Page::Hotkeys);
            self.focus = hotkeys::HK_MOUSE;
            return;
        }
        self.goto(rows::place(i).0);
        self.focus = ROW + i as u32;
        self.reveal = true;
    }

    /// The dock at the bottom: status, PLAY with its menu.
    pub(crate) fn bottom_bar(&mut self, p: &mut Painter, x: f32, fw: f32, fh: f32) {
        // At the window's lower edge, also when it is taller than the pages are.
        let top = BOTTOM_TOP.max(fh - DOCK_H);
        let live = !matches!(self.page, Page::Setup(_));
        let mid = (top + fh) * 0.5;
        p.rect(Rect::new(PANEL_W, top, fw - PANEL_W, fh - top), SURFACE, 0.);
        p.rect(Rect::new(PANEL_W, top, fw - PANEL_W, 1.), LINE.alpha(0.6), 0.);

        // PLAY and its menu, bottom right, ending where the pages do.
        let caret = Rect::new(fw - 24. - 50., mid - 26., 50., 52.);
        let play = Rect::new(caret.x - 6. - 208., mid - 26., 208., 52.);

        // Status on the left, on the pages' own edge: two lines, or three with a progress bar.
        let sx = x + 48.;
        let (title, detail, tone) = self.status_line();
        let preload = self.preload_progress();
        let bar = if let Some(t) = &self.task {
            let fraction = if t.label == "Preparing native shaders" {
                launch::native_progress(&self.home()).map(|p| p.done as f32 / p.total as f32)
            } else {
                None
            };
            Some(fraction.unwrap_or(-1.))
        } else if self.background.active && preload.is_none() {
            self.background.progress.map(|(done, total)| done as f32 / total as f32)
        } else {
            preload.map(|f| f.unwrap_or(-1.))
        };
        let (y1, y2) = if bar.is_some() { (mid - 17., mid + 3.) } else { (mid - 10., mid + 10.5) };
        let light = if tone == TEXT { OK } else { tone };
        p.rect_free(Rect::new(sx, y1 - 4., 8., 8.), light, 4.);
        p.text_left_mid(&title, sx + 20., y1, bold(15.), tone, false);
        let room = (play.x - 150. - sx - 20.).min(720.);
        let d = clip_text(p, &detail, room, tok(Size::Small));
        p.text_left_mid(&d, sx + 20., y2, tok(Size::Small), TEXT_DIM, false);
        if let Some(t) = bar {
            self.progress(p, Rect::new(sx + 20., mid + 17., 320., 5.), t);
        }

        let running = self.launch.is_some();
        if live && self.background.active && preload.is_none() && self.task.is_none() && !self.background.stopping {
            self.btn(p, BACKGROUND_STOP, Rect::new(play.x - 128., mid - 20., 114., 40.), "Stop", Tone::Danger);
        }
        if live && preload.is_some() {
            self.btn(p, PRELOAD_STOP, Rect::new(play.x - 128., mid - 20., 114., 40.), "Cancel", Tone::Danger);
        }
        if live {
            let label = if running { "RUNNING" } else { "PLAY" };
            // A wide light behind it: the one thing on every page that is meant to be found.
            let at = self.btn_body(p, PLAY, play, Tone::Primary);
            let token = bold(20.);
            let (cx, cy) = (at.x + at.w * 0.5, at.y + at.h * 0.5);
            // Dark letters on a bright face look thinner than they are.
            p.heavy = true;
            if running {
                p.text_mid(label, cx, cy, token, ON_ACCENT);
            } else {
                // The triangle and the word are centred together.
                let (tri, gap) = (14., 11.);
                let left = cx - (tri + gap + p.measure(label, token, false)) * 0.5;
                p.shape(Rect::new(left, cy - 8., tri, 16.), Shape::TriangleRight, ON_ACCENT);
                p.text_left_mid(label, left + tri + gap, cy, token, ON_ACCENT, false);
            }
            p.heavy = false;
            let at = self.btn_body(p, PLAY_CARET, caret, Tone::Primary);
            let up = self.menu != Some(PLAY_CARET);
            let dir = if up { Dir::Up } else { Dir::Down };
            chevron(p, at.x + at.w * 0.5, at.y + at.h * 0.5, 6., dir, 2.2, ON_ACCENT);
        }

        // Menus go last so they sit on top.
        let vr = version_rect(fh);
        match self.menu {
            Some(VERSION_BTN) => {
                let items = ["Check for updates", "Changelog", "Downgrade…"];
                let hints = ["Asks GitHub now", "What each version changed", "Install an earlier version"];
                self.menu_hints(p, VMENU, vr, &items, &hints);
            }
            Some(PLAY_CARET) => {
                let anchor = Rect::new(play.x - 60., play.y, caret.right() - play.x + 60., play.h);
                self.menu_hints(p, PMENU, anchor, &PLAY_MENU.map(|m| m.0), &PLAY_MENU.map(|m| m.1));
            }
            Some(DOWNGRADE) => self.downgrade_menu(p, vr),
            _ => {}
        }
    }

    /// The search results under the search box (SETTINGS only).
    pub(crate) fn search_results(&mut self, p: &mut Painter, x: f32, fw: f32) {
        if self.search.as_deref().is_none_or(|q| q.trim().is_empty()) {
            return;
        }
        let found = self.found();
        let right = (x + 1232.).min(fw - WIN_ROOM - 8.);
        let anchor = Rect::new(right - 380., SUB_H * 0.5 - 17., 380., 34.);
        if found.is_empty() {
            self.menu(p, FOUND, anchor, &["No matching setting"]);
            return;
        }
        let names: Vec<String> = found
            .iter()
            .map(|&i| {
                let page = SETTINGS_TABS[rows::place(i).0.settings_tab().unwrap_or(0)];
                format!("{}  ·  {page}", rows::title(ROWS[i]))
            })
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        self.menu(p, FOUND, anchor, &refs);
    }

    fn status_line(&mut self) -> (String, String, Rgba) {
        if let Some(t) = &self.task {
            if t.label == "Preparing native shaders" && let Some(p) = launch::native_progress(&self.home()) {
                return (format!("{}  {}%", t.label, p.done.saturating_mul(100) / p.total), p.message, TEXT);
            }
            return (format!("{}…", t.label), "Please wait".into(), TEXT);
        }
        if self.launch.is_some() {
            return ("Game running".into(), "Close the game to change settings".into(), OK);
        }
        if let Some(line) = self.preload_status() {
            return line;
        }
        if self.background.active {
            let detail = if self.background.stopping {
                "Finished work is kept."
            } else {
                "Play or close the launcher to stop. Finished work is kept."
            };
            return (self.background.title(), detail.into(), TEXT);
        }
        if let Some(reason) = &self.banner {
            return ("Not ready".into(), reason.clone(), WARN);
        }
        if self.game.is_none() {
            return ("Choose your game".into(), "Press PLAY to pick the game folder".into(), WARN);
        }
        let mut parts = vec![self.subtitle()];
        parts.extend(self.spec_chips());
        let res = self.cfg.display.resolution.replace('x', "×");
        if !res.is_empty() && res != "match_monitor" {
            parts.push(res);
        }
        ("Ready to explore Leonida".into(), parts.join(", "), TEXT)
    }

    // ---- Downgrade ----

    pub(crate) fn start_releases(&mut self) {
        self.menu = Some(DOWNGRADE);
        if self.releases_job.is_some() {
            return;
        }
        self.releases = None;
        let http = self.http.clone();
        let feed = match self.feed() {
            f if update_feed::github_repo(&f).is_some() => f,
            _ => DEFAULT_FEED.to_string(),
        };
        if let Ok(job) = std::thread::Builder::new()
            .spawn(move || update_feed::all_releases(&feed, &*http))
        {
            self.releases_job = Some(job);
        }
    }
    pub(crate) fn poll_releases(&mut self) -> bool {
        if !self.releases_job.as_ref().is_some_and(|j| j.is_finished()) {
            return false;
        }
        let job = self.releases_job.take().unwrap();
        match job.join().map_err(|_| anyhow::anyhow!("Release list stopped")).and_then(|r| r) {
            Ok(list) => self.releases = Some(list),
            Err(e) => {
                self.releases = Some(vec![]);
                self.toast(format!("Could not list releases · {e:#}"), None);
            }
        }
        true
    }
    fn older_releases(&self) -> Vec<(update_feed::FeedEntry, bool)> {
        let current = update_feed::parse_version(env!("CARGO_PKG_VERSION"));
        let test_builds = self.cfg.ui.test_builds;
        self.releases
            .iter()
            .flatten()
            .filter(|(e, pre)| test_builds || !(*pre || e.version.contains("-TEST")))
            .filter(|(e, _)| update_feed::parse_version(&e.version) != current)
            .take(10)
            .cloned()
            .collect()
    }
    fn downgrade_menu(&mut self, p: &mut Painter, anchor: Rect) {
        let anchor = Rect::new(anchor.x, anchor.y, 300., anchor.h);
        if self.releases.is_none() {
            self.menu(p, FOUND + 9, anchor, &["Loading releases…"]);
            return;
        }
        let list = self.older_releases();
        if list.is_empty() {
            self.menu(p, FOUND + 9, anchor, &["No other releases found"]);
            return;
        }
        let names: Vec<String> = list
            .iter()
            .map(|(e, pre)| format!("Install v{}{}", e.version, if *pre { "  ·  TEST" } else { "" }))
            .collect();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        self.menu(p, DOWNGRADE, anchor, &refs);
    }
    /// Install an older (or other) release with the normal, hash-checked update path.
    pub(crate) fn downgrade(&mut self, n: usize) -> Result<()> {
        let list = self.older_releases();
        let Some((e, _)) = list.get(n) else {
            return Ok(());
        };
        let feed = match self.feed() {
            f if update_feed::github_repo(&f).is_some() => f,
            _ => DEFAULT_FEED.to_string(),
        };
        self.update = Some(updater::ReleaseInfo {
            tag: format!("v{}", e.version),
            version: e.version.clone(),
            notes: e.notes.clone(),
            asset_name: Some(if update_feed::is_setup(&e.url, &e.version) {
                format!("Huatweni-Launcher-Setup-{}.exe", e.version)
            } else {
                format!("Huatweni-Launcher-{}.zip", e.version)
            }),
            asset_url: Some(update_feed::resolve(&feed, &e.url)),
            asset_sha256: Some(e.sha256.clone()),
        });
        self.menu = None;
        self.start_update_apply()
    }
}
