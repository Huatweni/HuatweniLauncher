use super::kit::{Ink, SURFACE, Size, Tone};
use super::*;
use larp_launcher::city_mods::{self, PACKS};
use larp_launcher::mods::{self as catalog, CATALOG, Change, Menu, State};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};

pub(crate) const MODS_TABS: &[&str] = &["Included", "Catalog", "Installed"];
const BASE: u32 = 30000;
const REFRESH: u32 = 30100;
const PREV: u32 = 30101;
const NEXT: u32 = 30102;
const OURS: u32 = 30103;
/// The switches of the two included picture mods.
const PACK: u32 = 30104;
const PAGE: usize = 4;

/// One included mod being prepared from the player's game, beside everything else.
struct Build {
    index: usize,
    stop: Arc<AtomicBool>,
    /// Done in the high half, of how many in the low one.
    at: Arc<AtomicU64>,
    worker: std::thread::JoinHandle<Result<()>>,
}

#[derive(Default)]
pub(crate) struct ModsState {
    build: Option<Build>,
    /// Did not work: not tried again by itself until it is switched on again.
    failed: std::collections::BTreeMap<usize, String>,
    waiting: Option<usize>,
    checked: Option<(Instant, Vec<city_mods::State>)>,
    looked: Option<Instant>,
    worker: Option<std::thread::JoinHandle<Result<String>>>,
    progress: Arc<AtomicU8>,
    active: usize,
    states: Vec<State>,
    vise_menu: bool,
    menu: Menu,
    clash: bool,
    files: Vec<String>,
    page: usize,
    confirm: Option<usize>,
}
impl Drop for ModsState {
    fn drop(&mut self) {
        self.stop_build();
    }
}
impl ModsState {
    /// Ends a preparation at once. The next quiet moment starts it anew.
    pub(crate) fn stop_build(&mut self) {
        if let Some(b) = self.build.take() {
            b.stop.store(true, Ordering::Relaxed);
            let _ = b.worker.join();
        }
        self.looked = Some(Instant::now());
    }
    pub(crate) fn running(&self) -> bool {
        self.worker.is_some()
    }
    fn refresh(&mut self, root: &Path) {
        self.states = CATALOG.iter().map(|m| catalog::state(root, m)).collect();
        self.vise_menu = catalog::vise_menu_present(root);
        self.menu = catalog::menu_state(root);
        self.clash = self.menu == Menu::On && catalog::vise_menu_active(root);
        self.files = catalog::local(root);
        self.page = 0;
        self.confirm = None;
    }
}

