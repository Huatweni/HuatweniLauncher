//! Required renderer, pinned to this launcher release. No game data is downloaded.
use crate::{atomic, inside, launch, lock, pinned};
use anyhow::{Context, Result, ensure};
use std::{fs, path::Path};

const EXE: &str = "bin/huatweni-native.exe";
const PART: &str = "bin/huatweni-native.exe.part";
const RECEIPT: &str = "bin/huatweni-native.json";

#[derive(serde::Deserialize,serde::Serialize,PartialEq,Debug)]
pub struct Manifest {
    pub version: String,
    sha256: String,
    pub size: usize,
    file: String,
}

// Portable installs have no setup receipt. Only remove the exact binaries from
// the 3.0.0 and 3.0.1 archives, never a user's custom build with the same name.
pub fn retire_engines(root: &Path) -> Result<()> {
    const RETIRED: &[(&str, [&str; 2])] = &[
        ("bin/larp.exe", [
            "0e2f51b6703fbd62862baecc99be93aa1e4d2aef9361ea6b647e72f96ad8f0b5",
            "dff7a183513a85c0525da527936b622a76916786d556eef15f4ac65a0af7c274",
        ]),
        ("bin/larp-alderlake.exe", [
            "2bd3b3f7de84d4b9f0fb2aac4ceffa8a4cc888acf1f83c469e4271dd43402c04",
            "df4a88db140c19c3d659238b2f5b286a9e30afe54b1599ae08fddaaf28eee15e",
        ]),
        ("bin/larp-beer-rr.exe", [
            "00c77c8075591b751f9d0940c2691ee090a80698bc2a359a482795f906d7ded8",
            "211b7dc43ae5ffab7ac34c919a631004defbd3540e5459a16746477755a0f2ee",
        ]),
    ];
    if !RETIRED.iter().any(|(name, _)| root.join(name).is_file()) {
        return Ok(());
    }
    let _lock = lock(root, ".launcher-start.lock")?;
    launch::ensure_idle(root)?;
    for (name, hashes) in RETIRED {
        let path = inside(root, Path::new(name))?;
        if path.is_file() && hashes.contains(&crate::discover::sha(&path)?.as_str()) {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

#[test]
fn keep_custom_engine_and_unrelated_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir(root.join("bin"))?;
    fs::write(root.join("bin/larp.exe"), b"custom")?;
    fs::write(root.join("bin/plugin.dll"), b"plugin")?;
    retire_engines(root)?;
    assert_eq!(fs::read(root.join("bin/larp.exe"))?, b"custom");
    assert_eq!(fs::read(root.join("bin/plugin.dll"))?, b"plugin");
    Ok(())
}

pub fn manifest() -> Option<Manifest> {
    let m: Manifest = serde_json::from_str(option_env!("HUATWENI_NATIVE_MANIFEST")?).ok()?;
    (m.version == env!("CARGO_PKG_VERSION") && m.file == "huatweni-native.exe"
        && (1..=1024*1024*1024).contains(&m.size)
        && m.sha256.len() == 64 && m.sha256.bytes().all(|v| v.is_ascii_hexdigit())).then_some(m)
}

pub fn installed(root: &Path) -> bool { root.join(EXE).is_file() }

pub fn current(root: &Path, m: &Manifest) -> bool {
    root.join(EXE).metadata().is_ok_and(|f| f.len() == m.size as u64)
        && crate::read(&root.join(RECEIPT), 4096).ok().and_then(|b| serde_json::from_slice::<Manifest>(&b).ok()).as_ref() == Some(m)
}

pub fn verify(root: &Path) -> Result<Option<fs::File>> {
    let Some(m) = manifest() else {
        ensure!(option_env!("HUATWENI_NATIVE_MANIFEST").is_none(), "Native manifest mismatch. Update needed.");
        return Ok(None); // local source builds support a manually built helper
    };
    ensure!(current(root, &m), "Native renderer update needed. Retry Play.");
    Ok(Some(pinned(&inside(root, Path::new(EXE))?, &m.sha256.to_ascii_lowercase())
        .context("Native renderer changed. Retry Play.")?))
}

pub fn space(root: &Path) -> u64 {
    if crate::saves::home::home(root).join("data/native/render.pack").is_file() { 5 } else { 11 }
}

pub fn ensure_installed(root: &Path) -> Result<()> {
    let Some(m) = manifest() else { return Ok(()) };
    if current(root, &m) && verify(root).is_ok() { return Ok(()); }
    download(root, &m, &super::WinHttpClient)
}

fn download(root: &Path, m: &Manifest, http: &dyn super::HttpClient) -> Result<()> {
    let _lock = lock(root, ".launcher-start.lock")?;
    stop_background(root)?;
    launch::ensure_idle(root)?;
    let dest = inside(root, Path::new(EXE))?;
    let stage = inside(root, Path::new(PART))?;
    let receipt = inside(root, Path::new(RECEIPT))?;
    let hash = m.sha256.to_ascii_lowercase();
    // Larp-More-Better 0.9.0: recover interrupted publication and report both disk figures.
    if dest.metadata().is_ok_and(|f| f.len() == m.size as u64) && pinned(&dest, &hash).is_ok() {
        return atomic(&receipt, &serde_json::to_vec(m)?);
    }
    let needed = (space(root)<<30) + m.size as u64;
    let free = fs2::available_space(crate::saves::home::ready(root)?)?;
    ensure!(fs2::available_space(root)? >= m.size as u64, "Not enough space for the native download");
    ensure!(free >= needed, "Native needs {} MiB free, only {} MiB available.", needed.div_ceil(1<<20), free >> 20);
    if pinned(&stage, &hash).is_err() {
        let url = format!("https://github.com/Huatweni/HuatweniLauncher/releases/download/v{}/{}", m.version, m.file);
        let bytes = super::fetch_pinned(root, &url, &hash, m.size, http).context("The game program could not be downloaded. Check your internet connection and retry Play.")?;
        ensure!(bytes.len() == m.size, "Incomplete native download. Try again.");
        atomic(&stage, &bytes)?;
    }
    ensure!(stage.metadata()?.len() == m.size as u64, "Wrong native component size");
    drop(pinned(&stage, &hash).context("Native download failed verification. Left in quarantine.")?);
    stop_background(root)?;
    launch::ensure_idle(root)?;
    fs::rename(stage, dest)?;
    atomic(&receipt, &serde_json::to_vec(m)?)
}

pub fn remove(root: &Path, converted: bool) -> Result<()> {
    let _lock = lock(root, ".launcher-start.lock")?;
    stop_background(root)?;
    launch::ensure_idle(root)?;
    // Only the generated outputs, never settings, mods or save directories.
    let files: &[&str] = if converted {
        &["data/native/render.pack","data/native/render.pipelines","data/native/tequila-native.exe","data/native/tequila_native.dll"]
    } else { &[EXE, PART, RECEIPT] };
    for name in files {
        let base = if converted { crate::saves::home::home(root) } else { root.to_path_buf() };
        let path = inside(&base, Path::new(name))?;
        if path.try_exists()? { fs::remove_file(path)?; }
    }
    Ok(())
}

/// Only a sharing violation proves a native worker holds the exclusive lock.
/// The file itself survives completion. Never acquire its lock while checking it.
#[cfg(windows)]
pub fn preparing(root: &Path) -> bool {
    use windows::Win32::Foundation::ERROR_SHARING_VIOLATION;
    let home = crate::saves::home::home(root);
    let Ok(dir) = inside(&home, Path::new("data/native")) else { return false };
    let lock = dir.join("preparing.lock");
    crate::no_link(&lock).is_ok() && fs::File::open(lock)
        .is_err_and(|e| e.raw_os_error() == Some(ERROR_SHARING_VIOLATION.0 as i32))
}

#[cfg(not(windows))]
pub fn preparing(_: &Path) -> bool { false }

/// Signal without waiting on the UI thread. The worker removes its own signal.
pub fn request_stop(root: &Path) -> Result<()> {
    if preparing(root) {
        let home = crate::saves::home::home(root);
        atomic(&inside(&home, Path::new("data/native/preparing.stop"))?, b"")?;
    }
    Ok(())
}

pub fn stop_background(root: &Path) -> Result<()> {
    use std::time::{Duration, Instant};
    if !preparing(root) { return Ok(()); }
    request_stop(root)?;
    let start = Instant::now();
    while preparing(root) {
        ensure!(start.elapsed() < Duration::from_secs(15), "Background shader preparation is still stopping. Please retry.");
        std::thread::sleep(Duration::from_millis(100));
    }
    let home = crate::saves::home::home(root);
    let _ = fs::remove_file(inside(&home, Path::new("data/native/preparing.stop"))?);
    Ok(())
}

#[test]
fn quarantines_bad_download_and_retries_without_touching_saves() -> Result<()> {
    struct Mock(&'static [u8]);
    impl super::HttpClient for Mock {
        fn get_bytes(&self, url: &str, _: usize) -> Result<Vec<u8>> {
            assert!(url.starts_with("https://github.com/Huatweni/"));
            Ok(self.0.to_vec())
        }
    }
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    fs::create_dir(root.join("bin"))?;
    fs::create_dir_all(root.join("data/native"))?;
    assert!(!installed(root));
    fs::write(root.join("data/native/render.pack"), b"pack")?;
    fs::write(root.join("data/native/save"), b"keep")?;
    let m = Manifest { version:"1".into(), file:"huatweni-native.exe".into(), size:3,
        sha256:"ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad".into() };
    assert!(download(root,&m,&Mock(b"bad")).is_err());
    assert!(!installed(root));
    fs::write(root.join(EXE), b"old")?;
    assert!(download(root,&m,&Mock(b"bad")).is_err());
    assert_eq!(fs::read(root.join(EXE))?,b"old");
    download(root,&m,&Mock(b"abc"))?;
    assert!(current(root,&m));
    remove(root,false)?;
    assert!(root.join("data/native/render.pack").exists());
    remove(root,true)?;
    assert!(root.join("data/native/save").exists());
    Ok(())
}
