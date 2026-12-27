//! HOME page: quality presets (built-in and your own), the PC recommendation, and the
//! "preload shaders, then play" action behind the Play button's menu. IDs 10000-19999.
use super::kit::{self, ACCENT, Ink, SURFACE, Size, Tone};
use super::*;
use larp_launcher::{preload::Preload, sysinfo};
use larp_settings::presets::{self as pre, BUILTINS, UserPreset};
use std::thread::JoinHandle;

pub(crate) const PRESETS_TABS: &[&str] = &["Home"];

const BUILTIN: u32 = 10000; // +0..4
const RECOMMEND_LABEL: &str = "Recommended for this PC";

#[test]
fn fresh_install_offers_only_five_choices() {
    let dir = tempfile::tempdir().unwrap();
    let users = pre::list(&pre::user_dir(dir.path()));
    let labels: Vec<_> = std::iter::once(RECOMMEND_LABEL)
        .chain(BUILTINS.iter().map(|p| p.1))
        .chain(users.iter().map(|p| p.name.as_str()))
        .collect();
    assert_eq!(labels, ["Recommended for this PC", "Low End PC", "Xbox Series S", "Xbox Series X", "PS5 Pro"]);
}

#[test]
fn missing_preset_keeps_live_settings_as_custom() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut app = super::smoke::fixture(dir.path(), None, dir.path().join("art"))?;
    app.cfg.meta.profile = "user:removed".into();
    let before = app.cfg.clone();
    app.reload_presets();
    assert_eq!(app.applied_label(), "Custom");
    assert_eq!(app.cfg, before);
    Ok(())
}

const RECOMMEND: u32 = 10010;
const UNDO: u32 = 10011;
const NAME: u32 = 10012;
const SAVE: u32 = 10013;
const IMPORT: u32 = 10014;
const FOLDER: u32 = 10015;
const PAGE: u32 = 10016; // +0 previous, +1 next
const USER: u32 = 10100; // + row * 4 + (0 apply, 1 export, 2 delete)
const ROWS_PER_PAGE: usize = 4;

/// The built-in preset an `lmb.toml` profile name stands for, if any.
pub(crate) fn active_builtin(cfg: &LmbConfig) -> Option<usize> {
    let canonical = LmbConfig::canonical_profile_name(cfg.meta.profile.trim())?;
    BUILTINS.iter().position(|(k, _, _)| *k == canonical)
}

#[derive(Default)]
pub(crate) struct PresetState {
    name: String,
    naming: bool,
    users: Vec<UserPreset>,
    loaded: bool,
    page: usize,
    /// Row waiting for a second click on Delete.
    confirm: Option<usize>,
    /// Settings before the last preset change: (what changed, the old config).
    undo: Option<(String, Box<LmbConfig>)>,
    probe: Option<JoinHandle<()>>,
    probed: bool,
    preload: Option<Preload>,
    /// How far the preparation is, read a few times a second.
    prepared: Option<launch::PrewarmProgress>,
    next_read: Option<Instant>,
    stopping: bool,
    play_after: bool,
    play_now: bool,
}

impl PresetState {
    /// Name of the shader preload in progress (for the status bar), if any.
    pub(crate) fn busy(&self) -> Option<&'static str> {
        self.preload.as_ref().map(|_| "Preparing shaders")
    }
}

impl AppState {
    fn preset_dir(&self) -> PathBuf {
        pre::user_dir(&self.root)
    }

    fn reload_presets(&mut self) {
        self.presets.users = pre::list(&self.preset_dir());
        self.presets.loaded = true;
        let pages = self.presets.users.len().div_ceil(ROWS_PER_PAGE).max(1);
        self.presets.page = self.presets.page.min(pages - 1);
    }

    /// The built-in preset that fits this PC, with the GPU it was picked for.
    pub(crate) fn recommended_preset(&self) -> (&'static str, String) {
        let gpu = self.hw.gpu.clone().unwrap_or_default();
        let vram = self.hw.dedicated_mib.unwrap_or(0) as u32;
        let (ram, threads) = if self.presets.probed {
            let s = sysinfo::probe();
            (s.ram_gb, s.threads)
        } else {
            (0, std::thread::available_parallelism().map_or(0, |n| n.get() as u32))
        };
        (pre::recommend(&gpu, vram, ram, threads), gpu)
    }

