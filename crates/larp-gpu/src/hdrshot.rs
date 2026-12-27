//! Async native-style PNG screenshots. Set LARP_CAPTURE_CALIBRATION=1
//! to use the screenshot key for the launcher's HDR calibration instead.
//!
//! The tone mapping's replacement (`7c649c422f6208e4.pixel.hdr.hlsl`) draws, while a shot is taken, the
//! scene it would tone map instead of its picture: tone mapper 10 the ungraded scene, 11 the scene through
//! the game's own grade (the two the grade strength blends), each times [`SCALE`] nits, with a marker in
//! the top left corner so the frame that shows it is known. The picture before the interface planes (the
//! HUD-less one) is read back at the present, decoded (PQ, BT.2020) to the tone mapping's own units (AP1,
//! 1.0 the paper white) and, both read, saved as `<LARP_HDR_SHOTS>\hdr-<unix seconds>.lhdr`:
//!
//! - `LHDR` and the version (u32, 1), the width and height (u32), the paper white and peak in nits at the
//!   shot (f32, as the settings stood);
//! - the ungraded scene, then the graded one: width x height x RGB, half floats, rows top first.
//!
//! The two marked frames flash on the screen. Only where the tone mapping runs (HDR on, the tone mapper
//! not off, at the start) and the picture is HDR10.
//!
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU8, Ordering::Relaxed};

use windows::Win32::Graphics::Direct3D12::*;
use windows::Win32::Graphics::Dxgi::Common::*;

/// Nits per unit of the scene in a shot's frames (the scene's brightest, some 100 units, fits PQ's 10,000).
const SCALE: f32 = 100.0;
/// The widest a saved shot is (it is shrunk by a whole factor to fit).
const MAX_WIDTH: u32 = 1280;
/// Frames a shot waits for its marked frames before falling back to a direct HUD-less capture.
const PATIENCE: u32 = 30;

/// 0 none, 1 the ungraded marked scene,
/// 2 the graded marked scene, 4 a direct unmarked HDR10 HUD-less calibration capture.
static STAGE: AtomicU8 = AtomicU8::new(0);
static WAITED: AtomicU32 = AtomicU32::new(0);
/// The ungraded scene, read (width, height, RGB).
static FIRST: Mutex<Option<(u32, u32, Vec<f32>)>> = Mutex::new(None);
/// Fallback HUD-less HDR10 frame captured while waiting for a shader marker (#94),
/// saved if the active composite variant does not emit the calibration marker.
static FALLBACK: Mutex<Option<(u32, u32, Vec<f32>)>> = Mutex::new(None);

fn non_empty_path(v: Option<std::ffi::OsString>) -> Option<std::path::PathBuf> {
    let v = v?;
    if v.to_string_lossy().trim().is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(v))
    }
}

/// Resolves the calibration folder from `LARP_HDR_SHOTS`, falling back to
/// `<LARP_SCREENSHOTS>/../hdrcalibration` when `LARP_HDR_SHOTS` is unset or empty (#94).
fn folder_from(
    hdr_shots: Option<std::ffi::OsString>,
    shots: Option<std::ffi::OsString>,
) -> Option<std::path::PathBuf> {
    non_empty_path(hdr_shots).or_else(|| {
        non_empty_path(shots)?
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .map(|p| p.join("hdrcalibration"))
    })
}

/// The folder shots go to: `LARP_HDR_SHOTS` (the launcher's `hdrcalibration`),
/// or `<LARP_SCREENSHOTS>/../hdrcalibration` if unset.
fn folder() -> Option<std::path::PathBuf> {
    folder_from(std::env::var_os("LARP_HDR_SHOTS"), std::env::var_os("LARP_SCREENSHOTS"))
}

/// Whether `format` is an HDR10 10:10:10:2 texture (accepting `TYPELESS`, which
/// title HUD-less render targets commonly carry before swap-chain view aliasing, #94).
fn is_hdr10_format(format: DXGI_FORMAT) -> bool {
    matches!(format, DXGI_FORMAT_R10G10B10A2_UNORM | DXGI_FORMAT_R10G10B10A2_TYPELESS)
}

/// Whether `format` is an 8-bit SDR RGBA/BGRA texture (including `TYPELESS`).
fn is_sdr8_format(format: DXGI_FORMAT) -> bool {
    matches!(
        format,
        DXGI_FORMAT_R8G8B8A8_UNORM
            | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
            | DXGI_FORMAT_R8G8B8A8_TYPELESS
            | DXGI_FORMAT_B8G8R8A8_UNORM
            | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
            | DXGI_FORMAT_B8G8R8A8_TYPELESS
    )
}

static F11_HELD: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Whether F11 screenshot capture is enabled (on by default in both SDR and HDR;
/// set `LARP_F11_SCREENSHOT=0` to leave F11 unbound).
pub fn hotkey_enabled() -> bool {
    !std::env::var("LARP_F11_SCREENSHOT")
        .ok()
        .is_some_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "0" | "off" | "false" | "no"))
}

