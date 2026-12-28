//! Two picture mods by their own author, on unless the player turns them off: real city brands and real car logos.
//! The launcher carries neither. It uses the author's original ZIP (found by its exact SHA-256) and the author's own installer,
//! which builds the patches in `mods/carswap` from the player's copy of the game. The game's files are only read.
//! A switch moves the finished patches in or out of the folder the mod reads, so turning one on again needs no new build.
use crate::{atomic, inside, launch};
use anyhow::{Context, Result, bail, ensure};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{BufRead, BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::atomic::{AtomicBool, Ordering},
};

pub struct Pack {
    id: &'static str,
    pub name: &'static str,
    pub detail: &'static str,
    pub zip: &'static str,
    size: u64,
    hash: &'static str,
    exe: &'static str,
    exe_hash: &'static str,
    /// The installer's own folders below `mods/carswap`.
    record: &'static str,
    partial: &'static str,
    /// Free space the build needs beyond the unpacked ZIP, in GiB (its README).
    space: u64,
}

pub const PACKS: &[Pack] = &[
    Pack {
        id: "city",
        name: "Welcome to Miami",
        detail: "Real brands on signs, shops and billboards",
        zip: "Welcome-to-Miami-1.2.zip",
        size: 603_510_079,
        hash: "8e989a4fa7325cd8235b08a12828c84ec70b566041f42eb167f7b14be598f18f",
        exe: "city-installer.exe",
        exe_hash: "52ee072d960a60d28d4bfcbc1f55b156a795e6306303b46f31030842f488a86d",
        record: "ville-sauvegarde",
        partial: "ville-en-cours",
        space: 12,
    },
    Pack {
        id: "cars",
        name: "Vrais Logos Voitures",
        detail: "Real brand logos and names on 179 vehicles",
        zip: "Vrais-Logos-Voitures-2.2.zip",
        size: 393_507_975,
        hash: "31eab5a2b544530b24d120f112dc6aa5b641501e85d603faf9184b65921c8d7c",
        exe: "logos-installer.exe",
        exe_hash: "66176b852abd142c63dba14397fe0a10bb1debe86d5313121893b2c669705574",
        record: "logos-sauvegarde",
        partial: "logos-en-cours",
        space: 3,
    },
];

const DLL: &str = "mods/carswap.dll";
const DLL_HASH: &str = "2dee2e0162397f319f54e4cab6656ab683b007c8020fe64d5c14687535c102d0";
const FOLDER: &str = "mods/carswap";
const MANAGED: &str = "mods/.managed";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    /// Wanted, but the author's ZIP is not here.
    NoZip,
    /// Wanted, the ZIP is here, the patches are not made yet.
    Ready,
    On,
    Off,
}

fn choice(root: &Path, pack: &Pack) -> PathBuf {
    root.join(MANAGED).join(format!("{}-mod", pack.id))
}
/// Where the finished patches wait while the mod is off.
fn parked(root: &Path, pack: &Pack) -> PathBuf {
    root.join(MANAGED).join(format!("{}-patches", pack.id))
}
fn done(root: &Path, pack: &Pack) -> PathBuf {
    root.join(MANAGED).join(format!("{}-files.json", pack.id))
}
pub fn wanted(root: &Path, pack: &Pack) -> bool {
    !fs::read_to_string(choice(root, pack)).is_ok_and(|s| s.trim() == "off")
}
fn made(root: &Path, pack: &Pack) -> Option<Vec<String>> {
    let names: Vec<String> = serde_json::from_slice(&crate::read(&done(root, pack), 1 << 20).ok()?).ok()?;
    (!names.is_empty() && names.iter().all(|n| patch_name(n))).then_some(names)
}
/// A plain `<name>.carpatch`, never a path.
fn patch_name(name: &str) -> bool {
    name.strip_suffix(".carpatch")
        .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-')))
}

/// The author's ZIP: in the launcher's `mod-packages`, in a `Mods` folder beside the launcher's, or among the downloads.
pub fn find_zip(root: &Path, pack: &Pack) -> Option<PathBuf> {
    let downloads = std::env::var_os("USERPROFILE").map(|p| PathBuf::from(p).join("Downloads"));
    [Some(root.join("mod-packages")), root.parent().map(|p| p.join("Mods")), downloads]
        .into_iter()
        .flatten()
        .map(|d| d.join(pack.zip))
        .find(|p| p.metadata().is_ok_and(|m| m.is_file() && m.len() == pack.size))
}

pub fn state(root: &Path, pack: &Pack) -> State {
    if !wanted(root, pack) {
        State::Off
    } else if made(root, pack).is_some() {
        State::On
    } else if find_zip(root, pack).is_some() {
        State::Ready
    } else {
        State::NoZip
    }
}

