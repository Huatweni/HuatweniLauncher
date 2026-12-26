//! The sun's shadows: how far they reach, and that they stay whole.
//!
//! The engine lowers them with the card's load (fewer steps, half the size) and draws none past about 160 m, so that shadows are missing until one is
//! close and come and go. Here the last step ends farther away ([`CSM_REACH`]), the nearest covers the whole view and the engine's own scaler is held
//! at its top level. The same as the other way to run the game has it (`larp-hle` `crashguard/csm.rs`, after Piña Colada v36).
use std::ffi::c_void;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

fn asked(value: Option<&str>, unset: bool) -> bool {
    match value.map(|v| v.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") => unset,
        Some("0" | "off" | "false" | "no") => false,
        Some("1" | "on" | "true" | "yes") => true,
        _ => unset,
    }
}

// Retail build CSM resolution table (.rdata) read by `ComputeDirectionalShadowRes` (+0x01CE8BB0):
// `[low=1536, medium=1280, high=2048, ultra=4096]`. Texture size is `(res, res * 4)`.
const CSM_RES_TABLE_RVA: usize = 0x063D_EFF8;
const CSM_RES_TABLE_STOCK: [u8; 16] = [
    0x00, 0x06, 0x00, 0x00, // low    = 1536
    0x00, 0x05, 0x00, 0x00, // medium = 1280
    0x00, 0x08, 0x00, 0x00, // high   = 2048
    0x00, 0x10, 0x00, 0x00, // ultra  = 4096
];

// Retail build `ApplyPSSMSplits(lambda: f32)` (+0x00CC1690) and its 5 live cascade split floats.
const CSM_PSSM_RVA: usize = 0x00CC_1690;
const CSM_PSSM_ENTRY: [u8; 12] = [
    0x41, 0x56, // push r14
    0x56, // push rsi
    0x57, // push rdi
    0x53, // push rbx
    0x48, 0x81, 0xEC, 0xC8, 0x01, 0x00, 0x00, // sub rsp, 0x1C8
];
const CSM_SPLITS_RVA: usize = 0x084D_DB40;
/// Cascades drawn now, written by `+0x980640`.
const CSM_STEPS_RVA: usize = 0x084D_DBDC;
/// Cascades set up, 4 in play.
const CSM_STEPS_SET_RVA: usize = 0x084D_DBE0;

// Retail build `ShouldUseHalfResShadows(mgr) -> bool` (+0x03282450), sole caller +0x0146E483.
// Returning 1 flips `0x084DDA01` (`g_useHalfResShadowMap`), dropping the entire CSM shadow map
// from full-res (`0x084DCBF0`) to half-res (`0x084DCBF8`) regardless of camera distance.
const CSM_HALFRES_RVA: usize = 0x0328_2450;
const CSM_HALFRES_ENTRY: [u8; 6] = [
    0x56, // push rsi
    0x57, // push rdi
    0x48, 0x83, 0xEC, 0x58, // sub rsp, 0x58
];

// Retail build tight-bubble Cascade 0 override (`call 0x002EE0F0` at +0x0098142E inside
// `0x00980CB0`). When `0x002EE0F0` returns true, Cascade 0's full-screen frustum sphere is
// blended into a small character/center bubble, pushing nearby screen-edge shadows into Cascade 1.
// Replacing the call with `xor eax, eax; nop; nop; nop` takes the title's own full-frustum path.
const CSM_TIGHT_C0_CALL_RVA: usize = 0x0098_142E;
const CSM_TIGHT_C0_STOCK: [u8; 5] = [0xE8, 0xBD, 0xCC, 0x96, 0xFF];
const CSM_TIGHT_C0_NOP: [u8; 5] = [0x31, 0xC0, 0x90, 0x90, 0x90];

