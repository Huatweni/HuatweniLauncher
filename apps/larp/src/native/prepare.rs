//! The pipelines made before play: the game's program once more, told to compile everything it lacks and to end (`LARP_PC_RENDER_COMPILE`;
//! `native/docs/PC_RENDER.md`, "Pipelines before play"). It has to be that program at that path, for Windows keeps half of the work for the path alone.
//!
//! How far it is stands in a page of memory it shares with the process that started it ([`Sheet`]), here with `tequila native-prepare`, which prints
//! it for the window. Whoever ends that, ends the compiling: what is made is kept, and the next time goes on there.
//!
//! **Behind the game and not beside it**: the files of what is kept have one writer, so a game that runs beside the compiling would keep nothing. After
//! "Play now", and after a first session that had no list of pipelines yet (before that one only what needs no list is made), `tequila native-later` therefore waits until the game is closed, goes on at idle priority without a window, and gives way to the next
//! start ([`stop_later`]). From Darner's `native/prepare.rs` (GPL-3.0-or-later).

use std::fs::{File, OpenOptions};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU8, AtomicU32, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail};
use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, INVALID_HANDLE_VALUE, WAIT_TIMEOUT};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::System::Memory::{
    CreateFileMappingW, FILE_MAP_READ, FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, MapViewOfFile, PAGE_READWRITE, UnmapViewOfFile,
};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject};

use super::window::{PIPELINES, STEPS_DONE, step_line};

/// Says for which card, driver, runtime and programs everything was made.
const DONE: &str = "prepared.txt";
/// Held open by the process that makes the rest behind the game, and the file that asks it to stop.
const LOCK: &str = "preparing.lock";
const STOP: &str = "preparing.stop";
const STATUS: &str = "preparing.status";
const BACKGROUND: &str = "HUATWENI_BACKGROUND_PREPARE";
const LAUNCHER: &str = "HUATWENI_LAUNCHER_PID";
const BACKGROUND_GRACE: Duration = Duration::from_secs(1);
const CHECK: Duration = Duration::from_millis(100);

fn enabled(value: Option<&str>) -> bool {
    value.map(str::trim) != Some("0")
}

pub(super) fn background_enabled() -> bool {
    enabled(std::env::var(BACKGROUND).ok().as_deref())
}

/// Keep one handle to the GUI for the entire job. A PID supplied by a
/// launcher that has already gone away must never start unattended work.
struct Background {
    stop: PathBuf,
    status: PathBuf,
    launcher: Option<Handle>,
    last: std::cell::Cell<Option<Instant>>,
    _lock: File,
}

impl Background {
    fn begin(folder: &Path, pid: Option<&str>) -> Option<Self> {
        let lock = held(&folder.join(LOCK))?;
        let status = folder.join(STATUS);
        let _ = std::fs::remove_file(&status);
        let launcher = if let Some(pid) = pid {
            // SAFETY: synchronization only, with no inheritance.
            let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid.parse().ok()?) };
            if handle.is_null() {
                return None;
            }
            Some(Handle(handle))
        } else {
            None
        };
        Some(Self { stop: folder.join(STOP), status, launcher, last: Default::default(), _lock: lock })
    }

    fn wait(&self, time: Duration) -> bool {
        if self.stop.exists() {
            return false;
        }
        if let Some(process) = &self.launcher {
            // SAFETY: the handle stays open throughout the wait.
            if unsafe { WaitForSingleObject(process.0, time.as_millis() as u32) } != WAIT_TIMEOUT {
                return false;
            }
        } else {
            std::thread::sleep(time);
        }
        !self.stop.exists()
    }

    fn report(&self, far: Far) {
        if self.last.get().is_some_and(|last| last.elapsed() < Duration::from_secs(1)) {
            return;
        }
        self.last.set(Some(Instant::now()));
        let line = format!("v1 {} {} {}\n", std::process::id(), far.done.min(far.work), far.work);
        if let Err(e) = super::put(&self.status, line.as_bytes()) {
            tracing::warn!("pipeline progress could not be written: {e}");
        }
    }
}

