//! Startup migration. No receipt is published until all selected files are
//! usable. Existing destination files always win, except for the separately
//! reconciled save sets (which retain both versions).
use super::*;
use sha2::{Digest, Sha256};

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

/// Bytes the first start has to bring over, and how many of them are there.
static TOTAL: AtomicU64 = AtomicU64::new(0);
static DONE: AtomicU64 = AtomicU64::new(0);
/// Kept free on the drive when the caches come along.
const SPARE: u64 = 2 << 30;
/// What lies beside the launcher and is the player's own. Setup into another folder would leave it behind.
const OWN: [&str; 8] = [
    "presets",
    "themes",
    "sfx",
    "keybinds",
    "mods/HuatweniMenu/settings.ini",
    "mods/HuatweniMenu/state.ini",
    "mods/HuatweniMenu/outfits.ini",
    "mods/HuatweniMenu/restore_point.ini",
];

/// (done, all) of a first start under way.
pub fn progress() -> (u64, u64) {
    let all = TOTAL.load(Relaxed);
    (DONE.load(Relaxed).min(all), all)
}

fn size(path: &Path) -> u64 {
    let Ok(meta) = fs::symlink_metadata(path) else { return 0 };
    if !meta.is_dir() {
        return if meta.is_file() { meta.len() } else { 0 };
    }
    fs::read_dir(path).map_or(0, |all| all.flatten().map(|e| size(&e.path())).sum())
}

/// `PreviousDir` is the folder Setup replaced by another one, `InstallDir` the present one.
#[cfg(windows)]
fn registered(name: &str) -> Option<PathBuf> {
    use std::os::windows::ffi::OsStringExt;
    use windows::{Win32::System::Registry::*, core::w};
    let mut buf = vec![0u16; 32768];
    let mut bytes = (buf.len() * 2) as u32;
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Huatweni\\Launcher"),
            &windows::core::HSTRING::from(name),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut bytes),
        )
        .ok()
        .ok()?;
    }
    Some(OsString::from_wide(&buf[..(bytes as usize / 2).saturating_sub(1)]).into())
}

/// Whether [`initialize`] has everything brought over already.
pub fn initialized(root: &Path) -> bool {
    let home = home(root);
    home == root || home.join(".v3-imported").is_file()
}