// The last cascade ends at 159 to 188 m by the camera, and +0x97DB60 draws none past the 170.0 its
// `vbroadcastss xmm0, [rip+..]` reads. In a low sun the shade of buildings lies farther away than
// that: it is light there and goes dark as one comes close. The other cascades keep their ends.
const CSM_CAP_RVA: usize = 0x0097_DFB3;
const CSM_CAP_STOCK: [u8; 9] = [0xC4, 0xE2, 0x79, 0x18, 0x05, 0xC4, 0x38, 0x7E, 0x05];
/// The same instruction reading the title's 1000.0 at `+0x6159C28`.
const CSM_CAP_FAR: [u8; 9] = [0xC4, 0xE2, 0x79, 0x18, 0x05, 0x6C, 0xBC, 0x7D, 0x05];
/// The last end the title makes for a camera on foot, metres, and the range outdoors.
const CSM_OWN_END: f32 = 158.9;
const CSM_OWN_ENDS: std::ops::RangeInclusive<f32> = 60.0..=260.0;
/// `LARP_CSM_REACH` where it is not set, metres.
const CSM_REACH: f32 = 320.0;
/// The reach in use (f32 bits), 0 for the title's own.
static CSM_REACH_BITS: AtomicU32 = AtomicU32::new(0);
/// The end put there last (f32 bits): met again, it is ours and not the title's.
static CSM_LAST_PUT: AtomicU32 = AtomicU32::new(0);

static CSM_BASE: AtomicUsize = AtomicUsize::new(0);
static CSM_PSSM_ORIG: AtomicUsize = AtomicUsize::new(0);
static CSM_LAMBDA_BITS: AtomicU32 = AtomicU32::new(0);
static CSM_LAST_STOCK_LAMBDA: AtomicU32 = AtomicU32::new(u32::MAX);
static CSM_LAST_C0_HALF_M: AtomicU32 = AtomicU32::new(u32::MAX);
static CSM_LOG_COUNT: AtomicU32 = AtomicU32::new(0);
static CSM_HALFRES_ORIG: AtomicUsize = AtomicUsize::new(0);
static CSM_HALFRES_BLOCKED: AtomicU64 = AtomicU64::new(0);
static CSM_LAST_TIER: AtomicU32 = AtomicU32::new(u32::MAX);
static CSM_TIER_LOGS: AtomicU32 = AtomicU32::new(0);
static CSM_WATCH: Mutex<Watch> = Mutex::new(Watch::new());

/// The five tiers of the title's shadow scaler: 0x30 bytes each, first at `mgr + 0x44`. `+4` = sun
/// cascades drawn: `+0x980640` takes the smaller of it and the setting. No tier allows more than 3
/// in play (seen: `[4, 0, 3, 3, 3]`), so with the scaler on the fourth is never drawn.
const CSM_TIERS: usize = 5;
const CSM_TIER_TOP: i32 = 4;
const CSM_REPORT: Duration = Duration::from_secs(30);

/// What the title's scaler would have done to the sun's shadows, for the log.
struct Watch {
    since: Option<Instant>,
    last: Option<(i32, bool)>,
    frames: u32,
    changes: u32,
    half: u32,
    tiers: [u32; CSM_TIERS],
}

impl Watch {
    const fn new() -> Self {
        Self {
            since: None,
            last: None,
            frames: 0,
            changes: 0,
            half: 0,
            tiers: [0; CSM_TIERS],
        }
    }

    /// Counts one frame's choice of the title; true when a report is due.
    fn frame(&mut self, tier: i32, half: bool, now: Instant) -> bool {
        self.frames += 1;
        self.half += u32::from(half);
        if let Some(count) = usize::try_from(tier).ok().and_then(|t| self.tiers.get_mut(t)) {
            *count += 1;
        }
        self.changes += u32::from(self.last.is_some_and(|last| last != (tier, half)));
        self.last = Some((tier, half));
        now.duration_since(*self.since.get_or_insert(now)) >= CSM_REPORT
    }

    /// The counts so far; counting starts again, the last choice stays known.
    fn take(&mut self, now: Instant) -> Self {
        let last = self.last;
        let mut taken = std::mem::replace(self, Self::new());
        self.last = last;
        self.since = Some(now);
        taken.last = last;
        taken
    }
}

/// Counts what the title chose this frame and reports it every 30 seconds.
fn csm_watch(tier: i32, half: bool) {
    let now = Instant::now();
    let Ok(mut watch) = CSM_WATCH.try_lock() else {
        return;
    };
    if watch.frame(tier, half, now) {
        let last = watch.take(now);
        drop(watch);
        let base = CSM_BASE.load(Ordering::Acquire);
        // SAFETY: `base` is the mapped title's; both are aligned plain data of the verified build.
        let (steps, ends) = if base == 0 {
            (0, [0.0; 5])
        } else {
            unsafe {
                (
                    std::ptr::read_unaligned((base + CSM_STEPS_RVA) as *const i32),
                    std::ptr::read_unaligned((base + CSM_SPLITS_RVA) as *const [f32; 5]),
                )
            }
        };
        tracing::info!(
            "sun shadows: {steps} steps drawn, ends {ends:.0?} m; the last {} frames: the game wanted its lower shadow levels in {} (half size in {}) and changed its mind {} times; frames by level 0-4: {:?}; all drawn at the top level (LARP_CSM_NO_HALFRES=0 lets the game choose)",
            last.frames,
            last.tiers[..CSM_TIERS - 1].iter().sum::<u32>(),
            last.half,
            last.changes,
            last.tiers
        );
    }
}