impl Drop for Background {
    fn drop(&mut self) {
        // Still holding the lock, so neither file can belong to a newer job.
        let _ = std::fs::remove_file(&self.status);
        let _ = std::fs::remove_file(&self.stop);
    }
}
/// The lists of the engine's pipelines in the cache: what the native program saw it create, and the classic version.
const LISTS: [&str; 2] = ["pipelines/pc/created.bin", "pipelines/created-pipelines.bin"];
/// Huatweni's Launcher keeps the classic version's cache elsewhere: its list, which has the same format.
const CLASSIC: &str = "HUATWENI_CLASSIC_PIPELINES";
/// Tells the program that compiles to make only what is known to be drawn with (`drawn`; `native/`'s `render/prepare.rs`).
const SET: &str = "HUATWENI_PREPARE";
/// What they grow by in a session that met something new here and there; the program itself sees to that much (some 600 bytes a pipeline).
pub(super) const LITTLE: u64 = 512 << 10;
/// What it takes on the cache's disk.
const ROOM: u64 = 3 << 30;
/// Ended normally, and something is still missing.
const NOT_ALL: i32 = 3;
/// How long the compiler has to end what it has begun; and until the first number comes, how long nothing may be heard (`native/`'s `prepare.rs`).
const PATIENCE: Duration = Duration::from_secs(12);
const SILENT: Duration = Duration::from_secs(120);
const LOOK: Duration = Duration::from_millis(200);

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const IDLE_PRIORITY_CLASS: u32 = 0x40;

/// Whether `LARP_STEADY_INDIRECT_LIGHT` asks for the pack's own indirect-light shader (`0` or `off`),
/// matching `tequila_pc::render::renewed::light_stays`.
fn steady_light_key() -> &'static str {
    let off = std::env::var("LARP_STEADY_INDIRECT_LIGHT")
        .is_ok_and(|v| {
            let s = v.trim();
            s == "0" || s.eq_ignore_ascii_case("off")
        });
    if off { "steady=0" } else { "steady=1" }
}

/// What the pipelines are made for.
fn name(card: &str, folder: &Path) -> String {
    let file = |name: &str| {
        let is = std::fs::metadata(folder.join(name)).ok();
        let time = is.as_ref().and_then(|m| m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
        format!("{} {time}", is.map_or(0, |m| m.len()))
    };
    let of = [card, &folder.to_string_lossy(), &file("render.pack"), &file("render.pipelines"), &file("D3D12/D3D12Core.dll"), steady_light_key()].join("\n");
    blake3::hash(of.as_bytes()).to_hex().to_string()
}

/// One round of compiling.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Job {
    pub(super) program: PathBuf,
    /// 1: all of the processor's threads but two.
    pub(super) threads: usize,
    pub(super) log: Option<PathBuf>,
    /// The card and its driver ([`super::card`]).
    pub(super) card: String,
    pub(super) cache: PathBuf,
}

impl Job {
    fn folder(&self) -> &Path {
        self.program.parent().unwrap_or(Path::new("."))
    }

    /// `tequila <what>` with this job. The other half is [`Self::read`].
    pub(super) fn command(&self, what: &str) -> Result<Command> {
        let mut other = Command::new(std::env::current_exe()?);
        other.arg(what).arg(&self.program).arg(self.threads.to_string()).arg(self.log.as_deref().unwrap_or(Path::new("-"))).arg(&self.card).arg(&self.cache);
        Ok(other)
    }

    pub(super) fn read(given: &[PathBuf]) -> Result<Job> {
        let [program, threads, log, card, cache] = given else { bail!("not such a job: {given:?}") };
        Ok(Job {
            program: program.clone(),
            threads: threads.to_string_lossy().parse().context("the number of threads")?,
            log: (log != Path::new("-")).then(|| log.clone()),
            card: card.to_string_lossy().into_owned(),
            cache: cache.clone(),
        })
    }

    fn lists(&self) -> impl Iterator<Item = u64> {
        let all = [self.folder().join(super::making::LIST)].into_iter().chain(lists_in(&self.cache));
        all.map(|list| std::fs::metadata(list).map_or(0, |m| m.len()))
    }

    /// Whether anybody knows what the engine creates. (A list begins with eight bytes that say what it is.)
    pub(super) fn has_list(&self) -> bool {
        self.lists().any(|bytes| bytes > 8)
    }