    fn applied_label(&self) -> String {
        let p = self.cfg.meta.profile.trim();
        if let Some(key) = p.strip_prefix(pre::USER_PREFIX) {
            return self.presets.users.iter().find(|u| u.key == key).map_or("Custom".into(), |u| u.name.clone());
        }
        active_builtin(&self.cfg).map_or("Custom".into(), |i| BUILTINS[i].1.into())
    }

    /// Whether the settings still match the applied built-in preset.
    fn builtin_modified(&self, i: usize) -> bool {
        let mut fresh = self.cfg.clone();
        fresh.apply_profile(BUILTINS[i].0).is_ok() && fresh != self.cfg
    }

    fn remember_for_undo(&mut self, what: String) {
        self.presets.undo = Some((what, Box::new(self.cfg.clone())));
    }

    pub(crate) fn apply_builtin_preset(&mut self, i: usize) -> Result<()> {
        let (key, name, _) = BUILTINS[i];
        self.remember_for_undo(name.into());
        let r = self.save_now(&format!("{name} applied"), |c| c.apply_profile(key));
        if r.is_err() {
            self.presets.undo = None;
        }
        r
    }

    fn apply_user_preset(&mut self, i: usize) -> Result<()> {
        let preset = self.presets.users.get(i).cloned().context("Preset not found")?;
        self.remember_for_undo(preset.name.clone());
        let r = self.save_now(&format!("{} applied", preset.name), |c| {
            preset.apply(c);
            Ok(())
        });
        if r.is_err() {
            self.presets.undo = None;
        }
        r
    }

    fn save_current_as_preset(&mut self) -> Result<()> {
        self.commit_edits(false)?;
        self.flush()?;
        let name = self.presets.name.trim().to_string();
        let preset = UserPreset::capture(&name, "", &self.cfg)?;
        pre::save(&self.preset_dir(), &preset)?;
        let key = preset.key.clone();
        self.edit(&format!("Saved preset {name}"), |c| c.meta.profile = format!("{}{key}", pre::USER_PREFIX))?;
        self.presets.name.clear();
        self.presets.naming = false;
        self.reload_presets();
        self.toast(format!("Preset \"{name}\" saved"), None);
        Ok(())
    }

    /// Writes the preset file to `presets\exported` and returns its path.
    fn export_user_preset(&mut self, i: usize) -> Result<PathBuf> {
        let preset = self.presets.users.get(i).cloned().context("Preset not found")?;
        let dir = self.preset_dir().join("exported");
        fs::create_dir_all(&dir)?;
        let path = dir.join(format!("{}.{}", preset.key, pre::EXT));
        fs::write(&path, preset.to_toml())?;
        Ok(path)
    }

    /// Imports every `.toml` file waiting in `presets\import`, then moves them to `presets\imported`.
    fn import_waiting_presets(&mut self) -> Result<usize> {
        let inbox = self.preset_dir().join("import");
        fs::create_dir_all(&inbox)?;
        let done = self.preset_dir().join("imported");
        let mut n = 0;
        let mut last_err = None;
        for entry in fs::read_dir(&inbox)?.flatten() {
            let path = entry.path();
            if !path.extension().is_some_and(|x| x.eq_ignore_ascii_case(pre::EXT)) {
                continue;
            }
            match pre::import(&self.preset_dir(), &path) {
                Ok(_) => {
                    n += 1;
                    fs::create_dir_all(&done)?;
                    let _ = fs::rename(&path, done.join(entry.file_name()));
                }
                Err(e) => last_err = Some(e),
            }
        }
        self.reload_presets();
        match (n, last_err) {
            (0, Some(e)) => Err(e),
            _ => Ok(n),
        }
    }

    fn undo_preset(&mut self) -> Result<()> {
        let (what, old) = self.presets.undo.take().context("Nothing to undo")?;
        self.save_now(&format!("{what} undone"), |c| {
            *c = *old;
            Ok(())
        })
    }

