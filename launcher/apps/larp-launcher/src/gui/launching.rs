use anyhow::Result;
use larp_launcher::{
    launch::PrewarmProgress,
    preflight::{self, CrashAction, CrashDiagnosis},
};
use std::{fs, path::Path, time::Instant};

pub(crate) trait GameProcess {
    fn id(&self) -> u32 { 0 }
    fn try_wait(&mut self) -> Result<Option<i32>>;
    fn kill(&mut self) -> Result<()>;
}

impl GameProcess for std::process::Child {
    fn id(&self) -> u32 { std::process::Child::id(self) }
    fn try_wait(&mut self) -> Result<Option<i32>> {
        Ok(std::process::Child::try_wait(self)?.map(|s| s.code().unwrap_or(1)))
    }
    fn kill(&mut self) -> Result<()> {
        Ok(std::process::Child::kill(self)?)
    }
}

pub(crate) struct Launch {
    pub process: Box<dyn GameProcess>,
    pub started: i64,
    pub progress: Option<PrewarmProgress>,
    pub next_read: Instant,
    pub running: bool,
    pub live: super::live_stats::Reader,
    pub canceled: bool,
}

impl Launch {
    pub fn new(process: Box<dyn GameProcess>, started: i64) -> Self {
        Self {
            process,
            started,
            progress: None,
            next_read: Instant::now(),
            running: false,
            live: Default::default(),
            canceled: false,
        }
    }
    pub fn fraction(&self) -> Option<f32> {
        self.progress
            .as_ref()
            .filter(|p| p.total > 0)
            .map(|p| (p.done as f32 / p.total as f32).clamp(0., 1.))
    }
    /// What is going on, in a few words. Preparing shaders has its own lines instead.
    pub fn phase(&self) -> String {
        match self.progress.as_ref().map(|p| p.phase.as_str()) {
            None | Some("") => "Starting the game".into(),
            Some("window_ready") => "Game window open".into(),
            Some(s) if s.contains("compil") || s.contains("shader") || s.contains("pipeline") => "Getting ready".into(),
            Some(other) => {
                let words = other.replace(['_', '-'], " ");
                let mut chars = words.chars();
                chars
                    .next()
                    .map(|c| c.to_uppercase().chain(chars).collect())
                    .unwrap_or_default()
            }
        }
    }
}

#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    Success,
    Canceled,
    Crash(CrashDiagnosis),
    Failed(String),
}

pub(crate) fn outcome(root: &Path, code: i32, started: i64, canceled: bool) -> Outcome {
    if code == 0 {
        return Outcome::Success;
    }
    if canceled {
        return Outcome::Canceled;
    }
    let home = larp_launcher::saves::home::home(root);
    let session = fs::read(home.join("logs/session.json"))
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let game_exited = session.as_ref().is_some_and(|s| {
        s["start"].as_i64().is_some_and(|t| t >= started - 2)
            && s["exit_code"].as_i64() == Some(code as i64)
            && !s["spawn_failed"].as_bool().unwrap_or(false)
    });
    if let Some(error) = session.as_ref().filter(|s| s["start"].as_i64().is_some_and(|t| t >= started))
        .and_then(|s| s["error"].as_str())
    {
        return Outcome::Failed(error.to_owned());
    }
    if game_exited {
        return Outcome::Crash(preflight::decode_crash(code, root));
    }
    let reason = fs::read_to_string(home.join("logs/play.log.err"))
        .ok()
        .and_then(|log| {
            log.lines()
                .rev()
                .map(str::trim)
                .find(|l| !l.is_empty())
                .map(str::to_owned)
        })
        .unwrap_or_else(|| format!("The launcher exited with code {code}"));
    Outcome::Failed(reason)
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Fix {
    Skip(Vec<String>),
    ClearCache,
    Restore,
    Report,
    Dismiss,
}

impl Fix {
    pub fn label(&self) -> &'static str {
        match self {
            Fix::Skip(_) => "Skip Faulting Shader(s)",
            Fix::ClearCache => "Clear Shader Cache",
            Fix::Restore => "Restore Last Working Settings",
            Fix::Report => "Create Bug Report Zip",
            Fix::Dismiss => "Dismiss",
        }
    }
    pub fn recommended(&self, diag: &CrashDiagnosis) -> bool {
        diag.actions.iter().any(|a| {
            matches!(
                (a, self),
                (CrashAction::SkipFaultingShaders(_), Fix::Skip(_))
                    | (CrashAction::ClearShaderCache, Fix::ClearCache)
                    | (CrashAction::RestoreLastSettings, Fix::Restore)
                    | (CrashAction::CreateBugReport, Fix::Report)
            )
        })
    }
}

pub(crate) fn fixes(diag: &CrashDiagnosis, _nvidia: bool) -> Vec<Fix> {
    let mut out = vec![];
    if !diag.faulting_pipelines.is_empty() {
        out.push(Fix::Skip(diag.faulting_pipelines.clone()));
    }
    out.extend([
        Fix::ClearCache,
        Fix::Restore,
        Fix::Report,
        Fix::Dismiss,
    ]);
    out
}