    /// (Somebody may have emptied the cache since. The game's program looks closer by itself.)
    pub(super) fn is_done(&self) -> bool {
        let note = std::fs::read_to_string(self.folder().join(DONE)).unwrap_or_default();
        let known = note.trim().split_once(' ').filter(|(of, _)| *of == name(&self.card, self.folder())).and_then(|(_, bytes)| bytes.parse::<u64>().ok());
        known.is_some_and(|bytes| self.lists().sum::<u64>() <= bytes + LITTLE)
            && std::fs::metadata(self.cache.join("pipelines/pc/pipelines.list")).is_ok_and(|list| list.len() > 0)
    }

    pub(super) fn no_room(&self) -> Option<String> {
        std::fs::create_dir_all(&self.cache).ok()?;
        super::room_for(&self.cache, ROOM, "them").err().map(|why| why.to_string())
    }

    /// Only what this PC and others were seen to draw with is made before play, a fifth of the whole; the rest goes on behind the game. (`HUATWENI_PREPARE=all`:
    /// everything, as Tequila has it.)
    ///
    /// `tequila native-prepare`. Without a list of pipelines it has done its work when what needs none is made (`native/`'s `prepare.rs`); that is not
    /// everything, so nothing is written down of it.
    pub(super) fn before_play(&self) -> Result<i32> {
        let last = std::cell::Cell::new(Far::default());
        let set = std::env::var(SET).unwrap_or_else(|_| "drawn".into());
        let whole = self.compile(None, &set, &|far| {
            last.set(far);
            let Far { missing, made, work, done, .. } = far;
            println!("{}", step_line(1, 1, PIPELINES, (done.into(), work.into()), (missing > 0).then_some((made.into(), missing.into()))));
            true
        })?;
        let over = whole || last.get().all_made();
        if over {
            println!("{STEPS_DONE}");
        }
        Ok(if over { 0 } else { NOT_ALL })
    }

    /// `tequila native-later`.
    pub(super) fn behind_the_game(&self) -> Result<i32> {
        if !background_enabled() {
            return Ok(0);
        }
        let pid = std::env::var(LAUNCHER).ok();
        let Some(background) = Background::begin(self.folder(), pid.as_deref()) else { return Ok(0) };
        // The game may start itself again: it is closed when nothing has run for a while.
        let mut closed = None::<Instant>;
        while closed.is_none_or(|since| since.elapsed() < Duration::from_secs(10)) {
            if !background.wait(CHECK) {
                return Ok(0);
            }
            closed = if super::runs(&self.program) { None } else { closed.or_else(|| Some(Instant::now())) };
        }
        background.report(Far::default());
        // (`LARP_GAME_DIR`: as the game's program was given it.)
        let game = PathBuf::from(std::env::var_os("LARP_GAME_DIR").unwrap_or_default()).join(super::GAME);
        super::make_list(self.folder(), &game, &lists_in(&self.cache));
        if !background.wait(Duration::ZERO) || !self.has_list() || self.no_room().is_some() {
            return Ok(NOT_ALL);
        }
        // (Half of the processor: whoever has closed the game may be at something else, and the fans need not say so.)
        let threads = if self.threads == 1 { (std::thread::available_parallelism().map_or(4, |n| n.get()) / 2).max(2) } else { self.threads };
        let job = Job { threads, ..self.clone() };
        Ok(if job.compile(Some(&background), "all", &|far| { background.report(far); true })? { 0 } else { NOT_ALL })
    }

    /// Has everything compiled that is missing; whether nothing is, afterwards, which is written down then.
    fn compile(&self, background: Option<&Background>, set: &str, look: &dyn Fn(Far) -> bool) -> Result<bool> {
        let priority = if background.is_some() { IDLE_PRIORITY_CLASS } else { 0 };
        let mut other = Command::new(&self.program);
        other.current_dir(self.folder()).env("LARP_PC_RENDER_COMPILE", self.threads.to_string()).env(SET, set);
        match &self.log {
            Some(log) => other.env("LARP_LOG_FILE", log),
            None => other.env_remove("LARP_LOG_FILE"),
        };
        other.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(CREATE_NO_WINDOW | priority);
        let of = format!("{} {}", name(&self.card, self.folder()), self.lists().sum::<u64>());
        let whole = with_sheet(other, background, look)?;
        if whole {
            super::put(&self.folder().join(DONE), of.as_bytes())?;
        }
        Ok(whole)
    }
}