/// The next pack to build: wanted, with its ZIP, not made.
pub fn next(root: &Path) -> Option<usize> {
    PACKS.iter().position(|p| state(root, p) == State::Ready)
}

fn move_all(names: &[String], from: &Path, to: &Path) -> Result<()> {
    let waiting: Vec<_> = names.iter().filter(|n| from.join(n).is_file()).collect();
    for n in &waiting {
        ensure!(!to.join(n).try_exists()?, "{n} is there twice");
    }
    if !waiting.is_empty() {
        fs::create_dir_all(to)?;
    }
    for (i, n) in waiting.iter().enumerate() {
        if let Err(e) = fs::rename(from.join(n), to.join(n)) {
            for n in &waiting[..i] {
                let _ = fs::rename(to.join(n), from.join(n));
            }
            return Err(e).with_context(|| format!("Could not move {n}"));
        }
    }
    Ok(())
}

fn hash(path: &Path) -> Result<String> {
    let mut file = fs::File::open(path)?;
    let mut sum = Sha256::new();
    std::io::copy(&mut file, &mut sum)?;
    Ok(format!("{:x}", sum.finalize()))
}

/// Without a patch the mod's program is parked too: it changes the running game, so it only loads when it has something to do.
fn settle(root: &Path) -> Result<()> {
    let active = fs::read_dir(root.join(FOLDER))
        .into_iter()
        .flatten()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().to_ascii_lowercase().ends_with(".carpatch"));
    let dll = inside(root, Path::new(DLL))?;
    let off = root.join(MANAGED).join("carswap.dll");
    if active && !dll.is_file() && off.is_file() {
        fs::rename(off, dll)?;
    } else if !active && dll.is_file() && hash(&dll)? == DLL_HASH {
        // (Only the author's file as it came: another version belongs to the player.)
        fs::create_dir_all(root.join(MANAGED))?;
        let _ = fs::remove_file(&off);
        fs::rename(dll, off)?;
    }
    Ok(())
}

/// Turns a pack on or off. Its patches are kept.
pub fn set(root: &Path, index: usize, on: bool) -> Result<()> {
    let pack = PACKS.get(index).context("Unknown mod")?;
    launch::ensure_idle(root).context("Close the game before changing mods")?;
    let dir = inside(root, Path::new(FOLDER))?;
    if let Some(names) = made(root, pack) {
        let away = parked(root, pack);
        if on { move_all(&names, &away, &dir)? } else { move_all(&names, &dir, &away)? }
    }
    fs::create_dir_all(root.join(MANAGED))?;
    atomic(&choice(root, pack), if on { b"on" } else { b"off" })?;
    settle(root)
}