    pub(crate) fn presets_page(&mut self, p: &mut Painter, _sub: usize, a: Rect) {
        if !self.presets.loaded {
            self.reload_presets();
        }
        if !self.presets.probed && self.presets.probe.is_none() {
            self.presets.probe = Some(std::thread::spawn(|| {
                sysinfo::probe();
            }));
        }
        let locked = !self.writable() || self.launch.is_some();
        let left_w = 740.;
        let active = active_builtin(&self.cfg);
        let applied = self.applied_label();

        // Built-in presets: a 2 x 2 grid.
        p.text_left_mid("Quality presets", a.x, a.y + 29., kit::tok(Size::Title), kit::TEXT, false);
        let after = p.measure("Quality presets", super::kit::tok(Size::Title), false) + 20.;
        let applied = kit::clip_text(p, &format!("Applied: {applied}"), left_w - after, kit::tok(Size::Small));
        p.text_left_mid(&applied, a.x + after, a.y + 29., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        let cw = (left_w - 16.) / 2.;
        // Leave the save form and four rows with paging visible even with two notices.
        let ch = ((a.h - 430.) * 0.5).clamp(74., 100.);
        let grid_bottom = a.y + 58. + ch * 2. + 12.;
        for (i, (_, name, desc)) in BUILTINS.iter().enumerate() {
            let r = Rect::new(a.x + (i % 2) as f32 * (cw + 16.), a.y + 58. + (i / 2) as f32 * (ch + 12.), cw, ch);
            let on = active == Some(i);
            let id = BUILTIN + i as u32;
            let r = self.live_card(p, id, r, on);
            p.text_left_mid(name, r.x + 20., r.y + ch * 0.5 - 13., kit::tok(Size::H), kit::ink(Ink::Main), false);
            let tag = if on && self.builtin_modified(i) { "Modified" } else if on { "Active" } else { "" };
            if !tag.is_empty() {
                p.text_right_mid(tag, r.right() - 20., r.y + ch * 0.5 - 13., kit::tok(Size::Small), kit::ink(if tag == "Active" { Ink::Ok } else { Ink::Warn }), false);
            }
            p.text_left_mid(desc, r.x + 20., r.y + ch * 0.5 + 13., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        }

        // Your presets.
        let top = grid_bottom + 32.;
        p.text_left_mid("My presets", a.x, top, kit::tok(Size::Title), kit::TEXT, false);
        let list = Rect::new(a.x, top + 32., left_w, a.bottom() - top - 32.);
        self.card(p, list, false);
        if self.presets.users.is_empty() {
            p.text_left_mid("No saved presets yet.", list.x + 20., list.y + 28., kit::tok(Size::Body), kit::ink(Ink::Main), false);
            p.text_left_mid("Set things up in SETTINGS, then save them here under a name.", list.x + 20., list.y + 52., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        }
        let first = self.presets.page * ROWS_PER_PAGE;
        let shown: Vec<(usize, String, String)> = self
            .presets
            .users
            .iter()
            .enumerate()
            .skip(first)
            .take(ROWS_PER_PAGE)
            .map(|(i, u)| (i, u.name.clone(), u.description.clone()))
            .collect();
        let active_user = self.cfg.meta.profile.strip_prefix(pre::USER_PREFIX).map(str::to_string);
        for (row, (i, name, _)) in shown.iter().enumerate() {
            let y = list.y + 8. + row as f32 * 46.;
            let is_active = active_user.as_deref() == self.presets.users.get(*i).map(|u| u.key.as_str());
            let name = kit::clip_text(p, name, if is_active { 228. } else { left_w - 366. }, kit::tok(Size::Body));
            p.text_left_mid(&name, list.x + 20., y + 22., kit::tok(Size::Body), kit::ink(if is_active { Ink::Accent } else { Ink::Main }), false);
            if is_active {
                p.text_left_mid("Active", list.x + 260., y + 22., kit::tok(Size::Small), kit::ink(Ink::Ok), false);
            }
            let base = USER + row as u32 * 4;
            let confirm = self.presets.confirm == Some(*i);
            self.btn_on(p, base, Rect::new(list.right() - 330., y + 5., 90., 34.), "Apply", Tone::Secondary, SURFACE);
            self.btn_on(p, base + 1, Rect::new(list.right() - 232., y + 5., 90., 34.), "Export", Tone::Ghost, SURFACE);
            self.btn_on(
                p,
                base + 2,
                Rect::new(list.right() - 134., y + 5., 114., 34.),
                if confirm { "Sure?" } else { "Delete" },
                Tone::Danger,
                SURFACE,
            );
        }
        let pages = self.presets.users.len().div_ceil(ROWS_PER_PAGE);
        if pages > 1 {
            self.btn_on(p, PAGE, Rect::new(list.right() - 144., list.bottom() - 44., 56., 30.), "‹", Tone::Ghost, SURFACE);
            self.btn_on(p, PAGE + 1, Rect::new(list.right() - 76., list.bottom() - 44., 56., 30.), "›", Tone::Ghost, SURFACE);
            p.text_left_mid(&format!("{} / {pages}", self.presets.page + 1), list.x + 20., list.bottom() - 29., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        }

        // Right column: recommendation, then save / import.
        let rx = a.x + left_w + 24.;
        let rw = a.w - left_w - 24.;
        let rec = Rect::new(rx, a.y, rw, grid_bottom - a.y);
        self.card(p, rec, false);
        p.text_left_mid(RECOMMEND_LABEL, rec.x + 20., rec.y + 29., kit::tok(Size::Title), kit::TEXT, false);
        let (key, gpu) = self.recommended_preset();
        let fits = pre::builtin_name(key);
        let line = 22.;
        // The sentence and its reason, in the middle between the title and the button.
        let first = rec.y + (rec.h - 64. + 29.) * 0.5 - 26.;
        let gpu = if gpu.is_empty() { "your graphics card".to_string() } else { gpu };
        p.text_left_mid(&format!("{fits} fits your"), rec.x + 20., first, kit::tok(Size::Body), kit::ink(Ink::Main), false);
        let gpu = kit::clip_text(p, &gpu, rw - 40., kit::tok(Size::Body));
        p.text_left_mid(&gpu, rec.x + 20., first + line, kit::tok(Size::Body), kit::ink(Ink::Accent), false);
        p.text_left_mid("Based on GPU, video memory, RAM and CPU threads.", rec.x + 20., first + line + 30., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        let recommended_active = active.is_some_and(|i| BUILTINS[i].0 == key);
        let label = if recommended_active { "Applied" } else { "Apply it" };
        let apply_width = rw - 40. - if self.presets.undo.is_some() { 132. } else { 0. };
        self.btn_on(p, RECOMMEND, Rect::new(rec.x + 20., rec.bottom() - 64., apply_width, 44.), label, Tone::Main, SURFACE);
        if self.presets.undo.is_some() {
            self.btn_on(p, UNDO, Rect::new(rec.right() - 140., rec.bottom() - 64., 120., 44.), "Undo", Tone::Ghost, SURFACE);
        }

        let sv = Rect::new(rx, grid_bottom + 16., rw, a.bottom() - grid_bottom - 16.);
        self.card(p, sv, false);
        p.text_left_mid("Save your settings", sv.x + 20., sv.y + 29., kit::tok(Size::Title), kit::TEXT, false);
        p.text_left_mid("Stores the current graphics, display and engine switches.", sv.x + 20., sv.y + 61., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        let field = Rect::new(sv.x + 20., sv.y + 106., rw - 40., 42.);
        let lit = if self.presets.naming { Ink::Main } else { Ink::Mute };
        p.text_left_mid("Name", field.x, field.y - 16., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        kit::well(p, field, 10.);
        if self.presets.naming {
            p.border(field, ACCENT, 1.5, 10., Some((ACCENT.alpha(0.3), 8.)));
        }
        let shown_name = if self.presets.name.is_empty() && !self.presets.naming {
            "My preset".to_string()
        } else if self.presets.naming && (self.now() * 2.) as i64 % 2 == 0 {
            format!("{}|", self.presets.name)
        } else {
            self.presets.name.clone()
        };
        if self.presets.naming {
            self.animate = true;
        }
        let shown_name = kit::clip_text(p, &shown_name, field.w - 28., kit::tok(Size::Body));
        p.text_left_mid(&shown_name, field.x + 14., field.y + field.h * 0.5, kit::tok(Size::Body), kit::ink(lit), false);
        p.hit(NAME, Part::Button, field);
        self.ring(p, NAME, field);
        self.btn_on(p, SAVE, Rect::new(sv.x + 20., sv.y + 162., rw - 40., 44.), "Save as preset", if locked { Tone::Ghost } else { Tone::Main }, SURFACE);
        p.text_left_mid("Share presets", sv.x + 20., sv.y + 231., kit::tok(Size::H), kit::ink(Ink::Main), false);
        p.text_left_mid("Export writes a .toml file. To import, drop .toml files", sv.x + 20., sv.y + 255., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        p.text_left_mid("into the import folder, then press Import.", sv.x + 20., sv.y + 274., kit::tok(Size::Small), kit::ink(Ink::Dim), false);
        let half = (rw - 48.) / 2.;
        self.btn_on(p, IMPORT, Rect::new(sv.x + 20., sv.bottom() - 60., half, 40.), "Import", Tone::Secondary, SURFACE);
        self.btn_on(p, FOLDER, Rect::new(sv.x + 28. + half, sv.bottom() - 60., half, 40.), "Open folder", Tone::Ghost, SURFACE);
    }

    pub(crate) fn presets_click(&mut self, id: u32, _dir: i32, _fraction: Option<f32>) -> Result<Action> {
        if id != NAME {
            self.presets.naming = false;
        }
        if !(USER..USER + 100).contains(&id) {
            self.presets.confirm = None;
        }
        match id {
            BUILTIN..=10009 => {
                let i = (id - BUILTIN) as usize;
                if i < BUILTINS.len() {
                    self.apply_builtin_preset(i)?;
                }
            }
            RECOMMEND => {
                let (key, _) = self.recommended_preset();
                if let Some(i) = BUILTINS.iter().position(|(k, _, _)| *k == key) {
                    self.apply_builtin_preset(i)?;
                }
            }
            UNDO => self.undo_preset()?,
            NAME => self.presets.naming = true,
            SAVE => self.save_current_as_preset()?,
            IMPORT => {
                let n = self.import_waiting_presets()?;
                if n == 0 {
                    let dir = self.preset_dir().join("import");
                    self.toast("No .toml files in the import folder".into(), None);
                    return Ok(Action::Open(dir));
                }
                self.toast(format!("Imported {n} preset(s)"), None);
            }
            FOLDER => {
                let dir = self.preset_dir().join("import");
                fs::create_dir_all(&dir)?;
                return Ok(Action::Open(dir));
            }
            PAGE => self.presets.page = self.presets.page.saturating_sub(1),
            10017 => {
                let pages = self.presets.users.len().div_ceil(ROWS_PER_PAGE).max(1);
                self.presets.page = (self.presets.page + 1).min(pages - 1);
            }
            USER..=10199 => {
                let row = ((id - USER) / 4) as usize;
                let i = self.presets.page * ROWS_PER_PAGE + row;
                match (id - USER) % 4 {
                    0 => self.apply_user_preset(i)?,
                    1 => return Ok(Action::Reveal(self.export_user_preset(i)?)),
                    2 if i < self.presets.users.len() => {
                        if self.presets.confirm == Some(i) {
                            let key = self.presets.users.get(i).map(|u| u.key.clone()).context("Preset not found")?;
                            pre::delete(&self.preset_dir(), &key)?;
                            self.presets.confirm = None;
                            self.reload_presets();
                            self.toast("Preset deleted".into(), None);
                        } else {
                            self.presets.confirm = Some(i);
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        Ok(Action::None)
    }

    /// Typed characters while the name field has focus. True when consumed.
    pub(crate) fn presets_char(&mut self, c: char) -> bool {
        if !self.presets.naming {
            return false;
        }
        if (c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.' | '\'' | '!')) && self.presets.name.chars().count() < 40 {
            self.presets.name.push(c);
        }
        true
    }

    /// Keys while the name field has focus: 8 backspace, 13 enter (save), 27 escape. True when consumed.
    pub(crate) fn presets_key(&mut self, key: u32) -> Result<bool> {
        if !self.presets.naming {
            return Ok(false);
        }
        match key {
            8 => {
                self.presets.name.pop();
            }
            13 => self.save_current_as_preset()?,
            27 => self.presets.naming = false,
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub(crate) fn presets_tick(&mut self) -> bool {
        let mut redraw = false;
        if self.presets.probe.as_ref().is_some_and(|h| h.is_finished()) {
            self.presets.probe = None;
            self.presets.probed = true;
            redraw = true;
        }
        if let Some(job) = &mut self.presets.preload {
            if let Some(result) = job.finish() {
                self.presets.preload = None;
                self.presets.prepared = None;
                self.presets.stopping = false;
                let after = std::mem::take(&mut self.presets.play_after);
                match result {
                    Ok(true) => {
                        self.toast("Shaders ready".into(), None);
                        self.presets.play_now = after;
                    }
                    Ok(false) => self.toast("Stopped. What is ready is kept".into(), None),
                    Err(e) => {
                        self.log(&format!("Preload: {e:#}"));
                        self.toast(format!("{e:#}"), None)
                    }
                }
                redraw = true;
            } else if self.presets.next_read.is_none_or(|t| Instant::now() >= t) {
                self.presets.next_read = Some(Instant::now() + Duration::from_millis(250));
                let now = job.progress();
                redraw |= now.as_ref().map(|p| p.done) != self.presets.prepared.as_ref().map(|p| p.done);
                self.presets.prepared = now;
            }
        }
        redraw
    }

    /// True once after a shader preload finished and the game should start now.
    /// The shell calls this every tick and treats `true` like a press on PLAY.
    pub(crate) fn take_play_request(&mut self) -> bool {
        std::mem::take(&mut self.presets.play_now)
    }

    /// PLAY's menu: prepare every shader with the chosen renderer, and then stay here or play.
    pub(crate) fn start_preload(&mut self, play: bool) -> Result<()> {
        ensure!(self.presets.preload.is_none(), "Shaders are already being prepared");
        self.commit_edits(false)?;
        self.flush()?;
        ensure!(self.launch.is_none(), "The game is already running");
        if let Some(reason) = &self.banner {
            bail!("{reason}")
        }
        self.presets.preload = Some(Preload::start(&self.root, &self.hw)?);
        self.presets.play_after = play;
        self.presets.prepared = None;
        self.presets.stopping = false;
        let note = if play { "Preparing shaders. The game starts after" } else { "Preparing shaders. The game does not start" };
        self.toast(note.into(), None);
        Ok(())
    }
    pub(crate) fn stop_preload(&mut self) {
        if let Some(job) = &mut self.presets.preload {
            self.presets.play_after = false;
            self.presets.stopping = true;
            job.cancel();
        }
    }
    /// Some while shaders are prepared from PLAY's menu: how far, once that is known.
    pub(crate) fn preload_progress(&self) -> Option<Option<f32>> {
        self.presets.preload.as_ref()?;
        let known = self.presets.prepared.as_ref().filter(|p| p.total > 0);
        Some(known.map(|p| (p.done as f32 / p.total as f32).clamp(0., 1.)))
    }
    /// The same for the bottom bar: a title, a line under it, its colour.
    pub(crate) fn preload_status(&mut self) -> Option<(String, String, Rgba)> {
        let known = self.preload_progress()?;
        let title = match known {
            _ if self.presets.stopping => "Stopping…".into(),
            Some(f) => format!("Getting ready  {:.0}%", f * 100.),
            None => "Getting ready…".into(),
        };
        let percent = known.map_or(0, |f| (f * 100.) as u8);
        let line = self.captions.update(percent, self.now());
        Some((title, line.into(), kit::TEXT))
    }
}