/// The lists there may be of what the engine creates: the native version's and the classic one's in the cache, and the one the launcher names.
pub(super) fn lists_in(cache: &Path) -> Vec<PathBuf> {
    let named = std::env::var_os(CLASSIC).map(PathBuf::from).filter(|list| list.is_absolute());
    LISTS.map(|list| cache.join(list)).into_iter().chain(named).collect()
}

/// Starts it without a window, and with a life of its own: outside the launcher's job, which ends whatever is left in it when this process is gone. (A
/// job that lets nobody out refuses that; then it lives as long as the job.)
pub(super) fn alone(other: &mut Command) -> std::io::Result<std::process::Child> {
    const CREATE_BREAKAWAY_FROM_JOB: u32 = 0x0100_0000;
    let flags = CREATE_NO_WINDOW | IDLE_PRIORITY_CLASS;
    other.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).env_remove("LARP_LOG_FILE");
    other.creation_flags(flags | CREATE_BREAKAWAY_FROM_JOB).spawn().or_else(|_| other.creation_flags(flags).spawn())
}

/// The file, open for nobody else until it is dropped.
fn held(file: &Path) -> Option<File> {
    OpenOptions::new().write(true).create(true).truncate(false).share_mode(0).open(file).ok()
}

/// Has the process that works behind the last game stop, if there is one, and waits for it.
pub(super) fn stop_later(folder: &Path) {
    let (lock, stop) = (folder.join(LOCK), folder.join(STOP));
    let clean = || {
        let _ = std::fs::remove_file(folder.join(STATUS));
        let _ = std::fs::remove_file(&stop);
    };
    if !lock.exists() {
        clean();
        return;
    }
    if let Some(_idle) = held(&lock) {
        clean();
        return;
    }
    println!("native         pipelines are being made in the background: that stops now");
    if std::fs::write(&stop, b"").is_err() {
        return;
    }
    let began = Instant::now();
    while began.elapsed() < PATIENCE + Duration::from_secs(5) {
        if let Some(_idle) = held(&lock) {
            clean();
            return;
        }
        std::thread::sleep(CHECK);
    }
}

// ---- What the two processes tell each other ----------------------------------------------------------------------------------------------

/// How far it is: how many pipelines were looked at, how many are missing and made, and the same two by what they cost.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Far {
    looked: u32,
    missing: u32,
    made: u32,
    work: u32,
    done: u32,
    /// Work required before play and how many of those pipelines are still missing.
    early: u32,
    first: u32,
}

impl Far {
    /// It has looked, and all it found missing is done.
    fn all_made(self) -> bool {
        self.looked > 0 && self.made == self.missing
    }
}

/// The page as `native/`'s `render/prepare.rs` has it: both have to be the same.
#[repr(C)]
struct Sheet {
    /// [`Far`], in its order.
    far: [AtomicU32; 7],
    stop: AtomicU32,
    whole: AtomicU32,
    /// The names of the driver's files, which the game's program asks for itself.
    len: AtomicU32,
    text: [AtomicU8; (16 << 10) - 4],
    /// What of [`Far::early`] is done. Only the program itself asks for it: `done` says it here while that is what counts.
    early_done: AtomicU32,
}

/// Where the program looks for the page's handle and that of the process that started it.
const SHARED: &str = "TEQUILA_SHARED";

struct Handle(HANDLE);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: ours, once.
        unsafe { CloseHandle(self.0) };
    }
}

struct Shared {
    memory: Handle,
    at: *const Sheet,
}

impl Shared {
    fn new() -> Result<Shared> {
        let inherited = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: std::ptr::null_mut(), bInheritHandle: 1 };
        // SAFETY: a plain creation: memory without a file or a name, all noughts.
        let memory = unsafe { CreateFileMappingW(INVALID_HANDLE_VALUE, &inherited, PAGE_READWRITE, 0, size_of::<Sheet>() as u32, std::ptr::null()) };
        if memory.is_null() {
            return Err(std::io::Error::last_os_error()).context("memory for two processes");
        }
        let memory = Handle(memory);
        // SAFETY: a view of all of it.
        let at = unsafe { MapViewOfFile(memory.0, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, size_of::<Sheet>()) }.Value;
        if at.is_null() {
            return Err(std::io::Error::last_os_error()).context("memory for two processes");
        }
        Ok(Shared { memory, at: at.cast() })
    }

    fn sheet(&self) -> &Sheet {
        // SAFETY: a view as large as a sheet, there as long as this; it is all atomics, for which any bytes will do.
        unsafe { &*self.at }
    }

    fn far(&self) -> Far {
        let [looked, missing, made, work, done, early, first] = std::array::from_fn(|i| self.sheet().far[i].load(Ordering::Acquire));
        Far { looked, missing, made, work, done, early, first }
    }
}