/// Edge-triggered F11 state shared between `gameinput` and the focused-window fallback poll
/// so F11 never double-fires and is never swallowed by borderless/overlay input.
pub fn key_state(held: bool) {
    if !hotkey_enabled() {
        return;
    }
    if F11_HELD.swap(held, Relaxed) != held && held {
        key();
    }
}

use larp_ingame_ui::{host::ScreenshotNotice, line::Line};

static WRITE_READY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static WRITE_NOTICE: Mutex<Option<ScreenshotNotice>> = Mutex::new(None);

// Keep a completed screenshot ahead of the latest view change.
static VIEW: AtomicU8 = AtomicU8::new(0);

pub fn view_changed(first: bool) {
    VIEW.store(if first { 1 } else { 2 }, Release);
}

pub(crate) fn notice_pending() -> bool {
    WRITE_READY.load(Acquire) || VIEW.load(Acquire) != 0
}

pub fn take_notice() -> Option<ScreenshotNotice> {
    if !WRITE_READY.load(Acquire) {
        return match VIEW.swap(0, Acquire) {
            0 => None,
            view => Some(ScreenshotNotice::ViewChanged(view == 1)),
        };
    }
    let mut notice = WRITE_NOTICE.lock().unwrap_or_else(|e| e.into_inner());
    WRITE_READY.store(false, Relaxed);
    notice.take()
}

fn publish_screenshot(notice: ScreenshotNotice) {
    let mut latest = WRITE_NOTICE.lock().unwrap_or_else(|e| e.into_inner());
    *latest = Some(notice);
    WRITE_READY.store(true, std::sync::atomic::Ordering::Release);
}

fn calibration_next() {
    let tonemap = crate::tonemap::wanted();
    let hdr = crate::hdr::hdr_active();
    let dir = folder();
    if dir.is_none() {
        STAGE.store(0, Relaxed);
        if tonemap || hdr {
            tracing::warn!(
                tonemap,
                hdr,
                "HDR calibration screenshot: skipped; neither LARP_HDR_SHOTS nor LARP_SCREENSHOTS is set"
            );
        }
        return;
    }
    if tonemap {
        STAGE.store(1, Relaxed);
        tracing::info!("HDR screenshot: capturing scene for the launcher's HDR calibration (two frames flash)");
    } else if hdr {
        STAGE.store(4, Relaxed);
        tracing::info!("HDR screenshot: capturing direct HUD-less HDR10 frame for the launcher's HDR calibration");
    } else {
        STAGE.store(0, Relaxed);
    }
}

/// One present's read-back decision, taken once before its list is chosen: a shot or a bug bundle
/// asked for after it waits for the next present.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Reads {
    /// Synchronous read-back (F11 HDR calibration or `LARP_CAPTURE`): steps FG aside and drains
    /// `p.ahead`. NEVER set for `Ctrl+F12` bug bundles so FG and async flights stay 100% live!
    pub(crate) now: bool,
    /// The picture before the planes, for the calibration's scene.
    pub(crate) scene: bool,
    /// Non-perturbing `Ctrl+F12` burst request id; 0 when idle.
    pub(crate) bundle_gen: u64,
    /// Zero-based frame index inside the `Ctrl+F12` 8-frame burst (`0..8`).
    pub(crate) bundle_slot: u32,
}

impl Reads {
    pub(crate) fn picture(self) -> bool {
        self.bundle_gen != 0 && self.bundle_slot == PICTURE_SLOT
    }

    /// Whether this present participates in an async, non-perturbing `Ctrl+F12` burst.
    pub(crate) fn bundle_burst(self) -> bool {
        self.bundle_gen != 0
    }
}

/// The read-back decision for a present at shot step `stage`, `wanted` when the frame is saved or
/// listed; a present while `arm` is armed counts against it without ever setting `now = true`.
pub(crate) fn decide(stage: u8, wanted: bool, arm: &crate::bug_bundle::Arm) -> Reads {
    let (bundle_gen, bundle_slot) = arm.wants_burst();
    Reads {
        now: wanted || stage != 0,
        scene: matches!(stage, 1 | 2 | 4),
        bundle_gen,
        bundle_slot,
    }
}

/// This present's read-back decision, `wanted` when the frame is saved or listed.
pub(crate) fn reads(wanted: bool) -> Reads {
    let reads = decide(STAGE.load(Relaxed), wanted, &crate::bug_bundle::ARM);
    with_picture(reads, REQUEST.load(Acquire))
}

fn with_picture(mut reads: Reads, id: u64) -> Reads {
    if id != 0 && !reads.bundle_burst() {
        reads.bundle_gen = id;
        reads.bundle_slot = PICTURE_SLOT;
    }
    reads
}

/// The tone mapper the replacement draws with while a shot is taken.
pub(crate) fn tone_mapper() -> Option<f32> {
    match STAGE.load(Relaxed) {
        1 => Some(10.0),
        2 => Some(11.0),
        _ => None,
    }
}