extern "system" fn csm_no_halfres_detour(mgr: *const c_void) -> u8 {
    type Original = extern "system" fn(*const c_void) -> u8;
    // SAFETY: [`install`] stored the trampoline with this exact Win64 ABI (`rcx -> al`).
    let original: Original = unsafe { std::mem::transmute(CSM_HALFRES_ORIG.load(Ordering::Acquire)) };
    let stock = original(mgr);
    if !mgr.is_null() {
        // SAFETY: `mgr` is the live `CDynamicShadowQuality` singleton (`[0xAB7F990]`):
        // `+0x184` = active dynamic tier (0..4, 4 = max), `+0x18D` = dynamic throttling enabled,
        // `+0x1A6` = forced half-res flag. Locking these prevents the console performance scaler
        // from dropping cascades (4 -> 3/2), widening blur (`0x84DDF38=30`), or switching to half-res.
        unsafe {
            let p = mgr as *mut u8;
            let tier_ptr = p.add(0x184).cast::<i32>();
            let enabled_ptr = p.add(0x18D);
            let force_half_ptr = p.add(0x1A6);
            let prev_tier = std::ptr::read_unaligned(tier_ptr);
            let prev_enabled = std::ptr::read_unaligned(enabled_ptr);
            let prev_force_half = std::ptr::read_unaligned(force_half_ptr);
            std::ptr::write_unaligned(tier_ptr, CSM_TIER_TOP);
            std::ptr::write_unaligned(enabled_ptr, 0);
            std::ptr::write_unaligned(force_half_ptr, 0);
            let packed = ((prev_tier as u32) & 0xFF)
                | (u32::from(prev_enabled) << 8)
                | (u32::from(prev_force_half) << 16);
            csm_watch(prev_tier, stock != 0);
            let before = CSM_LAST_TIER.swap(packed, Ordering::Relaxed);
            if before == u32::MAX {
                let of = |tier: usize, at: usize| p.add(0x44 + tier * 0x30 + at);
                let cascades: [i32; CSM_TIERS] =
                    std::array::from_fn(|t| std::ptr::read_unaligned(of(t, 4).cast::<i32>()));
                tracing::info!(
                    "sun shadows: the game's levels 0-4 draw at most {cascades:?} shadow steps"
                );
            }
            // The title changes its mind many times a minute: the first few, then the report.
            if before != packed && CSM_TIER_LOGS.fetch_add(1, Ordering::Relaxed) < 8 {
                tracing::info!(
                    stock_tier = prev_tier,
                    stock_dyn_enabled = prev_enabled,
                    stock_force_half = prev_force_half,
                    stock_halfres = stock,
                    "hook: CSM dynamic shadow throttling suppressed (locked tier=4, enabled=0, full-res)"
                );
            }
        }
    }
    if stock != 0 {
        let count = CSM_HALFRES_BLOCKED.fetch_add(1, Ordering::Relaxed) + 1;
        if count == 1 {
            tracing::info!(
                "hook: blocked dynamic half-res CSM shadow fallback (forced full-res)"
            );
        }
    }
    0
}

fn parse_csm_res(value: Option<&str>) -> Option<u32> {
    let trimmed = value?.trim();
    if trimmed.is_empty()
        || matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "0" | "off" | "stock" | "false"
        )
    {
        return None;
    }
    match trimmed.parse::<u32>() {
        Ok(res) if (1024..=4096).contains(&res) && res.is_multiple_of(256) => Some(res),
        _ => {
            tracing::warn!(
                "LARP_CSM_RES={trimmed}: expected a multiple of 256 in 1024..=4096 (e.g. 2560 or 3072); keeping stock"
            );
            None
        }
    }
}