impl Drop for Shared {
    fn drop(&mut self) {
        // SAFETY: the view made in `new`, once.
        unsafe { UnmapViewOfFile(MEMORY_MAPPED_VIEW_ADDRESS { Value: self.at.cast_mut().cast() }) };
    }
}

/// Runs the process that compiles to its end. `look` hears what is new and says whether to go on (it is asked again and again). Whether nothing is missing then.
fn with_sheet(mut other: Command, background: Option<&Background>, look: &dyn Fn(Far) -> bool) -> Result<bool> {
    let shared = Shared::new()?;
    // SAFETY: a handle of this process that says no more than whether it still runs; one started from here on can have it.
    let own = Handle(unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 1, std::process::id()) });
    if own.0.is_null() {
        return Err(std::io::Error::last_os_error()).context("a handle of this process");
    }
    other.env(SHARED, format!("{},{}", shared.memory.0 as usize, own.0 as usize));
    if background.is_some_and(|job| !job.wait(Duration::ZERO)) {
        return Ok(false);
    }
    let mut other = other.spawn().context("starting the program that makes the pipelines")?;
    // Close the compiler too if its supervisor exits unexpectedly.
    let _bound = if background.is_some() {
        match super::follow::Bound::new(&other) {
            Ok(bound) => Some(bound),
            Err(error) => {
                let _ = other.kill();
                let _ = other.wait();
                return Err(error).context("tying the background compiler to its supervisor");
            }
        }
    } else {
        None
    };
    let grace = if background.is_some() { BACKGROUND_GRACE } else { PATIENCE };
    let (mut last, mut heard, mut stopped, mut hung) = (None, Instant::now(), None::<Instant>, false);
    let ended = loop {
        if let Some(ended) = other.try_wait()? {
            break ended;
        }
        let far = shared.far();
        if last != Some(far) {
            (last, heard) = (Some(far), Instant::now());
        }
        let proceed = look(far);
        if stopped.is_none() && (!proceed || background.is_some_and(|job| !job.wait(CHECK))) {
            shared.sheet().stop.store(1, Ordering::Release);
            stopped = Some(Instant::now());
        }
        hung |= far.missing == 0 && heard.elapsed() > SILENT;
        if hung || stopped.is_some_and(|since| since.elapsed() >= grace) {
            let _ = other.kill();
            break other.wait()?;
        }
        if background.is_none() {
            std::thread::sleep(LOOK);
        } else if stopped.is_some() {
            std::thread::sleep(CHECK);
        }
    };
    look(shared.far());
    if hung {
        bail!("nothing was heard of the program that makes the pipelines for {} s", SILENT.as_secs());
    }
    if !ended.success() && stopped.is_none() {
        bail!("the program that makes the pipelines ended with {ended}");
    }
    Ok(shared.sheet().whole.load(Ordering::Acquire) != 0)
}

#[cfg(test)]
mod tests {
    use super::super::tests::Scratch;
    use super::*;
    use std::cell::RefCell;

    fn job(at: &Path) -> Job {
        Job { program: at.join("native/huatweni.exe"), threads: 9, log: None, card: "card one".into(), cache: at.join("cache") }
    }

    #[test]
    fn the_shared_page_matches_the_native_compiler() {
        use std::mem::offset_of;

        assert_eq!(offset_of!(Sheet, far), 0);
        assert_eq!(offset_of!(Sheet, stop), 28);
        assert_eq!(offset_of!(Sheet, whole), 32);
        assert_eq!(offset_of!(Sheet, len), 36);
        assert_eq!(offset_of!(Sheet, text), 40);
        assert_eq!(size_of::<Sheet>(), 40 + (16 << 10));
    }

