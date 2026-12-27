//! Verify presence and PE architecture without loading any plugin.
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
};
pub const SETUP: &str = concat!(
    "https://github.com/Huatweni/HuatweniLauncher/releases/download/v",
    env!("CARGO_PKG_VERSION"),
    "/Huatweni-Launcher-Setup-",
    env!("CARGO_PKG_VERSION"),
    ".exe"
);
pub struct Check {
    pub name: &'static str,
    /// What the game uses it for.
    pub what: &'static str,
    pub ok: bool,
    /// The game runs without it.
    pub optional: bool,
    pub url: &'static str,
    /// The first missing or wrong file, or empty.
    pub detail: &'static str,
    pub version: Option<String>,
}
/// The version a DLL carries, such as 310.4.0.
#[cfg(windows)]
fn version(path: &Path) -> Option<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::{
        Win32::Storage::FileSystem::{
            GetFileVersionInfoSizeW, GetFileVersionInfoW, VS_FIXEDFILEINFO, VerQueryValueW,
        },
        core::{PCWSTR, w},
    };
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let name = PCWSTR(wide.as_ptr());
    // The file is read as data; nothing in it runs.
    let info = unsafe {
        let len = GetFileVersionInfoSizeW(name, None);
        if len == 0 || len > 1 << 20 {
            return None;
        }
        let mut data = vec![0u64; (len as usize).div_ceil(8)];
        GetFileVersionInfoW(name, None, len, data.as_mut_ptr().cast()).ok()?;
        let (mut at, mut size) = (std::ptr::null_mut(), 0u32);
        if !VerQueryValueW(data.as_ptr().cast(), w!("\\"), &mut at, &mut size).as_bool()
            || (size as usize) < size_of::<VS_FIXEDFILEINFO>()
        {
            return None;
        }
        at.cast::<VS_FIXEDFILEINFO>().read_unaligned()
    };
    let (hi, lo) = (info.dwFileVersionMS, info.dwFileVersionLS);
    let parts = [hi >> 16, hi & 0xffff, lo >> 16];
    (parts != [0; 3]).then(|| parts.map(|v| v.to_string()).join("."))
}
#[cfg(not(windows))]
fn version(_: &Path) -> Option<String> {
    None
}
fn x64(path: &Path) -> bool {
    fn check(path: &Path) -> std::io::Result<bool> {
        let mut f = File::open(path)?;
        let mut header = [0; 64];
        f.read_exact(&mut header)?;
        if &header[..2] != b"MZ" {
            return Ok(false);
        }
        let offset = u32::from_le_bytes(header[60..].try_into().unwrap());
        f.seek(SeekFrom::Start(offset as u64))?;
        let mut pe = [0; 26];
        f.read_exact(&mut pe)?;
        Ok(&pe[..6] == b"PE\0\0\x64\x86" && pe[23] & 0x20 != 0 && pe[24..] == [11, 2])
    }
    check(path).unwrap_or(false)
}
pub fn scan(root: &Path) -> Vec<Check> {
    let bin = root.join("bin");
    let mut rows = vec![];
    let mut group = |name, what, files: &[&'static str], url, system: bool| {
        let place = |f: &str| {
            let own = bin.join(f);
            if x64(&own) {
                return Some(own);
            }
            let windows = Path::new(&std::env::var_os("SystemRoot")?).join("System32").join(f);
            (system && x64(&windows)).then_some(windows)
        };
        let missing = files.iter().find(|f| place(f).is_none());
        rows.push(Check {
            name,
            what,
            ok: missing.is_none(),
            optional: name == "Intel XeSS",
            detail: missing.copied().unwrap_or(""),
            url,
            version: place(files[0]).as_deref().and_then(version),
        });
    };
    group(
        "Visual C++ 2015–2022",
        "Microsoft's base files. Nothing starts without them.",
        &["msvcp140.dll", "vcruntime140.dll", "vcruntime140_1.dll"],
        "https://aka.ms/vc14/vc_redist.x64.exe",
        true,
    );
    group("DirectX 12 Agility", "Draws the picture.", &["D3D12/D3D12Core.dll"], SETUP, false);
    group("SDL 3", "Controllers, keyboard and sound.", &["SDL3.dll"], SETUP, false);
    group(
        "AMD FidelityFX",
        "FSR upscaling and frame generation, for every card.",
        &[
            "fsr/amd_fidelityfx_loader_dx12.dll",
            "fsr/amd_fidelityfx_upscaler_dx12.dll",
            "fsr/amd_fidelityfx_framegeneration_dx12.dll",
        ],
        SETUP,
        false,
    );
    group(
        "NVIDIA Streamline",
        "Connects DLSS and Reflex to the game.",
        &[
            "streamline/sl.interposer.dll",
            "streamline/sl.common.dll",
            "streamline/sl.pcl.dll",
            "streamline/sl.reflex.dll",
            "streamline/sl.dlss.dll",
            "streamline/sl.dlss_g.dll",
        ],
        SETUP,
        false,
    );
    group(
        "NVIDIA DLSS",
        "Upscaling, frame generation and Ray Reconstruction.",
        &[
            "streamline/nvngx_dlss.dll",
            "streamline/nvngx_dlssg.dll",
            "dlss/nvngx_dlssd.dll",
        ],
        SETUP,
        false,
    );
    group(
        "Intel XeSS",
        "Intel's upscaling and frames. The game runs without it.",
        &["xess/libxess.dll", "xess/libxess_fg.dll", "xess/libxell.dll"],
        SETUP,
        false,
    );
    rows
}
/// The launcher's own parts beside the engine's.
pub fn plugins(root: &Path, gpu: &str) -> Vec<Check> {
    let part = |name, what, file: &'static str, ok: bool, version| Check {
        name,
        what,
        ok,
        optional: true,
        url: SETUP,
        detail: if ok { "" } else { file },
        version,
    };
    let mut list = vec![];
    if ["RTX 20", "RTX 30", "TITAN RTX"].iter().any(|s| gpu.contains(s)) {
        let ok = ["bin/mfg/MFGUnlocker.dll", "bin/winmm.dll"].iter().any(|p| {
            crate::discover::sha(&root.join(p))
                .is_ok_and(|h| h == "ae31d1d40ad47c017e7a61c94b40ee828475ebc544bf4a84711c70b7fa46db7c")
        });
        list.push(part("MFG Unlocker", "3x and more generated frames on this card.", "bin/mfg/MFGUnlocker.dll", ok, None));
    }
    let path = root.join("mods/HuatweniPresence.asi");
    list.push(part(
        "Discord status",
        "Shows your friends what you play.",
        "mods/HuatweniPresence.asi",
        x64(&path),
        version(&path),
    ));
    list
}
#[test]
fn optional_xess_is_separate_from_required_plugins() {
    let dir = tempfile::tempdir().unwrap();
    let rows = scan(dir.path());
    let intel = rows.iter().find(|r| r.name.starts_with("Intel")).unwrap();
    assert!(!intel.ok);
    assert_eq!(intel.detail, "xess/libxess.dll");
    assert!(intel.optional && intel.version.is_none());
    assert_eq!(rows.iter().filter(|r| r.optional).count(), 1);
    assert_eq!(plugins(dir.path(), "RTX 4090").len(), 1);
    assert_eq!(plugins(dir.path(), "RTX 3080").len(), 2);
}

#[test]
fn rejects_empty_dll() {
    let d = tempfile::tempdir().unwrap();
    let path = d.path().join("SDL3.dll");
    std::fs::write(&path, b"MZ").unwrap();
    assert!(!x64(&path));
}

#[test]
#[ignore = "set LAUNCHER_BUNDLE to an extracted release"]
fn check_bundle() {
    let path = std::env::var_os("LAUNCHER_BUNDLE").expect("LAUNCHER_BUNDLE");
    let root = Path::new(&path);
    let rows = scan(root);
    for row in &rows {
        assert!(row.ok, "{}: {}", row.name, row.detail);
    }
    for part in plugins(root, "RTX 3080") {
        assert_eq!(part.ok, part.name != "MFG Unlocker", "{}", part.name);
    }
}

#[test]
#[cfg(windows)]
fn reads_the_version_of_a_dll() {
    let dll = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32/kernel32.dll");
    assert!(version(&dll).is_some_and(|v| v.starts_with("10.") || v.starts_with("6.")));
    assert_eq!(version(Path::new("nothing.dll")), None);
}