fn pq_to_nits(v: f32) -> f32 {
    const M1: f32 = 2610.0 / 16384.0;
    const M2: f32 = 2523.0 / 4096.0 * 128.0;
    const C1: f32 = 3424.0 / 4096.0;
    const C2: f32 = 2413.0 / 4096.0 * 32.0;
    const C3: f32 = 2392.0 / 4096.0 * 32.0;
    let p = v.clamp(0.0, 1.0).powf(1.0 / M2);
    10000.0 * ((p - C1).max(0.0) / (C2 - C3 * p)).powf(1.0 / M1)
}

/// BT.2020 (D65) to AP1 (D60, Bradford): the inverse of the replacement's AP1 to BT.2020.
const BT2020_TO_AP1: [[f32; 3]; 3] = [
    [0.974_895, 0.019_599, 0.005_506],
    [0.002_180, 0.995_535, 0.002_285],
    [0.004_797, 0.024_530, 0.970_673],
];

fn to_scene_scaled(word: u32, scale: f32) -> [f32; 3] {
    let c = [word & 0x3ff, (word >> 10) & 0x3ff, (word >> 20) & 0x3ff].map(|v| pq_to_nits(v as f32 / 1023.0));
    let inv = 1.0 / scale.max(1.0);
    BT2020_TO_AP1.map(|row| (row[0] * c[0] + row[1] * c[1] + row[2] * c[2]) * inv)
}

fn to_scene(word: u32) -> [f32; 3] {
    to_scene_scaled(word, SCALE)
}

fn downsample_hdr10(
    rows: &[u8],
    width: u32,
    height: u32,
    pitch: usize,
    scale: f32,
    mask_corner: bool,
) -> (u32, u32, Vec<f32>) {
    let word = |x: u32, y: u32| {
        let at = y as usize * pitch + x as usize * 4;
        u32::from_le_bytes([rows[at], rows[at + 1], rows[at + 2], rows[at + 3]])
    };
    let k = width.div_ceil(MAX_WIDTH).max(1);
    let (w, h) = (width / k, height / k);
    let mut out = Vec::with_capacity((w * h * 3) as usize);
    let fallback_corner = width > 4 && height > 4;
    for y in 0..h {
        for x in 0..w {
            let mut sum = [0.0f32; 3];
            for dy in 0..k {
                for dx in 0..k {
                    let (px, py) = (x * k + dx, y * k + dy);
                    let sample = if mask_corner && fallback_corner && px < 4 && py < 4 {
                        word(4, 4)
                    } else {
                        word(px, py)
                    };
                    let c = to_scene_scaled(sample, scale);
                    for i in 0..3 {
                        sum[i] += c[i];
                    }
                }
            }
            out.extend(sum.map(|s| s / (k * k) as f32));
        }
    }
    (w, h, out)
}

pub(crate) fn active_hdr_nits() -> (f32, f32) {
    let values = crate::tonemap::constants();
    let game_nits = f32::from_bits(values[crate::tonemap::Field::GameNits as usize]).max(80.0);
    let peak = f32::from_bits(values[crate::tonemap::Field::PeakNits as usize]).max(game_nits);
    (game_nits, peak)
}

/// Takes the picture read back at a present (the copy done), if a shot waits for it.
#[inline(never)]
pub(crate) fn take(buffer: &ID3D12Resource, footprint: &D3D12_PLACED_SUBRESOURCE_FOOTPRINT) {
    let stage = STAGE.load(Relaxed);
    if !matches!(stage, 1 | 2 | 4) {
        return;
    }
    let f = footprint.Footprint;
    if !is_hdr10_format(f.Format) {
        STAGE.store(0, Relaxed);
        *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        *FALLBACK.lock().unwrap_or_else(|e| e.into_inner()) = None;
        tracing::warn!(format = f.Format.0, "HDR screenshot: not taken; the picture is not HDR10");
        return;
    }
    let (game_nits, peak) = active_hdr_nits();
    if stage != 4 && WAITED.fetch_add(1, Relaxed) > PATIENCE {
        STAGE.store(0, Relaxed);
        *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = None;
        if let Some(fb) = FALLBACK.lock().unwrap_or_else(|e| e.into_inner()).take() {
            tracing::info!(
                "HDR screenshot: shader calibration marker not seen after {PATIENCE} frames; saving direct HUD-less HDR10 fallback (#94)"
            );
            std::thread::spawn(move || save(fb.clone(), fb, game_nits, peak));
        } else {
            tracing::warn!("HDR screenshot: not taken; the tone mapping did not draw the scene (a menu or a loading screen?)");
        }
        return;
    }
    let mut data = std::ptr::null_mut();
    let need_fallback = stage == 1 && FALLBACK.lock().unwrap_or_else(|e| e.into_inner()).is_none();
    // SAFETY: the copy finished (the present's list is waited for when read back); the mapping spans the
    // footprint's rows.
    let (image, fallback) = unsafe {
        if buffer.Map(0, None, Some(&mut data)).is_err() {
            return;
        }
        let pitch = f.RowPitch as usize;
        let rows = std::slice::from_raw_parts(data.cast::<u8>(), pitch * f.Height as usize);
        let result = if stage == 4 {
            (Some(downsample_hdr10(rows, f.Width, f.Height, pitch, game_nits, false)), None)
        } else {
            let marker_word = if f.Width > 1 && f.Height > 1 {
                let at = pitch + 4;
                u32::from_le_bytes([rows[at], rows[at + 1], rows[at + 2], rows[at + 3]])
            } else {
                0
            };
            // The marker: red for the ungraded scene, blue for the graded (some 1,000 nits).
            let m = to_scene(marker_word);
            let marked = if stage == 1 { m[0] > 5.0 && m[2] < 1.0 } else { m[2] > 5.0 && m[0] < 1.0 };
            if marked {
                (Some(downsample_hdr10(rows, f.Width, f.Height, pitch, SCALE, true)), None)
            } else if need_fallback {
                (None, Some(downsample_hdr10(rows, f.Width, f.Height, pitch, game_nits, false)))
            } else {
                (None, None)
            }
        };
        buffer.Unmap(0, None);
        result
    };
    if let Some(fb) = fallback {
        *FALLBACK.lock().unwrap_or_else(|e| e.into_inner()) = Some(fb);
    }
    let Some(image) = image else { return };
    if stage == 4 {
        STAGE.store(0, Relaxed);
        std::thread::spawn(move || save(image.clone(), image, game_nits, peak));
        return;
    }
    if stage == 1 {
        *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = Some(image);
        STAGE.store(2, Relaxed);
        return;
    }
    STAGE.store(0, Relaxed);
    *FALLBACK.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let Some(first) = FIRST.lock().unwrap_or_else(|e| e.into_inner()).take() else { return };
    std::thread::spawn(move || save(first, image, game_nits, peak));
}