impl AppState {
    pub(crate) fn mods_page(&mut self, p: &mut Painter, sub: usize, area: Rect) {
        if self.mods.states.is_empty() {
            self.mods.refresh(&self.root)
        }
        if sub == 0 {
            return self.included_page(p, area);
        }
        let installed = sub == 2;
        let x = area.x;
        let right = x + area.w;
        p.text_left_mid(
            if installed { "Installed mods" } else { "Mod catalog" },
            x,
            area.y + 16.,
            kit::tok(Size::Title),
            kit::ink(Ink::Main),
            false,
        );
        let note = if installed {
            "Only catalog installs can be changed here. Local files stay under your control."
        } else {
            "Third-party code runs on Play. Install only mods you trust. Both scripts require VISE."
        };
        p.text_left_mid(note, x, area.y + 44., kit::tok(Size::Body), kit::ink(Ink::Dim), false);
        self.btn(
            p,
            REFRESH,
            Rect::new(right - 140.0, area.y + 10.0, 140.0, 40.0),
            "Refresh",
            Tone::Secondary,
        );
        let mut rows: Vec<usize> = (0..CATALOG.len())
            .filter(|&i| !installed || self.mods.states[i] != State::Available)
            .collect();
        if installed {
            rows.extend(CATALOG.len()..CATALOG.len() + self.mods.files.len());
        }
        let page = if installed { self.mods.page } else { 0 };
        if rows.is_empty() {
            p.text_left_mid("No mods installed", x, area.y + 122., kit::tok(Size::H), kit::ink(Ink::Mute), false);
        }
        for (j, &i) in rows.iter().skip(page * PAGE).take(PAGE).enumerate() {
            let y = area.y + 84.0 + j as f32 * 120.0;
            let r = Rect::new(x, y, area.w, 106.0);
            let active = self.mods.running() && self.mods.active == i;
            self.card(p, r, active);
            let Some(item) = CATALOG.get(i) else {
                let name = super::paint::fit(p, &self.mods.files[i - CATALOG.len()], area.w - 200.0, 17.0);
                p.text_left_mid(&name, x + 24.0, y + 53., kit::tok(Size::Body), kit::ink(Ink::Main), false);
                p.text_right_mid(
                    "Local file",
                    right - 24.,
                    y + 53.,
                    kit::tok(Size::Small),
                    kit::ink(Ink::Mute),
                    false,
                );
                continue;
            };
            p.text_left_mid(item.name, x + 24.0, y + 35., kit::tok(Size::H), kit::ink(Ink::Main), false);
            if i == 0 && !active && matches!(self.mods.states[i], State::Enabled | State::Disabled) {
                p.text_left_mid(
                    "VISE menu  (F4)",
                    x + 24.0,
                    y + 71.,
                    kit::tok(Size::Body),
                    kit::ink(Ink::Dim),
                    false,
                );
                self.switch(p, BASE + 3, x + 202.0, y + 59.0, self.mods.vise_menu);
            } else {
                p.text_left_mid(item.detail, x + 24.0, y + 71., kit::tok(Size::Body), kit::ink(Ink::Dim), false);
            }
            let id = BASE + 4 * i as u32;
            let action = Rect::new(right - 174.0, y + 32.0, 150.0, 42.0);
            if active {
                let t = self.mods.progress.load(Ordering::Relaxed);
                p.text_left_mid(
                    match t {
                        0..=10 if self.mods.states[i] == State::Available => "Downloading",
                        0..=10 => "Preparing files",
                        11..=55 => "Checking SHA-256",
                        _ => "Applying changes",
                    },
                    right - 282.0,
                    y + 35.,
                    kit::tok(Size::Small),
                    kit::ink(Ink::Accent),
                    false,
                );
                self.progress(
                    p,
                    Rect::new(right - 282.0, y + 62.0, 256.0, 5.0),
                    if t <= 10 { -1.0 } else { t as f32 / 100.0 },
                );
                continue;
            }
            let state = self.mods.states[i];
            match state {
                State::Available => self.btn_on(p, id, action, "Install", Tone::Main, SURFACE),
                State::External => {
                    p.text_right_mid(
                        "Local installation",
                        right - 24.,
                        y + 53.,
                        kit::tok(Size::Body),
                        kit::ink(Ink::Mute),
                        false,
                    );
                }
                State::Enabled | State::Disabled => {
                    let on = state == State::Enabled;
                    let waiting = i != 0 && self.mods.states[0] != State::Enabled;
                    p.text_left_mid(
                        if !on {
                            "Disabled"
                        } else if waiting {
                            "Needs VISE"
                        } else {
                            "Enabled"
                        },
                        right - 366.0,
                        y + 53.,
                        kit::tok(Size::Body),
                        kit::ink(if on && !waiting { Ink::Ok } else { Ink::Dim }),
                        false,
                    );
                    self.switch(p, id + 1, right - 246.0, y + 41.0, on);
                    let confirm = self.mods.confirm == Some(i);
                    self.btn_on(
                        p,
                        id + 2,
                        action,
                        if confirm { "Confirm" } else { "Uninstall" },
                        if confirm {
                            Tone::Danger
                        } else {
                            Tone::Secondary
                        },
                        SURFACE,
                    );
                }
            }
        }
        if rows.len() > PAGE {
            p.text_left_mid(
                &format!("{} / {}", page + 1, rows.len().div_ceil(PAGE)),
                x,
                area.y + 580.,
                kit::tok(Size::Body),
                kit::ink(Ink::Dim),
                false,
            );
            if page > 0 {
                self.btn(
                    p,
                    PREV,
                    Rect::new(right - 280.0, area.y + 560.0, 130.0, 40.0),
                    "Previous",
                    Tone::Ghost,
                );
            }
            if (page + 1) * PAGE < rows.len() {
                self.btn(
                    p,
                    NEXT,
                    Rect::new(right - 140.0, area.y + 560.0, 140.0, 40.0),
                    "Next",
                    Tone::Secondary,
                );
            }
        }
    }
    /// What comes with the launcher: our menu and the two picture mods, each with one switch.
    fn included_page(&mut self, p: &mut Painter, area: Rect) {
        let (x, right) = (area.x, area.x + area.w);
        p.text_left_mid("Included mods", x, area.y + 16., kit::tok(Size::Title), kit::ink(Ink::Main), false);
        p.text_left_mid("On by default. Your game files are never changed.", x, area.y + 44., kit::tok(Size::Body), kit::ink(Ink::Dim), false);
        let mut y = area.y + 84.0;
        let mut row = |s: &mut Self, p: &mut Painter, id: u32, name: &str, detail: &str, on: bool, (note, ink): (String, Ink), done: Option<f32>| {
            s.card(p, Rect::new(x, y, area.w, 106.0), done.is_some());
            p.text_left_mid(name, x + 24.0, y + 35., kit::tok(Size::H), kit::ink(Ink::Main), false);
            if done.is_none() && note.len() > 25 {
                p.text_left_mid(&note, x + 24., y + 71., kit::tok(Size::Body), kit::ink(ink), false);
            } else {
                p.text_left_mid(detail, x + 24.0, y + 71., kit::tok(Size::Body), kit::ink(Ink::Dim), false);
                p.text_right_mid(&note, right - 104., if done.is_some() { y + 43. } else { y + 53. }, kit::tok(Size::Body), kit::ink(ink), false);
            }
            if let Some(t) = done {
                s.progress(p, Rect::new(right - 304.0, y + 64.0, 200.0, 5.0), t);
            }
            s.switch(p, id, right - 80.0, y + 41.0, on);
            y += 120.0;
        };
        if self.mods.menu != Menu::Missing {
            let note = if self.mods.clash { ("VISE menu is also on. Turn one off".to_owned(), Ink::Accent) } else { (String::new(), Ink::Mute) };
            row(self, p, OURS, "Huatweni's Menu", "The mod menu in the game  (F4)", self.mods.menu == Menu::On, note, None);
        }
        // Checking all 123 patch paths every frame is costly on a slow drive.
        if self.mods.checked.as_ref().is_none_or(|(t, _)| t.elapsed().as_secs() >= 2) {
            self.mods.checked = Some((Instant::now(), PACKS.iter().map(|p| city_mods::state(&self.root, p)).collect()));
        }
        for (i, pack) in PACKS.iter().enumerate() {
            let state = self.mods.checked.as_ref().unwrap().1[i];
            let building = self.mods.build.as_ref().filter(|b| b.index == i).map(|b| b.at.load(Ordering::Relaxed));
            let (note, done) = match (building, state) {
                (Some(0), _) => (("Checking the file".to_owned(), Ink::Accent), Some(-1.0)),
                (Some(at), _) => {
                    let (n, of) = (at >> 32, at & 0xFFFF_FFFF);
                    ((format!("Preparing {n} of {of}"), Ink::Accent), Some((n - 1) as f32 / of as f32))
                }
                (_, city_mods::State::WrongSize) => ((format!("Replace incomplete {} in mod-packages", pack.zip), Ink::Accent), None),
                (_, city_mods::State::NoZip) => ((format!("Put {} into the mod-packages folder", pack.zip), Ink::Mute), None),
                (_, city_mods::State::Ready) if self.mods.failed.contains_key(&i) => ((self.mods.failed[&i].clone(), Ink::Accent), None),
                (_, city_mods::State::Ready) if self.mods.waiting == Some(i) => (("Close other launchers. Retrying in a minute".into(), Ink::Accent), None),
                (_, city_mods::State::Ready) if self.game.is_none() => (("Select the game folder first".into(), Ink::Accent), None),
                (_, city_mods::State::On) => (("Installed".into(), Ink::Dim), None),
                (_, city_mods::State::Ready) => (("Waiting to be prepared".to_owned(), Ink::Mute), None),
                _ => ((String::new(), Ink::Mute), None),
            };
            row(self, p, PACK + i as u32, pack.name, pack.detail, state != city_mods::State::Off, note, done);
        }
    }