/// Puts everything where its switch says, after a build that was cut off (power, a killed launcher).
pub fn reconcile(root: &Path) -> Result<()> {
    if !root.join(MANAGED).is_dir() || launch::ensure_idle(root).is_err() {
        return Ok(());
    }
    let dir = inside(root, Path::new(FOLDER))?;
    for entry in fs::read_dir(root.join(MANAGED))?.flatten() {
        if entry.file_name().to_string_lossy().starts_with("build-") && entry.path().is_dir() {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    for pack in PACKS {
        if dir.join(pack.partial).is_dir() {
            let _ = fs::remove_dir_all(dir.join(pack.partial));
        }
        if let Some(names) = made(root, pack) {
            let away = parked(root, pack);
            if wanted(root, pack) { move_all(&names, &away, &dir)? } else { move_all(&names, &dir, &away)? }
        }
    }
    settle(root)
}

/// `[3/41] name` in a line of the installer.
fn step(line: &str) -> Option<(u32, u32)> {
    let (a, b) = line.trim_start().strip_prefix('[')?.split_once(']')?.0.split_once('/')?;
    let (a, b) = (a.parse().ok()?, b.parse().ok()?);
    (a > 0 && a <= b).then_some((a, b))
}

/// Builds a pack with the author's installer. `stop` ends it at once and leaves no half made patches.
pub fn build(root: &Path, index: usize, game: &Path, stop: &AtomicBool, progress: impl Fn(u32, u32)) -> Result<()> {
    let pack = PACKS.get(index).context("Unknown mod")?;
    let zip = find_zip(root, pack).with_context(|| format!("{} is not here", pack.zip))?;
    launch::ensure_idle(root)?;
    let dir = inside(root, Path::new(FOLDER))?;
    ensure!(!dir.join(pack.record).try_exists()?, "{} was installed by hand. Remove it with its Uninstall.bat first", pack.name);
    let free = fs2::available_space(root)?;
    let need = (pack.space << 30) + pack.size;
    ensure!(free >= need, "{} needs {} GB free", pack.name, need.div_ceil(1 << 30));
    let managed = root.join(MANAGED);
    fs::create_dir_all(&managed)?;
    let work = tempfile::Builder::new().prefix("build-").tempdir_in(&managed)?;
    let mut file = fs::File::open(&zip)?;
    let mut sum = Sha256::new();
    copy(&mut file, &mut sum, stop)?;
    ensure!(format!("{:x}", sum.finalize()) == pack.hash, "{} is not the author's original file", pack.zip);
    let mut archive = zip::ZipArchive::new(fs::File::open(&zip)?)?;
    for i in 0..archive.len() {
        let mut entry = archive.by_index(i)?;
        let path = entry.enclosed_name().context("Unsafe archive path")?;
        // One flat folder; the batch files are not needed.
        let Some(name) = path.file_name().filter(|_| entry.is_file()) else { continue };
        if Path::new(name).extension().is_some_and(|e| ["exe", "dll", "pak"].iter().any(|x| e.eq_ignore_ascii_case(x))) {
            copy(&mut entry, &mut fs::File::create_new(work.path().join(name))?, stop)?;
        }
    }
    let exe = work.path().join(pack.exe);
    ensure!(hash(&exe)? == pack.exe_hash, "The installer in {} differs", pack.zip);

    // The other pack waits outside meanwhile: then the installer has nothing to ask about it.
    let aside: Vec<_> = PACKS.iter().filter(|p| p.id != pack.id && wanted(root, p)).filter_map(|p| Some((made(root, p)?, parked(root, p)))).collect();
    let mut result = Ok(());
    for (names, away) in &aside {
        result = result.and_then(|()| move_all(names, &dir, away));
    }
    let result = result.and_then(|()| run(&exe, game, &root.join("mods"), stop, &progress)).and_then(|()| {
        let record: serde_json::Value = serde_json::from_slice(&crate::read(&dir.join(pack.record).join("liste.json"), 1 << 20)?)?;
        let files = record["files"].as_array().context("The installer left no list of its files")?;
        ensure!(files.iter().all(|f| f["saved"] == false), "Another mod's files were replaced");
        let names: Vec<String> = files.iter().filter_map(|f| f["name"].as_str()).filter(|n| patch_name(n)).map(str::to_owned).collect();
        ensure!(!names.is_empty() && names.iter().all(|n| dir.join(n).is_file()), "The installer did not finish");
        atomic(&done(root, pack), &serde_json::to_vec(&names)?)
    });
    // From here on the launcher's own list counts, not the installer's.
    let finished = result.is_ok();
    for name in [pack.partial].into_iter().chain(finished.then_some(pack.record)) {
        let _ = fs::remove_dir_all(dir.join(name));
    }
    for (names, away) in &aside {
        move_all(names, away, &dir)?;
    }
    settle(root)?;
    result
}

fn copy(from: &mut impl Read, to: &mut impl Write, stop: &AtomicBool) -> Result<()> {
    let mut buffer = vec![0; 1 << 20];
    loop {
        ensure!(!stop.load(Ordering::Relaxed), "Stopped");
        let n = from.read(&mut buffer)?;
        if n == 0 {
            return Ok(());
        }
        to.write_all(&buffer[..n])?;
    }
}

fn run(exe: &Path, game: &Path, mods: &Path, stop: &AtomicBool, progress: &impl Fn(u32, u32)) -> Result<()> {
    let mut cmd = Command::new(exe);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_4000); // no window, below normal priority
    }
    cmd.arg("--game").arg(game).arg("--mods").arg(mods);
    let mut child = cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
    // Its only question left is about a different or changed game: no, then nothing is installed.
    child.stdin.take().context("stdin")?.write_all(b"n\n")?;
    let out = child.stdout.take().context("stdout")?;
    let (tx, rx) = std::sync::mpsc::channel();
    let reader = std::thread::spawn(move || {
        for line in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            if tx.send(String::from_utf8_lossy(&line).trim().to_owned()).is_err() {
                break;
            }
        }
    });
    let mut said: Vec<String> = Vec::new();
    let status = loop {
        while let Ok(line) = rx.try_recv() {
            if let Some((n, of)) = step(&line) {
                progress(n, of);
            } else if !line.is_empty() {
                said.push(line);
            }
        }
        if stop.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = reader.join();
            bail!("Stopped");
        }
        if let Some(status) = child.try_wait()? {
            break status;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    };
    let _ = reader.join();
    said.extend(rx.try_iter().filter(|l| !l.is_empty() && step(l).is_none()));
    if said.iter().any(|l| l.contains("Continue anyway?")) {
        bail!("Your game files differ from the version this mod is made for");
    }
    ensure!(status.success(), "{}", said.last().map_or("The mod's installer failed", |s| s));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(root: &Path, index: usize, names: &[&str]) {
        fs::create_dir_all(root.join(FOLDER)).unwrap();
        fs::create_dir_all(root.join(MANAGED)).unwrap();
        for n in names {
            fs::write(root.join(FOLDER).join(n), n).unwrap();
        }
        fs::write(done(root, &PACKS[index]), serde_json::to_vec(names).unwrap()).unwrap();
    }

    #[test]
    fn on_by_default_and_a_switch_keeps_the_patches() {
        let t = tempfile::tempdir().unwrap();
        let root = t.path();
        assert!(PACKS.iter().all(|p| wanted(root, p) && state(root, p) != State::Off));
        fixture(root, 0, &["a_1.carpatch", "b.carpatch"]);
        fixture(root, 1, &["c.carpatch"]);
        fs::write(root.join(FOLDER).join("theirs.carpatch"), "x").unwrap();
        assert_eq!(state(root, &PACKS[0]), State::On);
        set(root, 0, false).unwrap();
        assert_eq!(state(root, &PACKS[0]), State::Off);
        for (n, there) in [("a_1", false), ("b", false), ("c", true), ("theirs", true)] {
            assert_eq!(root.join(FOLDER).join(format!("{n}.carpatch")).is_file(), there, "{n}");
        }
        set(root, 0, false).unwrap();
        set(root, 0, true).unwrap();
        assert_eq!(state(root, &PACKS[0]), State::On);
        assert_eq!(fs::read(root.join(FOLDER).join("a_1.carpatch")).unwrap(), b"a_1.carpatch");
    }

    #[test]
    fn a_changed_program_is_left_alone() {
        let t = tempfile::tempdir().unwrap();
        fixture(t.path(), 1, &["c.carpatch"]);
        fs::write(t.path().join(DLL), "another version").unwrap();
        set(t.path(), 1, false).unwrap();
        assert!(t.path().join(DLL).is_file());
    }

    #[test]
    fn only_plain_names_and_steps_count() {
        assert!(patch_name("marques_off-road.carpatch"));
        for n in ["../x.carpatch", "a\\b.carpatch", ".carpatch", "carswap.dll", "C:x.carpatch"] {
            assert!(!patch_name(n), "{n}");
        }
        assert_eq!(step("  [3/41] marques.carpatch"), Some((3, 41)));
        assert_eq!((step("[0/4] x"), step("[5/4] x"), step("Installed in D:\\x (41 of 41 patches)")), (None, None, None));
    }

    /// With the real ZIP and game: `CITY_MODS_ROOT`, `CITY_MODS_GAME`, `CITY_MODS_PACK`.
    #[test]
    #[ignore = "builds gigabytes from a real game"]
    fn real_build() {
        let (Some(root), Some(game)) = (std::env::var_os("CITY_MODS_ROOT"), std::env::var_os("CITY_MODS_GAME")) else { return };
        let (root, index) = (PathBuf::from(root), std::env::var("CITY_MODS_PACK").map_or(1, |s| s.parse().unwrap()));
        build(&root, index, Path::new(&game), &AtomicBool::new(false), |a, b| println!("{a}/{b}")).unwrap();
        assert_eq!(state(&root, &PACKS[index]), State::On);
        assert!(root.join(DLL).is_file());
        set(&root, index, false).unwrap();
        // The program goes with the last patch.
        let others = PACKS.iter().any(|p| state(&root, p) == State::On);
        assert_eq!(root.join(DLL).is_file(), others);
        set(&root, index, true).unwrap();
        assert!(root.join(DLL).is_file());
    }

    /// After a real build that was cut off: `CITY_MODS_ROOT`.
    #[test]
    #[ignore = "needs a folder with built packs"]
    fn real_reconcile() {
        let Some(root) = std::env::var_os("CITY_MODS_ROOT").map(PathBuf::from) else { return };
        reconcile(&root).unwrap();
        for (i, pack) in PACKS.iter().enumerate() {
            let names = made(&root, pack).unwrap();
            for on in [false, true] {
                set(&root, i, on).unwrap();
                assert!(names.iter().all(|n| root.join(FOLDER).join(n).is_file() == on && parked(&root, pack).join(n).is_file() != on));
            }
            assert!(!root.join(FOLDER).join(pack.partial).exists());
        }
        assert!(root.join(DLL).is_file());
        assert!(!fs::read_dir(root.join(MANAGED)).unwrap().flatten().any(|e| e.file_name().to_string_lossy().starts_with("build-")));
    }
}