fn half(v: f32) -> u16 {
    let v = if v.is_finite() { v.clamp(0.0, 65000.0) } else { 0.0 };
    let bits = v.to_bits();
    let exp = ((bits >> 23) & 0xff) as i32 - 127 + 15;
    let man = bits & 0x7f_ffff;
    if exp <= 0 {
        if exp < -10 {
            return 0;
        }
        let m = (man | 0x80_0000) >> (1 - exp);
        return ((m + 0x1000) >> 13) as u16;
    }
    if exp >= 31 {
        return 0x7bff;
    }
    let h = ((exp as u32) << 10) | (man >> 13);
    (h + ((man >> 12) & 1)) as u16
}

fn encode_lhdr(first: &(u32, u32, Vec<f32>), second: &(u32, u32, Vec<f32>), game_nits: f32, peak: f32) -> Option<Vec<u8>> {
    if first.0 != second.0 || first.1 != second.1 || first.2.len() != second.2.len() {
        return None;
    }
    let mut bytes = Vec::with_capacity(24 + first.2.len() * 4);
    bytes.extend_from_slice(b"LHDR");
    for v in [1u32, first.0, first.1] {
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    bytes.extend_from_slice(&game_nits.to_le_bytes());
    bytes.extend_from_slice(&peak.to_le_bytes());
    for v in first.2.iter().chain(&second.2) {
        bytes.extend_from_slice(&half(*v).to_le_bytes());
    }
    Some(bytes)
}

fn save(first: (u32, u32, Vec<f32>), second: (u32, u32, Vec<f32>), game_nits: f32, peak: f32) {
    let Some(dir) = folder() else { return };
    let Some(bytes) = encode_lhdr(&first, &second, game_nits, peak) else {
        tracing::warn!("HDR screenshot: not saved; the picture changed size between its frames");
        return;
    };
    let _ = std::fs::create_dir_all(&dir);
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let path = dir.join(format!("hdr-{secs}.lhdr"));
    match std::fs::write(&path, &bytes) {
        Ok(()) => tracing::info!(path = %path.display(), width = first.0, height = first.1, "HDR screenshot: saved, for the launcher's HDR calibration"),
        Err(e) => tracing::warn!(path = %path.display(), error = %e, "HDR screenshot: not saved"),
    }
}

// ---------------------------------------------------------------- the screenshot (the frame as shown)

/// BT.2020 to BT.709, both linear.
const BT2020_TO_709: [[f32; 3]; 3] = [
    [1.660_49, -0.587_64, -0.072_85],
    [-0.124_55, 1.132_9, -0.008_35],
    [-0.018_15, -0.100_58, 1.118_73],
];

fn srgb(v: f32) -> u8 {
    let v = v.clamp(0.0, 1.0);
    let e = if v <= 0.003_130_8 { 12.92 * v } else { 1.055 * v.powf(1.0 / 2.4) - 0.055 };
    (e * 255.0 + 0.5) as u8
}

/// An HDR10 word (PQ, BT.2020) as linear BT.709 nits.
fn hdr10_nits(word: u32) -> [f32; 3] {
    let c = [word & 0x3ff, (word >> 10) & 0x3ff, (word >> 20) & 0x3ff].map(|c| pq_to_nits(c as f32 / 1023.0));
    BT2020_TO_709.map(|r| r[0] * c[0] + r[1] * c[1] + r[2] * c[2])
}

/// Linear BT.709 nits tone mapped to 8-bit sRGB: the brightest channel through an extended Reinhard,
/// paper white at half and `white_ratio` (peak over paper) at white, the hue kept.
fn sdr_from_nits(n: [f32; 3], paper: f32, white_ratio: f32) -> [u8; 3] {
    let m = n.iter().fold(0.0f32, |a, &b| a.max(b)) / paper;
    let k = if m > 1e-6 { (m * (1.0 + m / (white_ratio * white_ratio)) / (1.0 + m)) / m } else { 0.0 };
    n.map(|ch| srgb(ch / paper * k))
}

fn is_bgr8_format(format: DXGI_FORMAT) -> bool {
    matches!(format, DXGI_FORMAT_B8G8R8A8_UNORM | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB | DXGI_FORMAT_B8G8R8A8_TYPELESS)
}

/// Whether a frame in `format` can be turned into an SDR picture.
pub(crate) fn readable(format: DXGI_FORMAT) -> bool {
    is_hdr10_format(format) || is_sdr8_format(format)
}

/// A frame read back as 8-bit sRGB RGB rows, downsampled to at most `max_width` wide:
/// SDR as shown, HDR10 tone mapped for a diagnostic thumbnail. `None` for any other format.
#[allow(clippy::too_many_arguments)]
pub(crate) fn sdr_picture(
    rows: &[u8],
    width: usize,
    height: usize,
    pitch: usize,
    format: DXGI_FORMAT,
    paper: f32,
    peak: f32,
    max_width: usize,
) -> Option<(u32, u32, Vec<u8>)> {
    let hdr = is_hdr10_format(format);
    if !hdr && !is_sdr8_format(format) {
        return None;
    }
    let bgr = is_bgr8_format(format);
    if width == 0 || height == 0 {
        return None;
    }
    let w = width.min(max_width.max(1));
    let h = (height * w / width).max(1);
    let paper = paper.max(1.0);
    let white_ratio = (peak / paper).max(1.0);
    let mut out = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        let ys = y * height / h..(y + 1) * height / h;
        for x in 0..w {
            let mut sum = [0.0f32; 3];
            let xs = x * width / w..(x + 1) * width / w;
            let samples = (xs.len() * ys.len()) as f32;
            for sy in ys.clone() {
                for sx in xs.clone() {
                    let at = sy * pitch + sx * 4;
                    let p = &rows[at..at + 4];
                    let c = if hdr {
                        hdr10_nits(u32::from_le_bytes([p[0], p[1], p[2], p[3]]))
                    } else if bgr {
                        [p[2], p[1], p[0]].map(f32::from)
                    } else {
                        [p[0], p[1], p[2]].map(f32::from)
                    };
                    for i in 0..3 {
                        sum[i] += c[i];
                    }
                }
            }
            let mean = sum.map(|v| v / samples);
            if hdr {
                out.extend(sdr_from_nits(mean, paper, white_ratio));
            } else {
                out.extend(mean.map(|v| (v + 0.5) as u8));
            }
        }
    }
    Some((w as u32, h as u32, out))
}