    /// Starts preparing an included mod once the launcher has nothing else to do.
    fn prepare_mods(&mut self) {
        let quiet = self.mods.looked.is_none_or(|t| t.elapsed().as_secs() >= 3);
        if !quiet || self.mods.build.is_some() || self.launch.is_some() || self.busy() || !self.writable() || !self.cfg.meta.setup_done {
            return;
        }
        self.mods.looked = Some(Instant::now());
        let Some(game) = self.game.clone() else { return };
        let Some(index) = (0..PACKS.len()).find(|i| !self.mods.failed.contains_key(i) && city_mods::state(&self.root, &PACKS[*i]) == city_mods::State::Ready) else { return };
        if larp_launcher::launch::ensure_idle(&self.root).is_err() {
            return;
        }
        let (stop, at) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        let (root, s, a) = (self.root.clone(), stop.clone(), at.clone());
        let worker = std::thread::spawn(move || city_mods::build(&root, index, &game, &s, |n, of| a.store(u64::from(n) << 32 | u64::from(of), Ordering::Relaxed)));
        self.mods.build = Some(Build { index, stop, at, worker });
    }

    pub(crate) fn mods_click(
        &mut self,
        id: u32,
        _dir: i32,
        _fraction: Option<f32>,
    ) -> Result<Action> {
        if self.busy() || self.mods.running() {
            return Ok(Action::None);
        }
        let confirm = self.mods.confirm.take();
        match id {
            REFRESH => self.mods.refresh(&self.root),
            PREV => self.mods.page = self.mods.page.saturating_sub(1),
            NEXT => self.mods.page += 1,
            OURS => {
                let on = self.mods.menu != Menu::On;
                let message = match catalog::set_menu(&self.root, on) {
                    Ok(true) => "Huatweni's Menu enabled. VISE menu switched off".into(),
                    Ok(false) if on => "Huatweni's Menu enabled".into(),
                    Ok(false) => "Huatweni's Menu disabled".into(),
                    Err(e) => format!("{e:#}"),
                };
                let page = self.mods.page;
                self.mods.refresh(&self.root);
                self.mods.page = page;
                self.toast(message, None);
            }
            _ if (PACK..PACK + PACKS.len() as u32).contains(&id) => {
                let i = (id - PACK) as usize;
                let on = !city_mods::wanted(&self.root, &PACKS[i]);
                // (The switch moves files the preparation of either may be using.)
                self.mods.stop_build();
                self.mods.failed.remove(&i);
                self.mods.waiting = None;
                self.mods.checked = None;
                let message = match city_mods::set(&self.root, i, on) {
                    Ok(()) if on && city_mods::state(&self.root, &PACKS[i]) != city_mods::State::On => {
                        format!("{} needs preparation", PACKS[i].name)
                    }
                    Ok(()) => format!("{} {}", PACKS[i].name, if on { "enabled" } else { "disabled" }),
                    Err(e) => format!("{e:#}"),
                };
                self.toast(message, None);
            }
            BASE..=30011 => {
                let i = ((id - BASE) / 4) as usize;
                let Some(&state) = self.mods.states.get(i) else {
                    return Ok(Action::None);
                };
                let op = match (id - BASE) % 4 {
                    3 if i == 0 => Change::ViseMenu(!self.mods.vise_menu),
                    0 => Change::Install,
                    1 if state == State::Enabled => Change::Disable,
                    1 => Change::Enable,
                    2 if confirm == Some(i) => Change::Remove,
                    2 => {
                        self.mods.confirm = Some(i);
                        return Ok(Action::None);
                    }
                    _ => return Ok(Action::None),
                };
                self.mods.active = i;
                let root = self.root.clone();
                let http = self.http.clone();
                let progress = self.mods.progress.clone();
                progress.store(0, Ordering::Relaxed);
                let ours_was_on = self.mods.menu == Menu::On;
                self.mods.worker = Some(std::thread::spawn(move || {
                    catalog::change(&root, i, op, http.as_ref(), |n| progress.store(n, Ordering::Relaxed))?;
                    if ours_was_on && catalog::menu_state(&root) == Menu::Off {
                        return Ok("VISE menu enabled. Huatweni's Menu switched off".into());
                    }
                    if i == 0 && op == Change::Install && !catalog::vise_menu_present(&root) {
                        return Ok("VISE installed. Switch on VISE menu to use F4".into());
                    }
                    Ok(format!(
                        "{} {}",
                        CATALOG[i].name,
                        match op {
                            Change::Install => "installed",
                            Change::Enable => "enabled",
                            Change::Disable => "disabled",
                            Change::Remove => "removed",
                            Change::ViseMenu(true) => "menu enabled",
                            Change::ViseMenu(false) => "menu disabled",
                        }
                    ))
                }));
            }
            _ => {}
        }
        Ok(Action::None)
    }
    pub(crate) fn mods_tick(&mut self) -> bool {
        if self.mods.build.as_ref().is_some_and(|b| b.worker.is_finished()) {
            let b = self.mods.build.take().unwrap();
            self.mods.checked = None;
            self.mods.waiting = None;
            let name = PACKS[b.index].name;
            let result = b.worker.join().unwrap_or_else(|_| Err(anyhow::anyhow!("interrupted")));
            let message = match result {
                Ok(()) => format!("{name} is ready"),
                // Another port or its launcher is open: retry in a minute and explain the wait on the Mods page.
                Err(e) if format!("{e:#}").contains(", then try again (") => {
                    self.log(&format!("{name}: {e:#}"));
                    self.mods.waiting = Some(b.index);
                    self.mods.looked = Some(Instant::now() + std::time::Duration::from_secs(57));
                    return true;
                }
                Err(e) => {
                    let reason = e.to_string();
                    let hint = if reason.contains("original file") {
                        format!("Replace {} and restart", PACKS[b.index].zip)
                    } else if reason.contains("not the game folder") || reason.contains("Select the game folder") {
                        "Choose the game folder again and restart".into()
                    } else if reason.contains("game files differ") {
                        "Check your game files and restart".into()
                    } else if reason.starts_with("Free ") {
                        reason
                    } else if reason.contains("installed by hand") {
                        "Remove the manual install with Uninstall.bat".into()
                    } else {
                        "Install failed. See logs/launcher.log and restart".into()
                    };
                    self.mods.failed.insert(b.index, hint);
                    self.log(&format!("{name}: {e:#}"));
                    format!("{name}: {e:#}")
                }
            };
            self.toast(message, None);
        }
        self.prepare_mods();
        self.mods_job_tick() || self.mods.build.is_some()
    }
    fn mods_job_tick(&mut self) -> bool {
        let Some(job) = self.mods.worker.as_ref() else {
            return false;
        };
        if job.is_finished() {
            let message = match self.mods.worker.take().unwrap().join() {
                Ok(Ok(s)) => s,
                Ok(Err(e)) => format!("{e:#}"),
                Err(_) => "Mod operation interrupted".into(),
            };
            self.mods.refresh(&self.root);
            self.toast(message, None);
        }
        true
    }
}

