//! Shared by the build script and the launcher so both accept the same pins.
#[derive(serde::Deserialize, serde::Serialize, PartialEq, Debug)]
pub struct Manifest {
    pub version: String,
    pub(super) sha256: String,
    pub size: usize,
    pub(super) file: String,
}

pub fn parse(raw: &str) -> Result<Manifest, String> {
    let m: Manifest = serde_json::from_str(raw).map_err(|e| e.to_string())?;
    let expected = env!("CARGO_PKG_VERSION");
    if m.version != expected {
        return Err(format!(
            "renderer version {} must match launcher version {expected}",
            m.version
        ));
    }
    if m.file != "huatweni-native.exe" {
        return Err("file must be huatweni-native.exe".into());
    }
    if !(1..=1024 * 1024 * 1024).contains(&m.size) {
        return Err("size must be between 1 byte and 1 GiB".into());
    }
    if m.sha256.len() != 64 || !m.sha256.bytes().all(|v| v.is_ascii_hexdigit()) {
        return Err("sha256 must contain 64 hexadecimal digits".into());
    }
    Ok(m)
}

#[test]
fn renderer_pin_must_match_the_launcher_release() {
    use serde_json::json;
    let valid = json!({
        "version": env!("CARGO_PKG_VERSION"),
        "file": "huatweni-native.exe",
        "size": 1,
        "sha256": "a".repeat(64),
    });
    parse(&valid.to_string()).unwrap();
    for (field, bad) in [
        ("version", json!("stale")),
        ("file", json!("other.exe")),
        ("size", json!(0)),
        ("size", json!(1_073_741_825)),
        ("sha256", json!("a".repeat(63))),
        ("sha256", json!("z".repeat(64))),
    ] {
        let mut pin = valid.clone();
        pin[field] = bad;
        assert!(parse(&pin.to_string()).unwrap_err().contains(field));
    }
    assert!(parse("").is_err());
}