/// Another start of the launcher may be at it: that one is waited for, and then there is nothing left to do.
fn turn(dst: &Path, receipt: &Path) -> Result<Option<fs::File>> {
    for _ in 0..3000 {
        if receipt.is_file() {
            return Ok(None);
        }
        if let Ok(guard) = crate::lock(dst, ".huatweni-saves.lock") {
            return Ok((!receipt.is_file()).then_some(guard));
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    bail!("Another Huatweni Launcher is still moving your settings and saves. Close it and try again.")
}

pub fn initialize(root: &Path) -> Result<()> {
    let dst = ready(root)?;
    if dst == root {
        return Ok(());
    }
    crate::no_link(&dst)?;
    let receipt = dst.join(".v3-imported");
    if receipt.is_file() {
        return Ok(());
    }
    let Some(_guard) = turn(&dst, &receipt)? else { return Ok(()) };
    let isolated = std::env::var_os(OVERRIDE).is_some_and(|s| !s.is_empty());
    let mut sources = vec![root.to_path_buf()];
    if !isolated {
        let old = dst.with_file_name("HuatwenisLauncher");
        if old.is_dir() {
            crate::no_link(&old)?;
            sources.insert(0, old);
        }
        let previous = std::env::var_os("HUATWENI_IMPORT_FROM").map(PathBuf::from);
        #[cfg(windows)]
        let previous = previous
            .or_else(|| registered("PreviousDir").filter(|p| p.join("huatweni-launcher.exe").is_file()))
            .or_else(|| registered("InstallDir"));
        if let Some(p) = previous.filter(|p| {
            p.is_absolute()
                && p.join("huatweni-launcher.exe").is_file()
                && !p.join(PORTABLE).exists()
                && p != root
                && p != &dst
        }) {
            own_files(&p, root)?;
            sources.push(p);
        }
    }
    // The caches only where the drive takes them: they can be made again, settings and saves cannot.
    let small: u64 = sources.iter().map(|s| own_size(s)).sum();
    let native: u64 = sources.iter().map(|s| native_size(s)).sum();
    let free = |dst: &Path| fs2::available_space(dst).unwrap_or(u64::MAX);
    let room = |more: u64| free(&dst) > more.saturating_add(SPARE);
    let caches = room(small + native);
    DONE.store(0, Relaxed);
    TOTAL.store(small + if caches { native } else { 0 }, Relaxed);
    for source in &sources {
        migrate(source, &dst, caches)
            .with_context(|| format!("Importing settings from {}", source.display()))?;
    }
    if !isolated {
        let cfg = crate::store::load_lmb(root)?;
        if cfg.meta.cache_dir.trim().is_empty() && !cfg.overrides.contains_key("LARP_CACHE_DIR") {
            let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
            let slot = cfg.meta.cache_slot.trim();
            let name = if crate::frontier::valid_cache_epoch(slot) {
                format!("cache-{slot}")
            } else {
                "cache-v07".into()
            };
            let target = dst.join(name);
            let old = crate::frontier::resolved_cache_dir(root, &cfg, local.as_deref());
            if old != target && old.is_dir() && !target.exists() {
                let more = size(&old);
                if room(more) {
                    TOTAL.fetch_add(more, Relaxed);
                    copy_cache(&old, &target)?;
                }
            }
        }
    }
    crate::atomic(&receipt, b"3\n")
}

/// The player's own files beside the launcher, from the folder that was in use before. What is there stays.
fn own_files(from: &Path, root: &Path) -> Result<()> {
    for name in OWN {
        copy_missing(&from.join(name), &root.join(name))?;
    }
    Ok(())
}

fn own_size(src: &Path) -> u64 {
    let titles = fs::read_dir(src.join("data")).map_or(0, |all| {
        all.flatten().filter(|e| discover::valid_title_id(&e.file_name().to_string_lossy())).map(|e| size(&e.path())).sum()
    });
    size(&src.join("logs")) + size(&src.join("settings-backup")) + titles
}

fn native_size(src: &Path) -> u64 {
    let dir = src.join("data/native");
    let packs: u64 = fs::read_dir(&dir).map_or(0, |all| {
        all.flatten().filter(|e| e.file_name().to_string_lossy().starts_with("render.")).map(|e| size(&e.path())).sum()
    });
    size(&dir.join("cache")) + packs
}

fn migrate(src: &Path, dst: &Path, caches: bool) -> Result<()> {
    if !src.is_dir() || src == dst {
        return Ok(());
    }
    crate::no_link(src)?;
    for name in [
        "lmb.toml",
        "launcher-config.json",
        "discord-rpc-cache.json",
        "logs",
        "crash.log",
        "settings-backup",
    ] {
        copy_missing(&src.join(name), &dst.join(name))?;
    }
    let data = src.join("data");
    if !data.is_dir() {
        return Ok(());
    }
    crate::no_link(&data)?;
    let target = dst.join("data");
    crate::no_link(&target)?;
    for item in fs::read_dir(&data)? {
        let item = item?;
        crate::no_link(&item.path())?;
        if item.file_type()?.is_dir()
            && discover::valid_title_id(&item.file_name().to_string_lossy())
        {
            let title = target.join(item.file_name());
            crate::no_link(&title)?;
            if title.is_dir() {
                transaction::recover(&title.join("saves"))?;
            }
            crate::no_link(&item.path().join("saves"))?;
        }
    }
    settle_into(src, dst)?;
    for entry in fs::read_dir(&data)? {
        let entry = entry?;
        let name = entry.file_name();
        let to = target.join(&name);
        let from = entry.path();
        if from.is_dir() && discover::valid_title_id(&name.to_string_lossy()) {
            crate::no_link(&from)?;
            crate::no_link(&to)?;
            for item in fs::read_dir(&from)? {
                let item = item?;
                if item.file_name() == ".huatweni-restore"
                    || item.file_name().to_string_lossy().starts_with(".restore-")
                {
                    continue;
                }
                if !item
                    .file_name()
                    .eq_ignore_ascii_case(std::ffi::OsStr::new("saves"))
                {
                    copy_missing(&item.path(), &to.join(item.file_name()))?;
                }
            }
        } else if name == "native" {
            crate::no_link(&to)?;
            fs::create_dir_all(&to)?;
            // Engine binaries and vendor libraries belong to the verified download.
            for item in fs::read_dir(&from)? {
                let item = item?;
                let leaf = item.file_name();
                let key = leaf.to_string_lossy().to_ascii_lowercase();
                if key == "cache" {
                    if caches {
                        copy_cache(&item.path(), &to.join("cache"))?;
                    }
                } else if caches && key.starts_with("render.")
                    || key.ends_with(".ini")
                    || key.ends_with(".toml")
                    || key.ends_with(".json")
                    || key.ends_with(".log")
                    || caches && key == "prepared.txt"
                {
                    copy_missing(&item.path(), &to.join(leaf))?;
                }
            }
        } else if name == "update-skip.txt" || name == "stalls.log" {
            copy_missing(&from, &to)?;
        }
    }
    Ok(())
}

// Publish the cache as one unit. A partial pack cannot be picked as the
// current shader generation on retry. Never combine unrelated generations.
fn copy_cache(src: &Path, dst: &Path) -> Result<()> {
    if dst.try_exists()? {
        return Ok(());
    }
    let stage = dst.with_file_name(format!(
        ".{}-v3-incomplete",
        dst.file_name().unwrap().to_string_lossy()
    ));
    copy_missing(src, &stage)?;
    fs::rename(stage, dst)?;
    Ok(())
}

fn checksum(reader: &mut impl std::io::Read) -> Result<Vec<u8>> {
    let mut hash = Sha256::new();
    std::io::copy(reader, &mut hash)?;
    Ok(hash.finalize().to_vec())
}

fn copy_missing(src: &Path, dst: &Path) -> Result<()> {
    if !src.try_exists()? || src == dst {
        return Ok(());
    }
    crate::no_link(src)?;
    crate::no_link(dst)?;
    let meta = src.metadata()?;
    if meta.is_dir() {
        ensure!(
            !dst.starts_with(src),
            "The data location is inside its own source"
        );
        fs::create_dir_all(dst)?;
        for entry in fs::read_dir(src)? {
            let entry = entry?;
            let name = entry.file_name();
            if name.to_string_lossy().ends_with(".lock")
                || name == "preparing.stop"
                || name == "pending.json"
            {
                continue;
            }
            copy_missing(&entry.path(), &dst.join(name))?;
        }
    } else if meta.is_file() && !dst.try_exists()? {
        use std::io::Seek;
        let parent = dst.parent().context("Missing data folder")?;
        fs::create_dir_all(parent)?;
        let mut stage = tempfile::Builder::new()
            .prefix(".v3-copy-")
            .tempfile_in(parent)?;
        let mut input = fs::File::open(src)?;
        DONE.fetch_add(meta.len(), Relaxed);
        ensure!(
            std::io::copy(&mut input, &mut stage)? == meta.len(),
            "Source changed"
        );
        stage.as_file().sync_all()?;
        input.rewind()?;
        stage.rewind()?;
        ensure!(
            checksum(&mut input)? == checksum(&mut stage)?,
            "Copy verification failed"
        );
        stage.as_file().set_modified(meta.modified()?)?;
        stage.persist_noclobber(dst)?;
    }
    Ok(())
}

#[test]
fn resume_partial_import_preserves_new_files() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("install");
    let dst = dir.path().join("roaming");
    let names = [
        "lmb.toml",
        "launcher-config.json",
        "discord-rpc-cache.json",
        "logs/crash.log",
        "settings-backup/a/info.json",
        "data/native/cache/pipelines/1",
        "data/native/render.pack",
        "data/1234ABCD/achievements.json",
        "data/1234ABCD/settings.ini",
    ];
    for name in names {
        fs::create_dir_all(src.join(name).parent().unwrap())?;
        fs::write(src.join(name), name)?;
    }
    fs::create_dir_all(&dst)?;
    fs::write(dst.join("lmb.toml"), "new")?;
    // Without room for them the caches stay behind, and nothing else does.
    let tight = dir.path().join("tight");
    migrate(&src, &tight, false)?;
    for name in names {
        assert_eq!(tight.join(name).exists(), !name.contains("cache/") && !name.contains("render."), "{name}");
    }
    migrate(&src, &dst, true)?;
    fs::remove_file(dst.join("data/native/render.pack"))?;
    migrate(&src, &dst, true)?;
    for name in names {
        assert_eq!(
            fs::read_to_string(dst.join(name))?,
            if name == "lmb.toml" { "new" } else { name }
        );
        assert!(src.join(name).exists());
    }
    Ok(())
}

#[test]
fn own_presets_and_songs_come_along_and_replace_nothing() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let (old, new) = (dir.path().join("old"), dir.path().join("new"));
    for name in ["presets/mine.toml", "sfx/bootup.mp3", "mods/HuatweniMenu/settings.ini", "mods/other.asi"] {
        fs::create_dir_all(old.join(name).parent().unwrap())?;
        fs::write(old.join(name), "old")?;
    }
    fs::create_dir_all(new.join("sfx"))?;
    fs::write(new.join("sfx/bootup.mp3"), "new")?;
    own_files(&old, &new)?;
    assert_eq!(fs::read(new.join("presets/mine.toml"))?, b"old");
    assert_eq!(fs::read(new.join("mods/HuatweniMenu/settings.ini"))?, b"old");
    assert_eq!(fs::read(new.join("sfx/bootup.mp3"))?, b"new");
    assert!(!new.join("mods/other.asi").exists());
    Ok(())
}

