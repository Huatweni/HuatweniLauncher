use super::kit::{Check, Ink, Size, Tone};
use super::*;
use larp_launcher::{bench as runner, runtimes, session_log, sysinfo};

pub(crate) const SYSTEM_TABS: &[&str] = &["Overview", "Runtimes", "Benchmarking", "Logs"];
const REFRESH: u32 = 20000;
const FOLDER: u32 = 20001;
const MODE: u32 = 20002;
const POWER: u32 = 20003;
const HAGS: u32 = 20004;
const DRIVER: u32 = 20005;
const PAGEFILE: u32 = 20006;
const ISOLATION: u32 = 20007;
const DOWNLOAD: u32 = 20100;
const EXPORT: u32 = 20200;
const OPEN: u32 = 20201;
const PAGE: u32 = 20202;
const COUNT: usize = 8;
#[derive(Default)]
pub(crate) struct SystemState {
    rows: Vec<runtimes::Check>,
    mode: Option<bool>,
    entries: Vec<session_log::Entry>,
    page: usize,
    pub(super) runs: Vec<runner::Run>,
    pub(super) track: usize,
    pub(super) run_page: usize,
    pub(super) worker: Option<std::thread::JoinHandle<Result<String>>>,
    last: Option<usize>,
    live: bool,
}
impl SystemState {
    pub(crate) fn running(&self) -> bool {
        self.worker.is_some()
    }
    fn refresh(&mut self, root: &Path) {
        self.rows = runtimes::scan(root);
        self.rows.extend(runtimes::plugins(root, &sysinfo::probe().gpu));
        self.mode = sysinfo::game_mode();
        self.entries = session_log::history(root);
        self.page = 0;
        self.runs = runner::history(root);
        self.run_page = 0;
    }
}
/// Each hardware target with what this PC has in brackets; 0 means it wasn't detected.
fn hardware_targets(avx: bool, threads: u32, ram_gb: u32, vram_mb: u32) -> [(&'static str, String, Option<bool>); 4] {
    let have = |n: u32, unit: &str| match n {
        0 => "(unknown)".to_string(),
        n => format!("(you have {n}{unit})"),
    };
    let cpu = if avx { "(your CPU has them)" } else { "(your CPU lacks them)" };
    [
        ("AVX2, BMI2 and FMA", cpu.to_string(), Some(avx)),
        ("8 logical processors", have(threads, ""), (threads > 0).then_some(threads >= 8)),
        ("16 GB system memory", have(ram_gb, " GB"), (ram_gb > 0).then_some(ram_gb >= 16)),
        (
            "8 GB dedicated graphics memory",
            have((vram_mb + 512) / 1024, " GB"),
            (vram_mb > 0).then_some(vram_mb >= 8000),
        ),
    ]
}

#[test]
fn hardware_targets_name_what_this_pc_has() {
    let owner = hardware_targets(true, 28, 32, 10053);
    assert_eq!((owner[1].0, owner[1].1.as_str()), ("8 logical processors", "(you have 28)"));
    assert_eq!(owner[2].1, "(you have 32 GB)");
    assert_eq!(owner[3].1, "(you have 10 GB)");
    assert!(owner.iter().all(|t| t.2 == Some(true)));
    let none = hardware_targets(false, 0, 0, 0);
    assert!(none[1..].iter().all(|t| t.1 == "(unknown)" && t.2.is_none()));
}
impl AppState {
    pub(crate) fn system_page(&mut self, p: &mut Painter, sub: usize, area: Rect) {
        if self.system.last != Some(sub) {
            self.system.last = Some(sub);
            self.system.refresh(&self.root);
        }
        match sub {
            0 => self.overview(p, area),
            1 => self.runtime_list(p, area),
            2 => self.benchmark_page(p, area),
            _ => self.logs_page(p, area),
        }
    }
    fn check_line(&mut self, p: &mut Painter, x: f32, y: f32, name: &str, ok: Option<bool>) {
        if ok.is_none() {
            self.text(p, "?", x + 5., y + 15., Size::Small, Ink::Mute);
        } else {
            self.status(
                p,
                x,
                y,
                match ok {
                    Some(true) => Check::Ok,
                    Some(false) => Check::Warn,
                    None => Check::Pending,
                },
            );
        }
        self.text(p, name, x + 30., y + 15., Size::Body, Ink::Main);
    }
    fn overview(&mut self, p: &mut Painter, a: Rect) {
        let s = sysinfo::probe();
        let w = (a.w - 20.) * 0.5;
        let x = a.x + 24.;
        let right = a.x + w + 20.;
        let y = a.y;
        self.card(p, Rect::new(a.x, y, w, 286.), false);
        self.card(p, Rect::new(a.x, y + 302., w, a.h - 302.), false);
        self.card(p, Rect::new(right, y, w, a.h), false);
        self.heading(p, x, y + 39., "Hardware");
        let version_text = self.hw.driver_version.clone();
        let driver = version_text.as_deref().unwrap_or("—");
        for (i, (key, value)) in [
            ("CPU", s.cpu.clone()),
            ("GPU", s.gpu.clone()),
            ("RAM", format!("{} GB", s.ram_gb)),
            ("Driver", driver.to_owned()),
            ("OS", s.os.clone()),
        ]
        .into_iter()
        .enumerate()
        {
            let top = y + 83. + i as f32 * 42.;
            self.text(p, key, x, top, Size::Small, Ink::Dim);
            let value = kit::clip_text(p, &value, w - 126., kit::tok(Size::Body));
            self.text(p, &value, x + 78., top, Size::Body, Ink::Main);
        }
        self.heading(p, x, y + 342., "Hardware targets");
        #[cfg(target_arch = "x86_64")]
        let avx = std::is_x86_feature_detected!("avx2")
            && std::is_x86_feature_detected!("bmi2")
            && std::is_x86_feature_detected!("fma");
        #[cfg(not(target_arch = "x86_64"))]
        let avx = false;
        for (i, (label, have, ok)) in hardware_targets(avx, s.threads, s.ram_gb, s.vram_mb)
            .into_iter()
            .enumerate()
        {
            let top = y + 382. + i as f32 * 55.;
            let label = kit::clip_text(p, label, w - 78., kit::tok(Size::Body));
            self.check_line(p, x, top, &label, ok);
            // What this PC has: smaller and dimmer than the target itself.
            let used = p.measure(&label, kit::tok(Size::Body), false) + 8.;
            let have = kit::clip_text(p, &have, w - 78. - used, kit::tok(Size::Small));
            self.text(p, &have, x + 30. + used, top + 15., Size::Small, Ink::Dim);
        }
        self.text(
            p,
            "These are guidelines. The real speed depends on your settings.",
            a.x + 24.,
            a.bottom() - 26.,
            Size::Small,
            Ink::Dim,
        );
        let x = right + 24.;
        self.heading(p, x, y + 39., "PC check");
        self.btn(p, REFRESH, Rect::new(a.right() - 142., y + 14., 120., 38.), "Recheck", Tone::Secondary);
        let list = self.pc_check();
        let step = ((a.h - 76.) / list.len().max(1) as f32).min(68.);
        for (i, (label, ok, detail, id, action)) in list.into_iter().enumerate() {
            let top = y + 72. + i as f32 * step;
            if i > 0 {
                p.rect(Rect::new(x, top - 7., w - 48., 1.), kit::LINE.alpha(0.45), 0.);
            }
            self.check_line(p, x, top, &label, ok);
            let button = id != 0 && ok != Some(true);
            let room = w - 78. - if button { 124. } else { 0. };
            let detail = kit::clip_text(p, &detail, room, kit::tok(Size::Small));
            self.text(p, &detail, x + 30., top + 33., Size::Small, Ink::Dim);
            if button {
                self.btn(p, id, Rect::new(a.right() - 132., top - 1., 110., 34.), action, Tone::Secondary);
            }
        }
    }
    /// Everything about this PC that makes the game run better or worse: name, whether it is
    /// good (None: not known), what it means, and a button that helps.
    fn pc_check(&self) -> Vec<(String, Option<bool>, String, u32, &'static str)> {
        let hw = &self.hw;
        let known = |id: &str| self.health.as_ref().map(|h| h.checks.iter().find(|c| c.id == id).cloned());
        let fine = |id: &str| known(id).map(|c| c.is_none_or(|c| c.severity == preflight::HealthSeverity::Ok));
        let mut out = vec![];
        let mut add = |name: &str, ok: Option<bool>, detail: String, id: u32, action: &'static str| {
            out.push((name.to_string(), ok, detail, id, action));
        };
        if hw.vendor == Some(0x10de) {
            let driver = hw.driver_version.as_deref().unwrap_or("—");
            let ok = discover::parse_driver_version(driver).map(|_| !preflight::is_nvidia_driver_outdated(driver));
            add("NVIDIA driver", ok, format!("You have {driver}. 621.01 or newer avoids crashes"), DRIVER, "Get driver");
            let heap = self.heap.as_ref().map(|r| matches!(r.state, nv_heap::State::Adequate | nv_heap::State::Verified));
            add("NVIDIA shader memory", heap, if heap.is_some() { format!("{}. Too little of it crashes the game", self.heap_line()) } else { self.heap_line() }, HEAP, "Fix");
        }
        add("Windows Game Mode", self.system.mode, "Keeps other programs from slowing the game down".into(), MODE, "Open");
        add("Hardware GPU scheduling", hw.hags_enabled, "NVIDIA frame generation needs it".into(), HAGS, "Open");
        add("Power plan", hw.power_saver_active.map(|b| !b), "Power saver costs a lot of fps".into(), POWER, "Open");
        let page = known("system.pagefile").flatten();
        add(
            "Virtual memory",
            page.as_ref().map(|_| fine("system.pagefile") == Some(true)),
            page.map_or("Room for the game when RAM is full".into(), |c| format!("{}. 24 GB or more is safe", c.title)),
            PAGEFILE,
            "Open",
        );
        let ram = known("system.ram_xmp").flatten();
        add(
            "RAM speed",
            fine("system.ram_xmp"),
            ram.map_or("Runs at its full speed as far as we can tell".into(), |_| "It runs slow. Turn on XMP or EXPO in the BIOS".into()),
            0,
            "",
        );
        add(
            "Memory integrity",
            hw.hvci_enabled.map(|on| !on),
            if hw.hvci_enabled == Some(true) { "On: safer, but costs a few fps" } else { "Off gives a few fps more. On is safer" }.into(),
            ISOLATION,
            "Open",
        );
        add("Developer Mode", self.developer_mode, "Only some frame generation paths need it".into(), DEVELOPER, "Open");
        out
    }
    fn runtime_list(&mut self, p: &mut Painter, a: Rect) {
        let need: Vec<bool> = self.system.rows.iter().filter(|r| !r.optional).map(|r| r.ok).collect();
        let good = need.iter().filter(|ok| **ok).count();
        let head = Rect::new(a.x, a.y, a.w, 74.);
        self.card(p, head, false);
        let all = good == need.len();
        self.status(p, a.x + 22., a.y + 27., if all { Check::Ok } else { Check::Bad });
        let title = if all { "Everything the game needs is here".to_string() } else { format!("{good} of {} needed parts are here", need.len()) };
        self.text(p, &title, a.x + 56., a.y + 33., Size::H, Ink::Main);
        let folder = format!("Folder: {}", self.root.join("bin").display());
        let folder = kit::clip_text(p, &folder, a.w - 400., kit::tok(Size::Small));
        self.text(p, &folder, a.x + 56., a.y + 54., Size::Small, Ink::Dim);
        self.btn(p, FOLDER, Rect::new(a.right() - 308., a.y + 16., 140., 42.), "Open folder", Tone::Ghost);
        self.btn(p, REFRESH, Rect::new(a.right() - 156., a.y + 16., 138., 42.), "Recheck", Tone::Main);
        let w = (a.w - 14.) / 2.;
        for i in 0..self.system.rows.len() {
            let r = Rect::new(a.x + (i % 2) as f32 * (w + 14.), a.y + 88. + (i / 2) as f32 * 102., w, 92.);
            let row = &self.system.rows[i];
            let (name, what, ok, detail, optional) = (row.name, row.what, row.ok, row.detail, row.optional);
            let version = row.version.clone();
            self.card(p, r, false);
            let mark = if ok { Check::Ok } else if optional { Check::Warn } else { Check::Bad };
            self.status(p, r.x + 20., r.y + 18., mark);
            self.text(p, name, r.x + 52., r.y + 34., Size::H, Ink::Main);
            if let Some(v) = version.filter(|_| ok) {
                let used = p.measure(name, kit::tok(Size::H), false) + 64.;
                self.text(p, &format!("version {v}"), r.x + used, r.y + 34., Size::Small, Ink::Accent);
            }
            let room = r.w - 72. - if ok { 0. } else { 140. };
            let line = kit::clip_text(p, what, room, kit::tok(Size::Small));
            self.text(p, &line, r.x + 52., r.y + 56., Size::Small, Ink::Dim);
            let (note, ink) = match (ok, optional) {
                (true, _) => ("Ready".to_string(), Ink::Ok),
                (false, true) => (format!("Not installed: {detail}"), Ink::Warn),
                (false, false) => (format!("Missing: {detail}"), Ink::Bad),
            };
            let note = kit::clip_text(p, &note, room, kit::tok(Size::Small));
            self.text(p, &note, r.x + 52., r.y + 76., Size::Small, ink);
            if !ok {
                self.btn(p, DOWNLOAD + i as u32, Rect::new(r.right() - 146., r.y + 25., 128., 42.), "Download", Tone::Secondary);
            }
        }
        self.text(
            p,
            "Visual C++ comes from Microsoft. The other parts come with Setup: choose the folder the launcher is in now.",
            a.x,
            a.bottom() - 10.,
            Size::Small,
            Ink::Dim,
        );
    }
    fn logs_page(&mut self, p: &mut Painter, a: Rect) {
        self.heading(p, a.x, a.y + 31., "Play sessions");
        let left = a.right() - if self.system.entries.is_empty() { 152. } else { 346. };
        self.btn(p, performance::PERF_PAGE, Rect::new(left - 206., a.y, 194., 44.), "Last session", Tone::Secondary);
        self.btn(
            p,
            OPEN,
            Rect::new(
                a.right()
                    - if self.system.entries.is_empty() {
                        152.
                    } else {
                        346.
                    },
                a.y,
                152.,
                44.,
            ),
            "Open logs",
            Tone::Secondary,
        );
        if !self.system.entries.is_empty() {
            self.btn(
                p,
                EXPORT,
                Rect::new(a.right() - 184., a.y, 184., 44.),
                "Export history",
                Tone::Main,
            );
        }
        for (x, label) in [
            (18., "Started"),
            (266., "Build"),
            (424., "Settings"),
            (568., "Time"),
            (702., "FPS / Low"),
            (892., "Hitches"),
            (1020., "Exit"),
        ] {
            self.text(p, label, a.x + x, a.y + 72., Size::Small, Ink::Dim);
        }
        let n = self.system.entries.len();
        if n == 0 {
            self.text(
                p,
                "Your first session will appear here after you play.",
                a.x + 18.,
                a.y + 123.,
                Size::Body,
                Ink::Dim,
            );
            return;
        }
        let start = self.system.page * COUNT;
        for i in start..n.min(start + COUNT) {
            let e = &self.system.entries[i];
            let y = a.y + 106. + (i - start) as f32 * 51.;
            let cols = [
                (18., e.date()),
                (266., e.build.clone()),
                (424., e.settings.chars().take(9).collect()),
                (
                    568.,
                    e.end.map_or("—".into(), |end| {
                        format!("{} min", (end - e.start).max(0) / 60)
                    }),
                ),
                (
                    702.,
                    e.fps.map_or("—".into(), |v| {
                        format!("{v:.1} / {:.1}", e.low.unwrap_or_default())
                    }),
                ),
                (892., e.hitches.to_string()),
                (
                    1020.,
                    match e.crash {
                        Some(true) => "Error",
                        Some(false) => "Clean",
                        None if e.end.is_none() => "Unfinished",
                        None => "No exit code",
                    }
                    .into(),
                ),
            ];
            self.card(p, Rect::new(a.x, y, a.w, 46.), false);
            for (x, label) in cols {
                self.text(p, &label, a.x + x, y + 29., Size::Body, Ink::Main);
            }
        }
        self.text(
            p,
            "Export includes up to 200 session summaries and settings hashes.",
            a.x,
            a.bottom() - 37.,
            Size::Small,
            Ink::Dim,
        );
        let pages = n.div_ceil(COUNT);
        if pages > 1 {
            self.stepper(
                p,
                PAGE,
                Rect::new(a.right() - 200., a.bottom() - 49., 200., 42.),
                &format!("{} / {pages}", self.system.page + 1),
                self.system.page,
                pages,
            );
        }
    }
    pub(crate) fn system_click(
        &mut self,
        id: u32,
        dir: i32,
        _fraction: Option<f32>,
    ) -> Result<Action> {
        match id {
            REFRESH => {
                self.hw = discover::hardware();
                self.system.refresh(&self.root);
                self.refresh_developer_mode();
                self.start_health();
                self.toast("Checked again".into(), None);
            }
            MODE => return Ok(Action::Draft("ms-settings:gaming-gamemode".into())),
            POWER => return Ok(Action::Draft("ms-settings:powersleep".into())),
            HAGS => return Ok(Action::Draft("ms-settings:display-advancedgraphics".into())),
            DRIVER => return Ok(Action::Draft("https://www.nvidia.com/drivers/".into())),
            PAGEFILE => return Ok(Action::Draft("ms-settings:about".into())),
            ISOLATION => return Ok(Action::Draft("windowsdefender://coreisolation".into())),
            FOLDER => return Ok(Action::Open(self.root.join("bin"))),
            DOWNLOAD..=20109 => {
                if let Some(row) = self
                    .system
                    .rows
                    .get((id - DOWNLOAD) as usize)
                    .filter(|r| !r.ok)
                {
                    return Ok(Action::Draft(row.url.into()));
                }
            }
            EXPORT => {
                return Ok(Action::Reveal(session_log::export(
                    &self.root,
                    &self.system.entries,
                )?));
            }
            OPEN => {
                let path = self.home().join("logs");
                core::clean(&path)?;
                fs::create_dir_all(&path)?;
                return Ok(Action::Open(path));
            }
            PAGE => {
                self.system.page = self
                    .system
                    .page
                    .saturating_add_signed(dir as isize)
                    .min(self.system.entries.len().div_ceil(COUNT).saturating_sub(1))
            }
            _ => return self.benchmark_click(id, dir),
        }
        Ok(Action::None)
    }
    pub(crate) fn system_tick(&mut self) -> bool {
        if self.system.live != self.launch.is_some() {
            self.system.live = self.launch.is_some();
            self.system.last = None;
            return true;
        }
        if self.system.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let msg = match self.system.worker.take().unwrap().join() {
                Ok(Ok(msg)) => msg,
                Ok(Err(e)) => format!("{e:#}"),
                Err(_) => "VIrage stopped unexpectedly".into(),
            };
            self.system.last = None;
            self.toast(msg, None);
            return true;
        }
        false
    }
}

#[test]
fn system_pages_render_and_export() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    let mut app = smoke::fixture(root, None, root.join("art"))?;
    app.save_now("Setup complete", |cfg| {
        cfg.meta.setup_done = true;
        Ok(())
    })?;
    session_log::Session::start(root).finish(Some(0));
    app.goto(Page::System);
    app.until = 0.;
    for (sub, control) in [REFRESH, DOWNLOAD + 1, 21010, EXPORT]
        .into_iter()
        .enumerate()
    {
        app.sub = sub;
        smoke::frame(&mut app)?;
        ensure!(
            app.hits.iter().any(|h| h.node == control),
            "Missing action {control} on System page {sub}"
        );
        if let Some(out) = std::env::var_os("SYSTEM_SCREENSHOTS") {
            larp_ui::soft::write_png(
                &app.software(),
                &Path::new(&out).join(format!("system-{sub}.png")),
            )?;
        }
    }
    let Action::Reveal(path) = app.system_click(EXPORT, 1, None)? else {
        bail!("Missing diagnostics file")
    };
    ensure!(path.is_file());
    Ok(())
}
