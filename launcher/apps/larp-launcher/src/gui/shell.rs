//! The window's frame: the window buttons and the glow along its edge, the logo and main tabs on
//! a panel down the left side, the sub tabs and setting search along the top, and the dock at the
//! bottom (status, PLAY with its menu).
use super::kit::*;
use super::paint::{AMBER, GRAD, canvas};
use super::*;

pub(crate) const SIDEBAR_W: f32 = 176.;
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

/// The five main tabs' pictures, 18 x 18, drawn from simple shapes.
fn nav_icon(p: &mut Painter, i: usize, x: f32, y: f32, c: Rgba) {
    match i {
        0 => {
            p.shape(Rect::new(x, y, 18., 9.), Shape::TriangleUp, c);
            p.rect_corners(Rect::new(x + 3., y + 9., 12., 8.), c, [0., 0., 2., 2.]);
        }
        1 => {
            for (n, k) in [5., 11., 3.].into_iter().enumerate() {
                let ly = y + 3. + n as f32 * 6.;
                p.rect(Rect::new(x, ly, 18., 1.8), c, 0.9);
                p.rect(Rect::new(x + k, ly - 2., 5., 5.8), c, 2.);
            }
        }
        2 => {
            for (dx, dy) in [(0., 0.), (10., 0.), (0., 10.)] {
                p.rect(Rect::new(x + dx, y + dy, 8., 8.), c, 2.);
            }
            p.border(Rect::new(x + 10., y + 10., 8., 8.), c, 1.6, 2., None);
        }
        3 => {
            p.border(Rect::new(x + 1., y + 1., 16., 16.), c, 1.8, 3., None);
            p.rect(Rect::new(x + 5., y + 1., 8., 6.), c, 1.);
            p.rect(Rect::new(x + 4.5, y + 10.5, 9., 6.), c, 1.);
        }
        _ => {
            p.border(Rect::new(x + 3., y + 3., 12., 12.), c, 1.8, 2.5, None);
            p.rect(Rect::new(x + 7., y + 7., 4., 4.), c, 1.);
            for k in [5.6, 10.8] {
                p.rect(Rect::new(x + k, y, 1.6, 3.), c, 0.);
                p.rect(Rect::new(x + k, y + 15., 1.6, 3.), c, 0.);
                p.rect(Rect::new(x, y + k, 3., 1.6), c, 0.);
                p.rect(Rect::new(x + 15., y + k, 3., 1.6), c, 0.);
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

    /// The window's own buttons and the light along its edge. Painted over everything.
    pub(crate) fn frame(&mut self, p: &mut Painter, fw: f32, fh: f32) {
        if !self.maximized {
            // Light from the edge inwards, and a bright line round the window's own corners.
            for (i, a) in [0.07, 0.045, 0.028, 0.016, 0.008, 0.004].into_iter().enumerate() {
                let d = 1.5 + i as f32 * 1.5;
                p.border(Rect::new(d, d, fw - 2. * d, fh - 2. * d), ACCENT.alpha(a), 1.5, (9. - d).max(0.), None);
            }
            p.border(Rect::new(0., 0., fw, fh), ACCENT.alpha(0.55), 1.5, 8., None);
        }
        let left = fw - WIN_ROOM + 4.;
        for (i, id) in [WIN_MIN, WIN_MAX, WIN_CLOSE].into_iter().enumerate() {
            let r = Rect::new(left + i as f32 * WIN_W, 6., WIN_W - 4., WIN_H);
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
                WIN_MIN => p.rect(Rect::new(cx - 5.5, cy + 3., 11., 1.6), ink, 0.8),
                WIN_MAX if self.maximized => {
                    p.border(Rect::new(cx - 2.5, cy - 5.5, 8., 8.), ink, 1.4, 2., None);
                    p.rect(Rect::new(cx - 5.5, cy - 2.5, 8., 8.), BG, 2.);
                    p.border(Rect::new(cx - 5.5, cy - 2.5, 8., 8.), ink, 1.4, 2., None);
                }
                WIN_MAX => p.border(Rect::new(cx - 5.5, cy - 5.5, 11., 11.), ink, 1.5, 2.5, None),
                _ => {
                    p.segment([cx - 5., cy - 5.], [cx + 5., cy + 5.], 1.6, ink);
                    p.segment([cx + 5., cy - 5.], [cx - 5., cy + 5.], 1.6, ink);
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
        let panel = Rect::new(12., 12., SIDEBAR_W - 16., fh - 24.);
        p.rect(Rect::new(0., 0., SIDEBAR_W - 4., fh), SURFACE, 0.);
        p.rect(Rect::new(SIDEBAR_W - 5., 0., 1., fh), LINE.alpha(0.6), 0.);
        // The logo in its own light.
        p.logo(Rect::new(panel.x + 18., 22., panel.w - 36., 88.), 1.);

        let live = !matches!(self.page, Page::Setup(_) | Page::Launching | Page::Crash);
        let current = self.page.tab();
        let rect = |i: usize| Rect::new(panel.x + 10., 132. + i as f32 * 52., panel.w - 20., 44.);
        let slide = current.map(|c| self.spring(0x4700_0001, rect(c).y, rect(c).y, SPRING_SNAP));
        if let Some(y) = slide {
            let r = Rect::new(rect(0).x, y, rect(0).w, 44.);
            p.rect(r, SURFACE_HI, 11.);
            p.gradient(Rect::new(r.x, y + 10., 4., 24.), GRAD, 180., 2.);
        }
        for (i, t) in MAIN_TABS.iter().enumerate() {
            let id = NAV + i as u32;
            let r = rect(i);
            let on = current == Some(i) && slide.is_some_and(|y| (y - r.y).abs() < r.h * 0.5);
            let h = if live { ease(self.hover_t(id)) } else { 0. };
            let down = self.press_t(id);
            // Under the pointer a tab comes forward and moves a little to the right.
            let at = Rect::new(r.x + if on { 0. } else { 3. * h }, r.y + down * 1.5, r.w, r.h);
            if !on && h > 0.01 {
                p.rect(at, SURFACE_HI.alpha(0.6 * h), 11.);
            }
            let c = if on || h > 0.5 { TEXT } else { TEXT_DIM };
            nav_icon(p, i, at.x + 14., at.y + 13., if on { ACCENT } else { c });
            p.text(t, at.x + 42., at.y + 27., bold(14.), c, false);
            if live {
                p.hit(id, Part::Tab, r);
                self.ring(p, id, r);
            }
        }

        // The graphics card, quietly, over the version.
        let vr = Rect::new(panel.x + 10., panel.bottom() - 58., panel.w - 20., 48.);
        if let Some(gpu) = self.hw.gpu.clone() {
            let gpu = gpu.replace("NVIDIA GeForce ", "").replace("AMD Radeon ", "Radeon ");
            let gpu = clip_text(p, &gpu, vr.w - 8., tok(Size::Small));
            p.text(&gpu, vr.x + 6., vr.y - 30., tok(Size::Small), TEXT_DIM, false);
            if let Some(m) = self.hw.dedicated_mib {
                let vram = format!("{:.0} GB video memory", m as f64 / 1024.);
                p.text(&vram, vr.x + 6., vr.y - 13., tok(Size::Small), TEXT_MUTE, false);
            }
        }
        self.version_button(p, vr);
    }

    /// The version, with the updates menu behind it.
    fn version_button(&mut self, p: &mut Painter, r: Rect) {
        let live = !matches!(self.page, Page::Setup(_));
        let at = self.btn_body(p, if live { VERSION_BTN } else { 0 }, r, Tone::Ghost);
        let version = format!("v{}", env!("CARGO_PKG_VERSION"));
        let version = clip_text(p, &version, at.w - 36., bold(14.));
        p.text(&version, at.x + 12., at.y + 20., bold(14.), TEXT, true);
        let (line, ink) = if self.update.is_some() {
            ("Update available", AMBER)
        } else if self.update_job.is_some() || self.releases_job.is_some() {
            ("Checking…", TEXT_MUTE)
        } else {
            ("Updates & news", TEXT_MUTE)
        };
        p.text(line, at.x + 12., at.y + 37., tok(Size::Small), ink, false);
        p.shape(Rect::new(at.right() - 19., at.y + 13., 9., 6.), Shape::TriangleUp, TEXT_DIM);
    }

    /// Sub tabs and search. `fw` is the full window width in canvas units.
    pub(crate) fn top_bar(&mut self, p: &mut Painter, x: f32, fw: f32) {
        let live = !matches!(self.page, Page::Setup(_) | Page::Launching | Page::Crash);
        // Sub tabs in a hollow, the open one raised out of it.
        let tabs = self.sub_tabs();
        let sel = self.sub_selected();
        let y = 6.;
        let mut at = x + 48. + 4.;
        let mut rects = Vec::with_capacity(tabs.len());
        for t in tabs {
            let w = p.measure(t, bold(13.5), false) + 26.;
            rects.push(Rect::new(at, y + 4., w, 30.));
            at += w + 2.;
        }
        if tabs.len() > 1 {
            if let Some(r) = sel.and_then(|i| rects.get(i)).copied() {
                let ux = self.spring(0x4700_0003, r.x, r.x, SPRING_SNAP);
                let uw = self.spring(0x4700_0004, r.w, r.w, SPRING_SNAP);
                p.rect(Rect::new(ux + 12., r.bottom() + 2., uw - 24., 2.5), ACCENT, 1.25);
            }
        }
        for (i, t) in tabs.iter().enumerate() {
            let r = rects[i];
            let id = SUB_NAV + i as u32;
            let on = sel == Some(i);
            let h = if live { ease(self.hover_t(id)) } else { 0. };
            if tabs.len() == 1 {
                p.text(t, x + 48., y + 26., bold(19.), TEXT, false);
            } else {
                if !on && h > 0.01 {
                    p.rect(r, SURFACE_HI.alpha(0.8 * h), 9.);
                }
                let c = if on || h > 0.5 { TEXT } else { TEXT_DIM };
                p.text_center(t, r.x + r.w * 0.5, r.y + 19.5, bold(13.5), c);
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
            self.btn(p, BACK, Rect::new(right - 180., y + 2., 180., 34.), label, Tone::Ghost);
        } else if live && self.page.tab() == Some(1) {
            self.search_box(p, Rect::new(right - 214., y + 2., 214., 34.));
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
        p.border(Rect::new(r.x + 12., r.y + 10., 11., 11.), TEXT_DIM, 1.5, 6., None);
        p.segment([r.x + 21., r.y + 19.], [r.x + 26., r.y + 24.], 1.6, TEXT_DIM);
        let (s, c) = match &self.search {
            Some(q) if !q.is_empty() => (format!("{q}|"), TEXT),
            Some(_) => ("Type to search…".to_string(), TEXT_MUTE),
            None => ("Find a setting".to_string(), TEXT_MUTE),
        };
        let s = clip_text(p, &s, r.w - 46., bold(13.5));
        p.text(&s, r.x + 34., r.y + 22., bold(13.5), c, false);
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
        let top = BOTTOM_TOP.max(fh - 72.);
        let live = !matches!(self.page, Page::Setup(_));
        let dock = Rect::new(SIDEBAR_W + 8., top, fw - SIDEBAR_W - 20., fh - top - 12.);
        p.rect(Rect::new(SIDEBAR_W - 4., top, fw, fh - top), SURFACE, 0.);
        p.rect(Rect::new(SIDEBAR_W - 4., top, fw, 1.), LINE.alpha(0.6), 0.);

        // Status in the middle.
        let sx = (x + 48.).max(dock.x + 20.);
        let (title, detail, tone) = self.status_line();
        let mid = dock.y + dock.h * 0.5;
        let light = if tone == TEXT { OK } else { tone };
        p.rect(Rect::new(sx + 1., mid - 13., 8., 8.), light, 4.);
        p.text(&title, sx + 20., mid - 4., bold(15.), tone, false);
        let d = clip_text(p, &detail, 560., tok(Size::Small));
        p.text(&d, sx + 20., mid + 15., tok(Size::Small), TEXT_DIM, false);
        let preload = self.preload_progress();
        if let Some(t) = &self.task {
            let fraction = if t.label == "Preparing native shaders" {
                launch::native_progress(&self.home()).map(|p| p.done as f32 / p.total as f32)
            } else {
                None
            };
            self.progress(p, Rect::new(sx + 20., mid + 22., 320., 5.), fraction.unwrap_or(-1.));
        } else if let Some(f) = preload {
            self.progress(p, Rect::new(sx + 20., mid + 22., 320., 5.), f.unwrap_or(-1.));
        }

        // PLAY and its menu, bottom right, standing out of the dock.
        let caret = Rect::new(dock.right() - 62., mid - 27., 50., 52.);
        let play = Rect::new(caret.x - 6. - 208., mid - 27., 208., 52.);
        let running = self.launch.is_some();
        if live && preload.is_some() {
            self.btn(p, PRELOAD_STOP, Rect::new(play.x - 128., mid - 21., 114., 40.), "Cancel", Tone::Danger);
        }
        if live {
            let label = if running { "RUNNING" } else { "PLAY" };
            // A wide light behind it: the one thing on every page that is meant to be found.
            let at = self.btn_body(p, PLAY, play, Tone::Primary);
            let token = bold(22.);
            let tw = p.measure(label, token, false);
            let cx = at.x + at.w * 0.5 + if running { 0. } else { 13. };
            p.heavy = true;
            p.text(label, cx - tw * 0.5, at.y + at.h * 0.5 + 8., token, ON_ACCENT, false);
            p.heavy = false;
            if !running {
                p.shape(
                    Rect::new(cx - tw * 0.5 - 27., at.y + at.h * 0.5 - 8.5, 15., 17.),
                    Shape::TriangleRight,
                    ON_ACCENT,
                );
            }
            let at = self.btn_body(p, PLAY_CARET, caret, Tone::Primary);
            let up = self.menu != Some(PLAY_CARET);
            p.shape(
                Rect::new(at.x + at.w * 0.5 - 7., at.y + at.h * 0.5 - 4., 14., 8.),
                if up { Shape::TriangleUp } else { Shape::TriangleDown },
                ON_ACCENT,
            );
        }

        // Menus go last so they sit on top.
        let vr = Rect::new(22., fh - 80., SIDEBAR_W - 36., 48.);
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
        let anchor = Rect::new(right - 380., 9., 380., 34.);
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