#[test]
fn a_second_start_waits_and_finds_it_done() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let receipt = dir.path().join(".v3-imported");
    let first = turn(dir.path(), &receipt)?;
    assert!(first.is_some());
    let (home, note) = (dir.path().to_owned(), receipt.clone());
    let second = std::thread::spawn(move || turn(&home, &note).map(|guard| guard.is_none()));
    std::thread::sleep(std::time::Duration::from_millis(300));
    fs::write(&receipt, "3")?;
    drop(first);
    assert!(second.join().unwrap()?);
    Ok(())
}

#[test]
fn interrupted_cache_is_hidden_until_publish() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("legacy");
    let dst = dir.path().join("cache-v07");
    let partial = dir.path().join(".cache-v07-v3-incomplete");
    fs::create_dir(&src)?;
    fs::create_dir(&partial)?;
    fs::write(src.join("shaders.index"), "index")?;
    fs::write(partial.join("shaders.index"), "index")?;
    fs::write(src.join("shaders.data"), "data")?;
    copy_cache(&src, &dst)?;
    assert!(!partial.exists());
    assert_eq!(fs::read(dst.join("shaders.data"))?, b"data");
    fs::write(dst.join("shaders.data"), "new")?;
    copy_cache(&src, &dst)?;
    assert_eq!(fs::read(dst.join("shaders.data"))?, b"new");
    assert_eq!(fs::read(src.join("shaders.data"))?, b"data");
    Ok(())
}