// Tequila 0.7.1 screenshot.rs and render/screen.rs (GPL-3.0-or-later).
// Use the async copy ring for both ordinary presents and generated frames.
// Reserve a slot *index* outside the diagnostic burst range, not a GPU buffer.
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Acquire, Release}};
use std::sync::{OnceLock, mpsc};
use crate::bug_bundle::ScreenshotFrame;

pub(crate) const PICTURE_SLOT: u32 = u32::MAX;
static BUSY: AtomicBool = AtomicBool::new(false);
static NEXT: AtomicU64 = AtomicU64::new(1);
static REQUEST: AtomicU64 = AtomicU64::new(0);
static MAIL: Mutex<Option<(u64, mpsc::SyncSender<ScreenshotFrame>)>> = Mutex::new(None);
static HOME: OnceLock<(PathBuf, Option<String>)> = OnceLock::new();

pub fn configure(home: PathBuf, choice: Option<String>) {
    let choice = choice.map(|v| v.trim().to_ascii_lowercase()).filter(|v| matches!(v.as_str(), "pictures" | "captures" | "tequila"));
    let _ = HOME.set((home, choice));
}

pub fn key() {
    if std::env::var("LARP_CAPTURE_CALIBRATION").as_deref() == Ok("1") {
        if STAGE.load(Relaxed) == 0 {
            WAITED.store(0, Relaxed);
            *FIRST.lock().unwrap_or_else(|e| e.into_inner()) = None;
            *FALLBACK.lock().unwrap_or_else(|e| e.into_inner()) = None;
            calibration_next();
        }
        return;
    }
    request(None);
}

type Photo = (String, fn() -> PathBuf);

pub fn photo(name: String, folder: fn() -> PathBuf) -> bool {
    request(Some((name, folder)))
}