fn parse_csm_lambda(value: Option<&str>) -> Option<f32> {
    let trimmed = value?.trim();
    if trimmed.is_empty()
        || matches!(
            trimmed.to_ascii_lowercase().as_str(),
            "0" | "off" | "stock" | "false"
        )
    {
        return None;
    }
    match trimmed.parse::<f32>() {
        Ok(lambda) if lambda.is_finite() && (0.10..=0.99).contains(&lambda) => Some(lambda),
        _ => {
            tracing::warn!(
                "LARP_CSM_LAMBDA={trimmed}: expected a float in 0.10..=0.99 (stock is 0.90, e.g. 0.78); keeping stock"
            );
            None
        }
    }
}

/// `LARP_CSM_REACH`: metres to which the sun's shadows are drawn, `None` for the title's own.
fn parse_csm_reach(value: Option<&str>) -> Option<f32> {
    match value.map(str::trim) {
        None | Some("" | "on" | "true") => Some(CSM_REACH),
        Some("0" | "off" | "stock" | "title" | "false") => None,
        Some(v) => match v.parse::<f32>() {
            Ok(metres) if (180.0..=1000.0).contains(&metres) => Some(metres),
            _ => {
                tracing::warn!("LARP_CSM_REACH={v}: expected metres in 180..=1000 or 0; the default {CSM_REACH} is used");
                Some(CSM_REACH)
            }
        },
    }
}

/// The last cascade's end for the title's own `end`: as much farther as `reach` is than the end it
/// has on foot. Another value (indoors, a scene, the one `put` here before) stays.
fn csm_last_end(end: f32, reach: f32, put: f32) -> f32 {
    if reach > CSM_OWN_END && end != put && CSM_OWN_ENDS.contains(&end) { end * (reach / CSM_OWN_END) } else { end }
}

extern "system" fn csm_pssm_detour(stock_lambda: f32) {
    type Original = extern "system" fn(f32);
    // SAFETY: [`install`] stored the trampoline with this exact Win64 ABI (`xmm0: f32 -> void`).
    let original: Original = unsafe { std::mem::transmute(CSM_PSSM_ORIG.load(Ordering::Acquire)) };
    let lambda = f32::from_bits(CSM_LAMBDA_BITS.load(Ordering::Relaxed));
    let active_lambda = if stock_lambda > 0.0 && lambda > 0.0 { lambda } else { stock_lambda };
    original(active_lambda);
    let base = CSM_BASE.load(Ordering::Acquire);
    if base != 0 {
        let reach = super::live::value("LARP_CSM_REACH").unwrap_or_else(|| f32::from_bits(CSM_REACH_BITS.load(Ordering::Relaxed)));
        if reach > 0.0 {
            // SAFETY: the title's `i32` count of cascades and the end of the fourth, aligned; the
            // thread that calls this wrote them just now and reads them next.
            unsafe {
                let last = (base + CSM_SPLITS_RVA + 16) as *mut f32;
                if ((base + CSM_STEPS_SET_RVA) as *const i32).read_volatile() == 4 {
                    let end = csm_last_end(last.read_volatile(), reach, f32::from_bits(CSM_LAST_PUT.load(Ordering::Relaxed)));
                    CSM_LAST_PUT.store(end.to_bits(), Ordering::Relaxed);
                    last.write_volatile(end);
                }
            }
        }
        // SAFETY: `CSM_SPLITS_RVA` holds the five live `f32` cascade splits written by `original`.
        let splits: [f32; 5] =
            unsafe { std::ptr::read_unaligned((base + CSM_SPLITS_RVA) as *const [f32; 5]) };
        let c0_bucket = (splits[1].max(0.0) * 2.0) as u32;
        let prev_lambda = CSM_LAST_STOCK_LAMBDA.swap(stock_lambda.to_bits(), Ordering::Relaxed);
        let prev_c0 = CSM_LAST_C0_HALF_M.swap(c0_bucket, Ordering::Relaxed);
        if (prev_lambda != stock_lambda.to_bits() || prev_c0 != c0_bucket)
            && CSM_LOG_COUNT.fetch_add(1, Ordering::Relaxed) < 32
        {
            tracing::info!(
                stock_lambda,
                active_lambda,
                near = splits[0],
                c0 = splits[1],
                c1 = splits[2],
                c2 = splits[3],
                c3 = splits[4],
                "hook: CSM cascade splits updated"
            );
        }
    }
}

