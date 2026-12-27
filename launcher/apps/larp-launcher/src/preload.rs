//! Use the same preparation paths as Play. The helper owns the engine's
//! kill-on-close Windows job, so cancellation cannot touch an unrelated game.
use super::*;
use std::process::{Child, Command, Stdio};

pub struct Preload {
    child: Child,
    errors: std::fs::File,
    root: PathBuf,
    native: bool,
    cancelled: bool,
    finished: bool,
    previous: Option<(u64, std::time::SystemTime)>,
}

pub fn run(root: &Path, engine: &str, facts: &str) -> Result<()> {
    match engine {
        "native" => launch::prepare_native(root, &serde_json::from_str(facts)?),
        "classic" => {
            ensure!(
                launch::preload_shaders(root, Some(facts))? == 0,
                "Preparation failed. See play.log.err in Logs."
            );
            Ok(())
        }
        _ => bail!("Unknown renderer"),
    }
}

fn stamp(home: &Path, native: bool) -> Option<(u64, std::time::SystemTime)> {
    let path = if native {
        "logs/native-start.log"
    } else {
        "logs/prewarm-progress.json"
    };
    let meta = home.join(path).metadata().ok()?;
    Some((meta.len(), meta.modified().ok()?))
}

impl Preload {
    pub fn start(root: &Path, hw: &discover::Hardware) -> Result<Self> {
        let native = store::load_lmb(root)?.ui.native_renderer;
        let home = saves::home::home(root);
        let previous = stamp(&home, native);
        let errors = tempfile::tempfile()?;
        let child = Command::new(std::env::current_exe()?)
            .arg("--preload-only")
            .arg(if native { "native" } else { "classic" })
            .arg(serde_json::to_string(hw)?)
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(errors.try_clone()?)
            .spawn()?;
        Ok(Self {
            child,
            errors,
            root: home,
            native,
            cancelled: false,
            finished: false,
            previous,
        })
    }

    pub fn progress(&self) -> Option<launch::PrewarmProgress> {
        // Windows may defer changing the timestamp until a log is closed.
        // Length also changes as the native helper writes progress lines.
        if self.cancelled || self.finished || stamp(&self.root, self.native) == self.previous {
            return None;
        }
        if self.native {
            launch::native_progress(&self.root)
        } else {
            launch::read_prewarm_progress(&self.root)
        }
    }

    pub fn cancel(&mut self) {
        if !self.finished && !self.cancelled && self.child.try_wait().is_ok_and(|s| s.is_none()) {
            self.cancelled = self.child.kill().is_ok();
        }
    }

    pub fn finish(&mut self) -> Option<Result<bool>> {
        if self.finished {
            return None;
        }
        let status = match self.child.try_wait() {
            Ok(None) => return None,
            Ok(Some(s)) => s,
            Err(e) => return Some(Err(e.into())),
        };
        self.finished = true;
        Some(if self.cancelled {
            Ok(false)
        } else if status.success() {
            Ok(true)
        } else {
            use std::io::{Read, Seek};
            let mut msg = String::new();
            if self.errors.rewind().is_ok() {
                let _ = (&self.errors).take(2048).read_to_string(&mut msg);
            }
            Err(anyhow::anyhow!("Shader preparation failed. {}", msg.trim()))
        })
    }
}
impl Drop for Preload {
    fn drop(&mut self) {
        self.cancel();
    }
}

#[test]
fn unknown_mode_never_plays() {
    assert!(run(Path::new("."), "play", "").is_err());
}

#[test]
fn replacing_a_log_does_not_show_the_previous_attempt() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let logs = dir.path().join("logs");
    fs::create_dir(&logs)?;
    let path = logs.join("native-start.log");
    fs::write(&path, "PROGRESS 9/10 previous")?;
    let previous = stamp(dir.path(), true);
    assert!(previous.is_some());
    assert_eq!(previous, stamp(dir.path(), true));
    fs::write(path, "PROGRESS 1/100 preparing")?;
    assert_ne!(previous, stamp(dir.path(), true));
    assert_eq!(launch::native_progress(dir.path()).unwrap().done, 1);
    Ok(())
}

#[test]
fn helper_completion_failure_and_cancel() -> Result<()> {
    const FLAG: &str = "HUATWENI_TEST_PRELOAD_CHILD";
    if let Ok(mode) = std::env::var(FLAG) {
        match mode.as_str() {
            "cancel" => std::thread::sleep(std::time::Duration::from_secs(20)),
            "failure" => std::process::exit(7),
            _ => {}
        }
        return Ok(());
    }
    let dir = tempfile::tempdir()?;
    for mode in ["success", "failure", "cancel"] {
        let child = Command::new(std::env::current_exe()?)
            .args(["--exact", "preload::helper_completion_failure_and_cancel"])
            .env(FLAG, mode)
            .stdout(Stdio::null())
            .spawn()?;
        let mut job = Preload {
            child,
            errors: tempfile::tempfile()?,
            root: dir.path().to_path_buf(),
            native: false,
            cancelled: false,
            finished: false,
            previous: None,
        };
        if mode == "cancel" {
            job.cancel();
        }
        let start = std::time::Instant::now();
        let result = loop {
            if let Some(done) = job.finish() {
                break done;
            }
            ensure!(start.elapsed().as_secs() < 10);
            std::thread::sleep(std::time::Duration::from_millis(10));
        };
        if mode == "failure" {
            assert!(result.is_err());
        } else {
            assert_eq!(result?, mode == "success");
        }
        assert!(job.finish().is_none());
    }
    Ok(())
}