#[test]
fn catalog_and_local_pages_render() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut app = smoke::fixture(root, None, root.join("art"))?;
    app.save_now("Setup complete", |cfg| {
        cfg.meta.setup_done = true;
        Ok(())
    })?;
    std::fs::create_dir_all(root.join("mods"))?;
    for i in 0..5 {
        std::fs::write(root.join(format!("mods/Local{i}.asi")), [])?;
    }
    std::fs::write(root.join("mods/HuatweniMenu.asi"), [])?;
    app.goto(Page::Mods);
    app.until = 0.;
    for (sub, control) in [(0, PACK), (1, BASE), (2, NEXT)] {
        app.sub = sub;
        smoke::frame(&mut app)?;
        ensure!(
            app.hits.iter().any(|h| h.node == control),
            "Missing mod action {control}"
        );
        if let Some(out) = std::env::var_os("MODS_SCREENSHOTS") {
            larp_ui::soft::write_png(
                &app.software(),
                &Path::new(&out).join(format!("mods-{sub}.png")),
            )?;
        }
    }
    app.mods_click(NEXT, 1, None)?;
    smoke::frame(&mut app)?;
    ensure!(app.hits.iter().any(|h| h.node == PREV));
    ensure!(!app.hits.iter().any(|h| h.node == NEXT));
    app.sub = 1;
    app.mods.states[0] = State::Enabled;
    for enabled in [false, true] {
        app.mods.vise_menu = enabled;
        smoke::frame(&mut app)?;
        for control in [BASE + 1, BASE + 2, BASE + 3] {
            ensure!(app.hits.iter().any(|h| h.node == control));
        }
    }
    ensure!(app.hits.iter().any(|h| h.node == BASE + 8));
    app.sub = 0;
    for (i, pack) in PACKS.iter().enumerate() {
        ensure!(city_mods::wanted(root, pack));
        for on in [false, true] {
            app.mods_click(PACK + i as u32, 1, None)?;
            ensure!(city_mods::wanted(root, pack) == on);
            smoke::frame(&mut app)?;
        }
    }
    for on in [false, true] {
        app.mods_click(OURS, 1, None)?;
        ensure!((app.mods.menu == Menu::On) == on);
        smoke::frame(&mut app)?;
        ensure!(app.hits.iter().any(|h| h.node == OURS));
    }
    Ok(())
}