fn request(photo: Option<Photo>) -> bool {
    if BUSY.swap(true, Acquire) {
        return false;
    }
    let id = NEXT.fetch_add(1, Relaxed);
    let (tx, rx) = mpsc::sync_channel(1);
    *MAIL.lock().unwrap_or_else(|e| e.into_inner()) = Some((id, tx));
    REQUEST.store(id, Release);
    let is_photo = photo.is_some();
    let worker = move || {
        let frame = rx.recv_timeout(std::time::Duration::from_secs(10));
        REQUEST.store(0, Release);
        *MAIL.lock().unwrap_or_else(|e| e.into_inner()) = None;
        let result = frame.map_err(|_| "no picture came".to_owned()).and_then(|frame| save_picture(frame, photo));
        report(is_photo, result);
        BUSY.store(false, Release);
    };
    if let Err(e) = std::thread::Builder::new().name("screenshot".into()).spawn(worker) {
        REQUEST.store(0, Release);
        *MAIL.lock().unwrap_or_else(|e| e.into_inner()) = None;
        report(is_photo, Err(e.to_string()));
        BUSY.store(false, Release);
        return false;
    }
    true
}

pub(crate) fn deliver(id: u64, picture: ScreenshotFrame) {
    if REQUEST.compare_exchange(id, 0, Acquire, Relaxed).is_ok() {
        let mail = MAIL.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((wanted, tx)) = mail.as_ref() && id == *wanted {
            let _ = tx.try_send(picture);
        }
    }
}

fn report(photo: bool, result: Result<PathBuf, String>) {
    let notice = match result {
        Ok(path) => {
            tracing::info!(path = %path.display(), "screenshot: saved");
            if photo {
                let profile = std::env::var_os("USERPROFILE").unwrap_or_default();
                let short = path.strip_prefix(profile).unwrap_or(&path);
                ScreenshotNotice::PhotoSaved(Line::format(format_args!("{}", short.display())))
            } else {
                ScreenshotNotice::Saved(Line::format(format_args!("{}", path.file_name().unwrap_or_default().to_string_lossy())))
            }
        }
        Err(error) => {
            tracing::warn!(%error, "screenshot: not saved");
            let why = Line::format(format_args!("{error}"));
            if photo { ScreenshotNotice::PhotoFailed(why) } else { ScreenshotNotice::Failed(why) }
        }
    };
    publish_screenshot(notice);
}

fn shots_folder() -> Option<PathBuf> {
    let set = std::env::var("LARP_SCREENSHOT_DIR").ok().filter(|v| !v.trim().is_empty());
    let (home, choice) = HOME.get()?;
    folder_for(set.as_deref().or(choice.as_deref()), std::env::var_os("USERPROFILE").map(PathBuf::from), Some(home.clone()))
}


use windows_sys::Win32::System::SystemInformation::GetLocalTime;
fn folder_for(set: Option<&str>, profile: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    match set.map(str::trim).unwrap_or_default() {
        "" | "default" | "tequila" => home.map(|home| home.join("screenshots")),
        "pictures" => profile.map(|own| own.join("Pictures").join("Huatweni Launcher")),
        "captures" => profile.map(|own| own.join("Videos").join("Captures")),
        path => Some(PathBuf::from(path)),
    }
}

fn time() -> String {
    // SAFETY: plain numbers, filled in by a plain question.
    let t = unsafe {
        let mut t = std::mem::zeroed();
        GetLocalTime(&mut t);
        t
    };
    format!("{:04}-{:02}-{:02}_{:02}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}

fn save_picture(frame: ScreenshotFrame, photo: Option<Photo>) -> Result<PathBuf, String> {
    let (buffer, footprint) = frame.ready().ok_or("GPU readback timed out")?;
    let f = footprint.Footprint;
    let (w, h, pitch) = (f.Width as usize, f.Height as usize, f.RowPitch as usize);
    let stride = pixel_size(f.Format);
    if stride == 0 || w == 0 || h == 0 || pitch < w * stride {
        return Err("unsupported frame format".into());
    }
    let white = if crate::hdr::hdr_active() { crate::hdr::paper_white().clamp(80.0, 500.0) } else { 0.0 };
    let mut data = std::ptr::null_mut();
    // SAFETY: the queue fence has completed and the ring slot stays ours until
    // frame drops. The last row need not have trailing pitch padding.
    let rgb = unsafe {
        buffer.Map(0, None, Some(&mut data)).map_err(|e| e.to_string())?;
        let rows = std::slice::from_raw_parts(data.cast::<u8>().add(footprint.Offset as usize), pitch * (h - 1) + w * stride);
        let rgb = pixels(rows, [w, h], pitch, f.Format, white, photo.is_some());
        buffer.Unmap(0, None);
        rgb
    };
    drop(frame);
    let (dir, stem) = match photo {
        Some((stem, folder)) => (folder(), stem),
        None => (shots_folder().ok_or("there is no folder for it")?, format!("Huatweni_{}", time())),
    };
    let png = crate::capture::png_bytes(w as u32, h as u32, &rgb);
    save_unique(&dir, &stem, &png).map_err(|e| format!("{}: {e}", dir.display()))
}

fn save_unique(dir: &Path, stem: &str, png: &[u8]) -> std::io::Result<PathBuf> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    for n in 0..1000 {
        let path = dir.join(if n == 0 { format!("{stem}.png") } else { format!("{stem}_{n}.png") });
        let mut file = match std::fs::File::create_new(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            other => other?,
        };
        file.write_all(png)?;
        return Ok(path);
    }
    Err(std::io::Error::other("every name for it is taken"))
}

fn pixel_size(format: DXGI_FORMAT) -> usize {
    if format == DXGI_FORMAT_R16G16B16A16_FLOAT { 8 } else if readable(format) { 4 } else { 0 }
}

fn pixels(rows: &[u8], [w, h]: [usize; 2], pitch: usize, format: DXGI_FORMAT, white: f32, photo: bool) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 3);
    for row in rows.chunks(pitch).take(h) {
        let stride = pixel_size(format);
        for p in row[..w * stride].chunks_exact(stride) {
            if format == DXGI_FORMAT_R16G16B16A16_FLOAT {
                // scRGB is linear BT.709, where 1.0 corresponds to 80 nits.
                out.extend([0, 2, 4].map(|i| {
                    let light = crate::capture::half(u16::from_le_bytes([p[i], p[i + 1]])).max(0.0);
                    if white <= 0.0 {
                        return srgb(light);
                    }
                    let light = f64::from(light * 80.0 / white);
                    let mapped = if photo { bent(light) } else { light };
                    (mapped.min(1.0).powf(1.0 / 2.2) * 255.0).round() as u8
                }));
            } else if is_hdr10_format(format) {
                let word = u32::from_le_bytes([p[0], p[1], p[2], p[3]]);
                let c = [0, 10, 20].map(|shift| f64::from((word >> shift) & 1023u32) / 1023.0);
                let rgb = if white > 0.0 { dimmed(c, f64::from(white), photo) } else { c };
                out.extend(rgb.map(|v| (v * 255.0).round() as u8));
            } else if is_bgr8_format(format) {
                out.extend([p[2], p[1], p[0]]);
            } else {
                out.extend_from_slice(&p[..3]);
            }
        }
    }
    out
}