/// Optional CSM directional shadow tuning (`LARP_CSM_RES`, `LARP_CSM_LAMBDA`,
/// `LARP_CSM_REACH`, `LARP_CSM_NO_HALFRES`, `LARP_CSM_FULL_FRUSTUM`) for the verified retail build.
/// Default on: the last cascade reaching [`CSM_REACH`] metres, the near cascade across the full view, and the sun's shadows kept at the title's top
/// level. The title's own scaler never draws the last of the four cascades and halves the map with
/// the card's load: shadows at mid distance are missing until one is close. Other map sizes and
/// splits are opt-in.
pub(super) fn install(hash: &str, base: usize) {
    let res = parse_csm_res(std::env::var("LARP_CSM_RES").ok().as_deref());
    let lambda = parse_csm_lambda(std::env::var("LARP_CSM_LAMBDA").ok().as_deref());
    let no_halfres = asked(std::env::var("LARP_CSM_NO_HALFRES").ok().as_deref(), true);
    let full_frustum = asked(std::env::var("LARP_CSM_FULL_FRUSTUM").ok().as_deref(), true);
    let reach = parse_csm_reach(std::env::var("LARP_CSM_REACH").ok().as_deref());
    if res.is_none() && lambda.is_none() && reach.is_none() && !no_halfres && !full_frustum {
        return;
    }
    if hash != crate::title::BUILD {
        tracing::warn!("hook: CSM tuning requested but offsets are only verified for the retail build");
        return;
    }
    if let Some(res) = res {
        let mut patched = CSM_RES_TABLE_STOCK;
        patched[8..12].copy_from_slice(&res.to_le_bytes());
        // SAFETY: `CSM_RES_TABLE_RVA` is the verified 16-byte `.rdata` table on the build,
        // and no title code is running yet.
        match unsafe { larp_loader::patch(base + CSM_RES_TABLE_RVA, &CSM_RES_TABLE_STOCK, &patched) } {
            Ok(()) => tracing::info!(
                "hook: CSM high resolution patched: 2048 -> {res} ({res}x{})",
                res * 4
            ),
            Err(error) => tracing::warn!(%error, "hook: could not patch CSM resolution table"),
        }
    }
    // Past the cap a farther end would only spread the map: both or none.
    let reach = reach.filter(|metres| {
        // SAFETY: the verified 9-byte instruction on the build, no title code running yet.
        match unsafe { larp_loader::patch(base + CSM_CAP_RVA, &CSM_CAP_STOCK, &CSM_CAP_FAR) } {
            Ok(()) => {
                tracing::info!("hook: the sun's shadows reach {metres:.0} m, the game's own {CSM_OWN_END:.0} m (LARP_CSM_REACH=0: the game's own)");
                true
            }
            Err(error) => {
                tracing::warn!(%error, "hook: the sun's shadows end where the game has it");
                false
            }
        }
    });
    if lambda.is_some() || reach.is_some() {
        CSM_BASE.store(base, Ordering::Release);
        CSM_LAMBDA_BITS.store(lambda.unwrap_or(0.0).to_bits(), Ordering::Release);
        CSM_REACH_BITS.store(reach.unwrap_or(0.0).to_bits(), Ordering::Release);
        // SAFETY: `CSM_PSSM_RVA` is verified on the build, its first 12 bytes are whole
        // instructions with no branches or RIP-relative operands, and no title code runs yet.
        match unsafe {
            larp_loader::detour(
                base + CSM_PSSM_RVA,
                &CSM_PSSM_ENTRY,
                &[],
                csm_pssm_detour as *const () as usize,
                &CSM_PSSM_ORIG,
            )
        } {
            Ok(()) => tracing::info!(
                ?lambda,
                ?reach,
                "hook: CSM split override installed (stock lambda 0.90)"
            ),
            Err(error) => tracing::warn!(%error, "hook: could not install CSM PSSM lambda detour"),
        }
    }
    if no_halfres {
        CSM_BASE.store(base, Ordering::Release);
        // SAFETY: `CSM_HALFRES_RVA` is verified on the build, its first 6 bytes are whole
        // instructions with no branches or RIP-relative operands, and no title code runs yet.
        match unsafe {
            larp_loader::detour(
                base + CSM_HALFRES_RVA,
                &CSM_HALFRES_ENTRY,
                &[],
                csm_no_halfres_detour as *const () as usize,
                &CSM_HALFRES_ORIG,
            )
        } {
            Ok(()) => tracing::info!(
                "hook: the sun's shadows stay at the top level (LARP_CSM_NO_HALFRES=0 lets the game lower them)"
            ),
            Err(error) => tracing::warn!(%error, "hook: could not install CSM no-halfres detour"),
        }
    }
    if full_frustum {
        // SAFETY: `CSM_TIGHT_C0_CALL_RVA` is the verified 5-byte `call 0x002EE0F0` on the build,
        // and no title code is running yet.
        match unsafe {
            larp_loader::patch(
                base + CSM_TIGHT_C0_CALL_RVA,
                &CSM_TIGHT_C0_STOCK,
                &CSM_TIGHT_C0_NOP,
            )
        } {
            Ok(()) => tracing::info!(
                "hook: CSM Cascade 0 tight-bubble shrink disabled (LARP_CSM_FULL_FRUSTUM=1; full-screen C0)"
            ),
            Err(error) => tracing::warn!(%error, "hook: could not patch CSM Cascade 0 tight-bubble call"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CSM_CAP_FAR, CSM_CAP_RVA, CSM_REACH, CSM_REPORT, Watch, csm_last_end, parse_csm_lambda, parse_csm_reach, parse_csm_res};
    use std::time::Instant;

    #[test]
    fn the_suns_last_shadow_step_reaches_farther_and_only_once() {
        assert_eq!(parse_csm_reach(None), Some(CSM_REACH));
        assert_eq!(parse_csm_reach(Some("0")), None);
        assert_eq!(parse_csm_reach(Some("title")), None);
        assert_eq!(parse_csm_reach(Some("250")), Some(250.0));
        assert_eq!(parse_csm_reach(Some("5000")), Some(CSM_REACH));
        let far = csm_last_end(158.9, 320.0, 0.0);
        assert!((far - 320.0).abs() < 0.1);
        // Called again on its own answer, and where the title means something else.
        assert_eq!(csm_last_end(far, 320.0, far), far);
        assert_eq!(csm_last_end(20.0, 320.0, 0.0), 20.0);
        assert_eq!(csm_last_end(158.9, 0.0, 0.0), 158.9);
        // In a car the title's own end is farther.
        assert!((csm_last_end(188.0, 320.0, far) - 378.6).abs() < 0.1);
        // The instruction reads the title's 1000.0.
        let disp = i32::from_le_bytes(CSM_CAP_FAR[5..9].try_into().unwrap());
        assert_eq!(CSM_CAP_RVA as i64 + 9 + i64::from(disp), 0x615_9C28);
    }

    #[test]
    fn csm_env_parsers_validate_bounds() {
        assert_eq!(parse_csm_res(None), None);
        assert_eq!(parse_csm_res(Some("off")), None);
        assert_eq!(parse_csm_res(Some("1024")), Some(1024));
        assert_eq!(parse_csm_res(Some("2560")), Some(2560));
        assert_eq!(parse_csm_res(Some("3072")), Some(3072));
        assert_eq!(parse_csm_res(Some("4096")), Some(4096));
        assert_eq!(parse_csm_res(Some("768")), None);
        assert_eq!(parse_csm_res(Some("3000")), None);
        assert_eq!(parse_csm_res(Some("8192")), None);

        assert_eq!(parse_csm_lambda(None), None);
        assert_eq!(parse_csm_lambda(Some("stock")), None);
        assert_eq!(parse_csm_lambda(Some("0.10")), Some(0.10));
        assert_eq!(parse_csm_lambda(Some("0.78")), Some(0.78));
        assert_eq!(parse_csm_lambda(Some("0.99")), Some(0.99));
        assert_eq!(parse_csm_lambda(Some("0.01")), None);
        assert_eq!(parse_csm_lambda(Some("1.20")), None);
    }


    #[test]
    fn the_shadow_watch_counts_levels_and_changes() {
        let start = Instant::now();
        let mut watch = Watch::new();
        for (tier, half) in [(4, false), (3, true), (3, true), (9, true), (4, false)] {
            assert!(!watch.frame(tier, half, start));
        }
        assert!(watch.frame(4, false, start + CSM_REPORT));
        let last = watch.take(start + CSM_REPORT);
        assert_eq!((last.frames, last.half, last.changes), (6, 3, 3));
        assert_eq!(last.tiers, [0, 0, 0, 2, 3]);
        assert!(!watch.frame(3, false, start + CSM_REPORT));
        assert_eq!((watch.frames, watch.changes), (1, 1));
    }
}