    #[test]
    fn a_job_comes_through_the_command_line() {
        for log in [None, Some(PathBuf::from("C:/logs/a b.log"))] {
            let job = Job { log, ..job(Path::new("C:/games")) };
            let given: Vec<_> = job.command("native-later").unwrap().get_args().skip(1).map(PathBuf::from).collect();
            assert_eq!(Job::read(&given).unwrap(), job);
        }
        assert!(Job::read(&[]).is_err());
    }

    #[test]
    fn done_is_for_this_card_and_these_files_and_an_empty_cache_is_not() {
        let at = Scratch::new("done");
        let (job, folder) = (job(&at.0), at.0.join("native"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::create_dir_all(at.0.join("cache/pipelines/pc")).unwrap();
        assert!(!job.has_list());
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1").unwrap();
        assert!(!job.has_list());
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1 and more").unwrap();
        assert!(job.has_list());
        std::fs::write(folder.join(DONE), format!("{} 17", name("card one", &folder))).unwrap();
        assert!(!job.is_done());
        std::fs::write(at.0.join("cache/pipelines/pc/pipelines.list"), b"x").unwrap();
        assert!(job.is_done());
        // A session that met a few more changes nothing; the first one, which met them all, does.
        std::fs::write(at.0.join("cache").join(LISTS[0]), vec![0; 100 << 10]).unwrap();
        assert!(job.is_done());
        std::fs::write(at.0.join("cache").join(LISTS[0]), vec![0; 1 << 20]).unwrap();
        assert!(!job.is_done());
        std::fs::write(at.0.join("cache").join(LISTS[0]), b"VICPSOS1 and more").unwrap();
        assert!(!Job { card: "card two".into(), ..job }.is_done());
        let before = name("card", &folder);
        assert_eq!(before, name("card", &folder));
        assert_ne!(before, name("card, driver 2", &folder));
        std::fs::write(folder.join("render.pack"), b"x").unwrap();
        assert_ne!(before, name("card", &folder));
    }

    /// The other process of the test below: this test program once more, which does what the game's does with the page.
    #[test]
    fn stands_in_for_the_program_that_compiles() {
        let Ok(how) = std::env::var("TEQUILA_TEST_COMPILES") else { return };
        if how == "stuck" {
            std::thread::sleep(Duration::from_secs(8));
            return;
        }
        let handle = std::env::var(SHARED).unwrap().split_once(',').unwrap().0.parse::<usize>().unwrap();
        // SAFETY: the handle this process inherited, and a view of all of it.
        let sheet = unsafe { &*MapViewOfFile(handle as HANDLE, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, size_of::<Sheet>()).Value.cast::<Sheet>() };
        for made in 0..=4 {
            [100, 4, made, 40, made * 10, 20, 2u32.saturating_sub(made)].iter().zip(&sheet.far).for_each(|(n, to)| to.store(*n, Ordering::Release));
            std::thread::sleep(Duration::from_millis(500));
            if sheet.stop.load(Ordering::Acquire) != 0 {
                return;
            }
        }
        assert_ne!(how, "fails");
        sheet.whole.store(1, Ordering::Release);
    }

    #[test]
    fn a_start_without_a_list_is_through_when_all_it_found_is_made() {
        let far = |looked, missing, made| Far { looked, missing, made, ..Far::default() };
        assert!(far(9, 9, 9).all_made() && far(9, 0, 0).all_made());
        // Broken off, or ended before it had looked.
        assert!(!far(9, 9, 8).all_made() && !far(0, 0, 0).all_made());
    }

    fn other(how: &str) -> Command {
        let mut other = Command::new(std::env::current_exe().unwrap());
        other.args(["--exact", "native::prepare::tests::stands_in_for_the_program_that_compiles"]).env("TEQUILA_TEST_COMPILES", how);
        other.stdout(Stdio::null()).stderr(Stdio::null());
        other
    }

    #[test]
    fn background_setting_and_stale_status() {
        assert!(!enabled(Some("0")));
        assert!(enabled(None) && enabled(Some("1")));
        let at = Scratch::new("status");
        let status = at.0.join(STATUS);
        std::fs::write(&status, "v1 1 4 5").unwrap();
        std::fs::write(at.0.join(STOP), "").unwrap();
        std::fs::write(at.0.join(LOCK), "").unwrap();
        stop_later(&at.0);
        assert!(!status.exists() && !at.0.join(STOP).exists());
        assert!(Background::begin(&at.0, Some("0")).is_none());
        let bg = Background::begin(&at.0, None).unwrap();
        assert!(Background::begin(&at.0, None).is_none());
        bg.report(Far { done: 17, work: 50, ..Far::default() });
        bg.report(Far::default());
        assert_eq!(std::fs::read_to_string(&status).unwrap(), format!("v1 {} 17 50\n", std::process::id()));
        std::fs::write(at.0.join(STOP), "").unwrap();
        drop(bg);
        assert!(!status.exists() && !at.0.join(STOP).exists());
        assert!(held(&at.0.join(LOCK)).is_some());
    }

    #[test]
    fn background_stops_with_launcher_or_stop_button_even_for_a_stuck_compiler() {
        for close in [true, false] {
            let at = Scratch::new("stop-compiler");
            let gui = RefCell::new(other("stuck").spawn().unwrap());
            let bg = Background::begin(&at.0, Some(&gui.borrow().id().to_string())).unwrap();
            let requested = std::cell::Cell::new(None);
            let result = with_sheet(other(if close { "all" } else { "stuck" }), Some(&bg), &|far| {
                if requested.get().is_none() && (!close || far.looked != 0) {
                    requested.set(Some(Instant::now()));
                    if close {
                        gui.borrow_mut().kill().unwrap();
                    } else {
                        std::fs::write(at.0.join(STOP), "").unwrap();
                    }
                }
                true
            });
            let elapsed = requested.get().map(|start| start.elapsed());
            let mut gui = gui.into_inner();
            let _ = gui.kill();
            gui.wait().unwrap();
            assert!(!result.unwrap());
            assert!(elapsed.unwrap() < Duration::from_secs(2), "close={close} took {elapsed:?}");
            assert!(!bg.wait(Duration::ZERO));
        }
    }

    #[test]
    fn the_other_process_says_how_far_it_is_and_stops_when_asked() {
        let heard = RefCell::new(Vec::new());
        assert!(with_sheet(other("all"), None, &|far| (heard.borrow_mut().push(far), true).1).unwrap());
        assert_eq!(heard.borrow().last(), Some(&Far { looked: 100, missing: 4, made: 4, work: 40, done: 40, early: 20, first: 0 }));
        assert!(heard.borrow().iter().any(|far| far.made == 2));
        assert!(!with_sheet(other("all"), None, &|far| far.made < 1).unwrap());
        assert!(with_sheet(other("fails"), None, &|_| true).is_err());
    }

    /// The two processes are two programs, each with its own idea of the page. (Tequila 0.7.1 has five numbers here and seven there: nobody heard that it
    /// was to stop, or that everything was made.)
    #[test]
    fn both_programs_mean_the_same_page() {
        let there = include_str!("../../../../native/crates/tequila-pc/src/render/prepare.rs");
        let page = |text: &str| {
            let body = text.split_once("struct Sheet {").unwrap().1.split_once("\n}").unwrap().0;
            body.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with("//")).map(str::to_owned).collect::<Vec<_>>()
        };
        assert_eq!(page(there), page(include_str!("prepare.rs")));
        // (The program itself has one number more of its own, which lies behind the text.)
        assert!(there.contains("Far { looked, missing, made, work, done, early, early_done, first }"));
        assert!(include_str!("prepare.rs").contains("Far { looked, missing, made, work, done, early, first }"));
        assert!(there.contains("self.far.iter().zip([looked, missing, made, work, done, early, first])"));
    }

    #[test]
    fn the_next_start_has_the_one_in_the_background_stop() {
        let at = Scratch::new("later");
        let folder = at.0.clone();
        stop_later(&folder);
        let lock = held(&folder.join(LOCK)).unwrap();
        assert!(held(&folder.join(LOCK)).is_none());
        let stop = folder.join(STOP);
        let other = std::thread::spawn(move || {
            while !stop.exists() {
                std::thread::sleep(Duration::from_millis(20));
            }
            drop(lock);
        });
        stop_later(&folder);
        other.join().unwrap();
        assert!(held(&folder.join(LOCK)).is_some() && !folder.join(STOP).exists());
    }
}
