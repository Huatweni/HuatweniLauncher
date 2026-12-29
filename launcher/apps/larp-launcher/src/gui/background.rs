//! Status of the optional worker that runs after play. Only the exclusive
//! preparing.lock is authoritative. A leftover status file cannot start the UI.
use super::*;

#[derive(Default)]
pub(super) struct Background {
    next: Option<Instant>,
    until: Option<Instant>,
    pub active: bool,
    pub stopping: bool,
    pub progress: Option<(u64, u64)>,
}

fn parse(line: &str) -> Option<(u64, u64)> {
    let mut fields = line.split_whitespace();
    if fields.next()? != "v1" || fields.next()?.parse::<u32>().ok()? == 0 {
        return None;
    }
    let done = fields.next()?.parse::<u64>().ok()?;
    let total = fields.next()?.parse::<u64>().ok()?;
    (total > 0 && done <= total && fields.next().is_none()).then_some((done, total))
}

fn progress(root: &Path) -> Option<(u64, u64)> {
    let path = core::inside(
        &saves::home::home(root),
        Path::new("data/native/preparing.status"),
    )
    .ok()?;
    let bytes = core::read(&path, 128).ok()?;
    parse(std::str::from_utf8(&bytes).ok()?)
}

impl Background {
    pub fn watching(&self) -> bool {
        self.next.is_some()
    }

    pub fn watch(&mut self, root: &Path, after_game: bool) {
        let now = Instant::now();
        self.until = after_game.then_some(now + Duration::from_secs(15));
        self.next = Some(now);
        self.tick(root);
    }

    pub fn tick(&mut self, root: &Path) {
        let now = Instant::now();
        if self.next.is_none_or(|t| t > now) {
            return;
        }
        if updater::native::preparing(root) {
            self.active = true;
            self.until = None;
            self.progress = progress(root);
        } else if self.until.is_none_or(|t| t <= now) {
            *self = Self::default();
            return;
        }
        self.next = Some(now + Duration::from_millis(500));
    }

    pub fn stop(&mut self, root: &Path) -> Result<()> {
        if self.active && !self.stopping {
            updater::native::request_stop(root)?;
            self.stopping = true;
            self.next = Some(Instant::now());
        }
        Ok(())
    }

    pub fn title(&self) -> String {
        if self.stopping {
            return "Stopping shader preparation…".into();
        }
        let title = "Preparing shaders for smoother play";
        match self.progress {
            Some((done, total)) => {
                format!("{title}  {}%", u128::from(done) * 100 / u128::from(total))
            }
            None => format!("{title}…"),
        }
    }
}

impl AppState {
    pub(crate) fn shader_tip(&self) -> Option<String> {
        self.background.active.then(|| {
            format!(
                "Huatweni Launcher · {}\nClick to show controls",
                self.background.title()
            )
        })
    }
}

#[test]
fn rejects_unknown_or_incomplete_status() {
    assert_eq!(parse("v1 411 5 25\n"), Some((5, 25)));
    for line in [
        "",
        "v2 411 5 25",
        "v1 411 0 0",
        "v1 0 5 25",
        "v1 411 26 25",
        "v1 411 5 25 junk",
    ] {
        assert_eq!(parse(line), None);
    }
}

#[test]
#[cfg(windows)]
fn background_ignores_stale_status_and_stops_before_and_after_first_report() -> Result<()> {
    use std::os::windows::fs::OpenOptionsExt;
    let d = tempfile::tempdir()?;
    let root = d.path();
    let dir = root.join("data/native");
    fs::create_dir_all(&dir)?;
    let path = dir.join("preparing.lock");
    let status = dir.join("preparing.status");
    let stop = dir.join("preparing.stop");
    fs::write(&path, "")?;
    fs::write(&status, "v1 211 40 100")?;
    let mut bg = Background::default();
    bg.watch(root, false);
    assert!(!bg.active && !bg.watching());
    fs::remove_file(&status)?;
    bg.watch(root, true);
    assert!(!bg.active && bg.watching());
    for first in [true, false] {
        let lock = fs::OpenOptions::new()
            .write(true)
            .share_mode(0)
            .open(&path)?;
        if !first {
            fs::write(&status, "v1 211 40 100")?;
        }
        bg.next = Some(Instant::now());
        bg.tick(root);
        assert!(bg.active);
        assert_eq!(bg.progress, (!first).then_some((40, 100)));
        bg.stop(root)?;
        assert!(stop.exists() && bg.stopping);
        drop(lock);
        bg.tick(root);
        assert!(!bg.active && !bg.watching());
        fs::remove_file(&stop)?;
    }
    Ok(())
}
