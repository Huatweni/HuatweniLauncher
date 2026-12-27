//! Optional local game identity. No icon files are needed for a source-only build.
use std::{env, fs, path::PathBuf, process::Command};

pub fn link() {
    println!("cargo:rerun-if-changed={}", file!());
    println!("cargo:rerun-if-env-changed=HUATWENI_GAME_ICON");
    println!("cargo:rerun-if-env-changed=HUATWENI_GAME_TITLE");
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        return;
    }
    let Some(icon) = env::var_os("HUATWENI_GAME_ICON") else { return };
    let icon = PathBuf::from(icon);
    assert!(icon.is_absolute() && icon.is_file(), "HUATWENI_GAME_ICON must name an absolute .ico file");
    println!("cargo:rerun-if-changed={}", icon.display());
    let icon = icon.to_str().expect("UTF-8 icon path").replace('\\', "/");
    let title = env::var("HUATWENI_GAME_TITLE").unwrap_or_else(|_| "Huatweni Launcher".into());
    assert!(title.is_ascii() && !title.contains(['"', '\\', '\n', '\r']));
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let rc = dir.join("game.rc");
    let res = dir.join("game.res");
    fs::write(&rc, format!(r#"
#pragma code_page(65001)
101 ICON "{icon}"
1 VERSIONINFO
FILEVERSION 3,0,1,0
PRODUCTVERSION 3,0,1,0
BEGIN
 BLOCK "StringFileInfo"
 BEGIN
  BLOCK "040904B0"
  BEGIN
   VALUE "FileDescription", "{title}\0"
   VALUE "ProductName", "{title}\0"
   VALUE "ProductVersion", "3.0.1\0"
   VALUE "FileVersion", "3.0.1\0"
  END
 END
 BLOCK "VarFileInfo"
 BEGIN
  VALUE "Translation", 0x409, 1200
 END
END
"#)).expect("write game resources");
    let status = Command::new("rc.exe").args(["/nologo", "/fo"]).arg(&res).arg(rc)
        .status().expect("Windows SDK rc.exe required for game icon");
    assert!(status.success(), "game icon resource failed");
    println!("cargo:rustc-link-arg={}", res.display());
}