/// Light of a picture in HDR, 1 being white, for one that has no more than that: as it is up to half of it, then bent. (Tequila's, `larp-gpu/src/capture.rs`.)
fn bent(light: f64) -> f64 {
    const KNEE: f64 = 0.5;
    if light <= KNEE { light } else { KNEE + (1.0 - KNEE) * (light - KNEE) / (1.0 - 2.0 * KNEE + light) }
}

/// A colour for a screen in HDR as an ordinary one shows it, where white is `white` nits: brighter ones are white, unless they are to `bend`.
fn dimmed(c: [f64; 3], white: f64, bend: bool) -> [f64; 3] {
    let nits = c.map(|c| {
        let p = c.powf(1.0 / 78.84375);
        10000.0 * ((p - 0.8359375).max(0.0) / (18.8515625 - 18.6875 * p)).powf(1.0 / 0.1593017578125)
    });
    // BT.2020 to BT.709.
    const NARROW: [[f64; 3]; 3] = [[1.6604910, -0.5876411, -0.0728499], [-0.1245505, 1.1328999, -0.0083494], [-0.0181508, -0.1005789, 1.1187297]];
    NARROW.map(|row| (row.iter().zip(nits).map(|(m, n)| m * n).sum::<f64>() / white).max(0.0)).map(|light| if bend { bent(light) } else { light }.min(1.0).powf(1.0 / 2.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ffi::OsString;
    use std::path::PathBuf;

    #[test]
    fn f11_accepts_both_sdr8_and_hdr10_formats() {
        assert!(is_sdr8_format(DXGI_FORMAT_R8G8B8A8_UNORM));
        assert!(is_sdr8_format(DXGI_FORMAT_B8G8R8A8_UNORM));
        assert!(is_sdr8_format(DXGI_FORMAT_R8G8B8A8_UNORM_SRGB));
        assert!(is_hdr10_format(DXGI_FORMAT_R10G10B10A2_UNORM));
        assert!(!is_sdr8_format(DXGI_FORMAT_R10G10B10A2_UNORM));
    }

    #[test]
    fn hdr10_format_accepts_typeless_and_unorm() {
        assert!(is_hdr10_format(DXGI_FORMAT_R10G10B10A2_UNORM));
        assert!(is_hdr10_format(DXGI_FORMAT_R10G10B10A2_TYPELESS));
        assert!(!is_hdr10_format(DXGI_FORMAT_R8G8B8A8_UNORM));
        assert!(is_sdr8_format(DXGI_FORMAT_R8G8B8A8_TYPELESS));
        assert!(is_sdr8_format(DXGI_FORMAT_B8G8R8A8_TYPELESS));
    }

    #[test]
    fn calibration_folder_falls_back_to_sibling_hdrcalibration_when_unset_or_empty() {
        let explicit = folder_from(Some(OsString::from("C:/larp/hdrcalibration")), Some(OsString::from("C:/larp/screenshots")));
        assert_eq!(explicit, Some(PathBuf::from("C:/larp/hdrcalibration")));

        let fallback = folder_from(None, Some(OsString::from("C:/larp/screenshots")));
        assert_eq!(fallback, Some(PathBuf::from("C:/larp/hdrcalibration")));

        let empty_fallback = folder_from(Some(OsString::from("   ")), Some(OsString::from("C:/larp/screenshots")));
        assert_eq!(empty_fallback, Some(PathBuf::from("C:/larp/hdrcalibration")));

        assert_eq!(folder_from(None, None), None);
    }

    #[test]
    fn downsample_and_lhdr_encode_round_trip_paper_white() {
        let pq_word = crate::hdr::pq_word([255, 255, 255], 203.0);
        let mut rows = Vec::new();
        for _ in 0..4 {
            rows.extend_from_slice(&pq_word.to_le_bytes());
        }
        let img = downsample_hdr10(&rows, 2, 2, 8, 203.0, false);
        assert_eq!((img.0, img.1), (2, 2));
        assert_eq!(img.2.len(), 12);
        for &c in &img.2 {
            assert!((c - 1.0).abs() < 0.05, "expected ~1.0 AP1 paper white, got {c}");
        }
        let lhdr = encode_lhdr(&img, &img, 203.0, 1000.0).expect("valid lhdr");
        assert_eq!(&lhdr[0..4], b"LHDR");
        assert_eq!(u32::from_le_bytes(lhdr[4..8].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(lhdr[8..12].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(lhdr[12..16].try_into().unwrap()), 2);
        assert_eq!(lhdr.len(), 24 + 2 * 2 * 3 * 2 * 2);
    }
}

#[cfg(test)]
mod screenshot_notice_tests {
    use super::*;

    #[test]
    fn writer_returns_the_path_or_error_to_input_tick() {
        let path = std::path::Path::new("screenshots/test.png");
        report(false, Ok(path.to_owned()));
        view_changed(true);
        assert!(notice_pending());
        let Some(ScreenshotNotice::Saved(saved)) = take_notice() else { panic!("missing path") };
        assert_eq!(saved.as_str(), "test.png");
        assert_eq!(take_notice(), Some(ScreenshotNotice::ViewChanged(true)));
        assert!(take_notice().is_none());
        report(true, Err("disk full".into()));
        assert_eq!(take_notice(), Some(ScreenshotNotice::PhotoFailed(Line::format(format_args!("disk full")))));
    }

    #[test]
    fn default_folder_follows_the_shared_saves() {
        let home = PathBuf::from("shared");
        assert_eq!(folder_for(Some("default"), None, Some(home.clone())), Some(home.join("screenshots")));
        assert_eq!(folder_for(Some("captures"), Some(home.clone()), None), Some(home.join("Videos/Captures")));
        assert_eq!(folder_for(Some("D:/shots"), None, None), Some(PathBuf::from("D:/shots")));
    }

    #[test]
    fn picture_uses_plain_composition_without_waiting_and_yields_to_diagnostics() {
        let shot = with_picture(Reads::default(), 8);
        assert!(shot.picture() && !shot.now && !shot.scene);
        assert_eq!((shot.bundle_gen, shot.bundle_slot), (8, PICTURE_SLOT));
        let diagnostic = Reads { bundle_gen: 4, bundle_slot: 1, ..Reads::default() };
        assert_eq!(with_picture(diagnostic, 8), diagnostic);
        assert!(!diagnostic.picture());
    }

    #[test]
    fn png_rows_and_photo_highlights_match_native() {
        let sc = [0, 0x3c, 0, 0x38, 0, 0xbc, 0, 0];
        let linear = |white| pixels(&sc, [1, 1], 8, DXGI_FORMAT_R16G16B16A16_FLOAT, white, false);
        assert_eq!(linear(0.), [255, 188, 0]);
        assert_eq!(linear(160.), [186, 136, 0]);
        let padded = [1,2,3,4,0,0,0,0,5,6,7,8];
        assert_eq!(pixels(&padded, [1,2], 8, DXGI_FORMAT_B8G8R8A8_UNORM, 150., false), [3,2,1,7,6,5]);
        let bright = (700u32 * (1 + 1024 + 1024*1024)).to_le_bytes();
        let hdr = |photo| pixels(&bright, [1,1], 4, DXGI_FORMAT_R10G10B10A2_UNORM, 150., photo);
        assert_eq!(pixels(&bright, [1,1], 4, DXGI_FORMAT_R10G10B10A2_UNORM, 0., false), [174; 3]);
        assert_eq!(hdr(false), [255; 3]);
        assert!((200..255).contains(&hdr(true)[0]));
    }

    #[test]
    fn a_second_picture_in_the_same_second_never_overwrites_the_first() {
        let dir = std::env::temp_dir().join(format!("huatweni-shot-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let stem = "Huatweni_2026-01-02_03-04-05";
        let a = save_unique(&dir, stem, &[1]).unwrap();
        let b = save_unique(&dir, stem, &[2]).unwrap();
        assert_eq!(b, dir.join(format!("{stem}_1.png")));
        assert_eq!(std::fs::read(&a).unwrap(), [1]);
        std::fs::remove_file(a).unwrap();
        std::fs::remove_file(b).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