#[test]
fn retry_recovers_interrupted_save_transaction_before_import() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let src = dir.path().join("install");
    let dst = dir.path().join("roaming");
    let title = dst.join("data/1234ABCD");
    fs::create_dir_all(src.join("data/1234ABCD"))?;
    fs::create_dir_all(title.join("save-backups/1234-1"))?;
    fs::write(title.join("save-backups/1234-1/slot"), "latest")?;
    fs::write(title.join(".huatweni-restore"), "1234-1")?;
    migrate(&src, &dst, true)?;
    assert_eq!(fs::read(title.join("saves/slot"))?, b"latest");
    Ok(())
}

#[test]
fn portable_and_override_are_isolated() -> Result<()> {
    const FLAG: &str = "HUATWENI_TEST_HOME_ROOT";
    if let Some(path) = std::env::var_os(FLAG) {
        let root = PathBuf::from(path);
        super::enable();
        initialize(&root)?;
        let selected = home(&root);
        if std::env::var_os(OVERRIDE).is_some() {
            assert_eq!(selected, root.join("alternate"));
            assert_eq!(fs::read(selected.join("lmb.toml"))?, b"settings");
            fs::write(root.join("lmb.toml"), b"second launch")?;
            initialize(&root)?;
            assert_eq!(fs::read(selected.join("lmb.toml"))?, b"settings");
        } else {
            assert_eq!(selected, root);
        }
        assert!(!root.join("appdata").exists());
        return Ok(());
    }
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fs::write(root.join(PORTABLE), "")?;
    fs::write(root.join("lmb.toml"), "settings")?;
    for isolated in [false, true] {
        let mut command = std::process::Command::new(std::env::current_exe()?);
        command
            .args([
                "--exact",
                "saves::home::roaming::portable_and_override_are_isolated",
            ])
            .env(FLAG, root)
            .env("APPDATA", root.join("appdata"))
            .env_remove(OVERRIDE);
        if isolated {
            command.env(OVERRIDE, root.join("alternate"));
        }
        assert!(command.status()?.success());
    }
    Ok(())
}
