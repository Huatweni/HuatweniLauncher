//! Tequila's own programs for the title's heaviest full-screen passes and light volumes, carried by the engine.
//!
//! The sources are Tequila 0.7.1's, unchanged (`shaders/tequila`, GPL-3.0-or-later). `tools/tequila-shaders.py` swaps
//! their declarations for this engine's table lists and writes `builtin/tequila.bin`: per program what it binds and its
//! containers. Constants come as root constant buffers (`space2`), the slots of its views as each table's list
//! (`space3`), and the bytes its raw views begin early as one user-data dword ([`crate::pipeline::host::USER_RAW_SHIFTS`]).
//!
//! On NVIDIA only, where they were measured (RTX 3080, 1440p). `LARP_FAST_SHADERS=0` runs the translations.
//! A program the shader folder has a file for takes the folder's.

use super::{File, ReplacementHash};
use larp_shader::RootType;
use larp_shader::emit::{HostShader, PromoCbv, SLOT_TABLES, UserData};
use crate::pipeline::host::USER_RAW_SHIFTS;
use std::collections::HashMap;
use std::path::Path;
use std::sync::{LazyLock, OnceLock};

const BLOB: &[u8] = include_bytes!("builtin/tequila.bin");
const MAGIC: &[u8; 8] = b"HWFP0001";
const STAGES: [&str; 2] = ["compute", "pixel"];

/// What one program binds beside the translation's own interface.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Binds {
    /// It reads a table's list itself: every entry must be a plain slot, without shift bits.
    lists: bool,
    /// The user-data dword of its raw views' early bytes.
    shift: Option<u32>,
    /// (root parameter, entries) of the tables' lists it reads.
    tables: Vec<(u8, u32)>,
    promo: Vec<PromoCbv>,
    /// (root parameter, entry) of the views it takes from the lists.
    entries: Vec<(u8, u32)>,
    /// (root parameter, entry, two-bit field) of its raw views.
    shifts: Vec<(u8, u32, u8)>,
}

/// What the blob says in place of whether a program reads the table lists: it is bound as the translation is.
const PLAIN: u8 = 2;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    fn u32(&mut self) -> Option<u32> {
        self.take(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
}

fn read(r: &mut Reader) -> Option<((ReplacementHash, &'static str), Result<File, String>)> {
    let hash = u64::from(r.u32()?) | u64::from(r.u32()?) << 32;
    let stage = *STAGES.get(usize::from(r.u8()?))?;
    let lists = r.u8()?;
    // Bound as the translation is, like a file of the folder.
    let plain = lists == PLAIN;
    let mut binds = Binds { lists: lists != 0, ..Binds::default() };
    let shift = r.u16()?;
    binds.shift = (shift != u16::MAX).then_some(u32::from(shift));
    for _ in 0..r.u8()? {
        binds.tables.push((r.u8()?, r.u32()?));
    }
    for _ in 0..r.u8()? {
        binds.promo.push(PromoCbv { reg: r.u8()?, table_slot: r.u8()?, entry_idx: r.u16()?, max_bytes: r.u32()? });
    }
    for _ in 0..r.u16()? {
        binds.entries.push((r.u8()?, r.u32()?));
    }
    for _ in 0..r.u8()? {
        binds.shifts.push((r.u8()?, r.u32()?, r.u8()?));
    }
    let (len, wide_len) = (r.u32()? as usize, r.u32()? as usize);
    let (code, wide) = (r.take(len)?, r.take(wide_len)?);
    let name = format!("{hash:016x}.{stage}.dxil");
    let one = |code: &[u8]| {
        super::load_bytes(Path::new(&name), code.to_vec()).map(|(_, mut file)| {
            if !plain {
                file.packed_shifts = !binds.lists;
                file.binds = Some(binds.clone());
            }
            file
        })
    };
    let file = one(code).and_then(|mut file| {
        file.wide = Some(Box::new(one(if wide.is_empty() { code } else { wide })?));
        Ok(file)
    });
    Some(((ReplacementHash(hash), stage), file))
}

/// The programs of the blob; a damaged one is left out with one line and its translation is used.
fn programs() -> &'static HashMap<(ReplacementHash, &'static str), File> {
    static PROGRAMS: OnceLock<HashMap<(ReplacementHash, &'static str), File>> = OnceLock::new();
    PROGRAMS.get_or_init(|| {
        let mut found = HashMap::new();
        let mut r = Reader(BLOB);
        if r.take(8) != Some(MAGIC) {
            tracing::warn!("fast programs: not readable; the translations are used");
            return found;
        }
        for _ in 0..r.u32().unwrap_or(0) {
            match read(&mut r) {
                Some((key, Ok(file))) => {
                    found.insert(key, file);
                }
                Some((key, Err(why))) => {
                    tracing::warn!(hash = format_args!("{:016x}", key.0.0), "fast program refused ({why}); the translation is used");
                }
                None => {
                    tracing::warn!("fast programs: cut short; the translations are used for the rest");
                    break;
                }
            }
        }
        tracing::info!(programs = found.len(), "Tequila's programs for the heaviest passes are used (LARP_FAST_SHADERS=0: the translations)");
        found
    })
}

pub(super) fn on() -> bool {
    static ON: LazyLock<bool> = LazyLock::new(|| std::env::var("LARP_FAST_SHADERS").map_or(true, |v| !super::off_value(&v)));
    *ON
}

/// The engine's own program for `hash`, if it has one and the host is to run it.
pub(super) fn get(hash: ReplacementHash, stage: &'static str) -> Option<&'static File> {
    static NVIDIA: OnceLock<bool> = OnceLock::new();
    if !on() || !*NVIDIA.get_or_init(super::nvidia_host) || skipped(hash) {
        return None;
    }
    programs().get(&(hash, stage))
}

/// With HDR tone mapping joined in, the composites are the translation's. (Without it they take the vignette's strength
/// from the layer's constants, as the translation does.)
fn skipped(hash: ReplacementHash) -> bool {
    larp_shader::emit::hdr_join::joined(hash.0)
}

/// Declares what the program binds in `host`, whose user data lies at its sparse places.
pub(super) fn declare(binds: &Binds, host: &mut HostShader) {
    host.flat_tables = binds.tables.clone();
    host.promo_cbvs = binds.promo.clone();
    host.user_data.retain(|u| {
        !matches!(u.root, RootType::Other(larp_shader::emit::USER_PROMO_DELTAS | larp_shader::emit::USER_PROMO_DELTAS_WIDE))
            && binds.shift != Some(u.index)
    });
    if let Some(index) = binds.shift {
        for &(slot, entry, field) in &binds.shifts {
            let root = RootType::Other(USER_RAW_SHIFTS + u32::from(field));
            host.user_data.push(UserData { index, slot, root, dword: entry, sparse: index });
        }
    }
    host.user_data.sort_by_key(|u| u.index);
    if binds.lists && !host.root_srvs.contains(&SLOT_TABLES) {
        host.root_srvs.push(SLOT_TABLES);
    }
}

/// After the replacement's code is in place: which entries it takes as a view's slot.
pub(super) fn settle(binds: &Binds, host: &mut HostShader) {
    declare(binds, host);
    if !binds.lists {
        host.root_srvs.retain(|&s| s != SLOT_TABLES);
        host.slot_views.clear();
    }
    host.slot_views.extend_from_slice(&binds.entries);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_program_is_whole_and_binds_what_it_declares() {
        let programs = programs();
        assert_eq!(programs.len(), u32::from_le_bytes(BLOB[8..12].try_into().unwrap()) as usize);
        assert!(programs.len() >= 60);
        for ((hash, stage), file) in programs {
            let at = format!("{:016x}.{stage}", hash.0);
            for file in [Some(file), file.wide.as_deref()].into_iter().flatten() {
                assert!(!file.digest_set, "{at}: compiled with validation");
                let Some(binds) = file.binds.as_ref() else {
                    // Bound as the translation is.
                    assert!(file.bindings.iter().all(|b| b.space == 0 || (b.space == 1 && matches!(b.lower, 252 | 253))), "{at}");
                    continue;
                };
                let cap = if *stage == "pixel" { 4 } else { 8 };
                assert!(binds.promo.iter().all(|c| c.reg < cap && c.max_bytes > 0 && c.max_bytes <= larp_shader::emit::PROMO_CBV_MAX_BYTES), "{at}");
                for &(table, entry) in &binds.entries {
                    assert!(binds.tables.iter().any(|&(t, n)| t == table && entry < n), "{at}");
                }
                for &(table, entry, field) in &binds.shifts {
                    assert!(field < 16 && binds.entries.contains(&(table, entry)), "{at}");
                }
                for b in &file.bindings {
                    let known = match b.space {
                        2 => b.kind == 2 && (b.lower..=b.upper).all(|r| binds.promo.iter().any(|c| u32::from(c.reg) == r)),
                        3 => b.kind == 2 && (b.lower..=b.upper).all(|r| binds.tables.iter().any(|t| u32::from(t.0) == r)),
                        1 => b.kind == 4 && (b.lower == 252) == binds.lists || matches!(b.lower, 253 | 255) || b.lower < 128,
                        0 => matches!(b.kind, 1 | 2),
                        50 => super::super::layer_constants_binding(b),
                        _ => false,
                    };
                    assert!(known, "{at}: {b}");
                }
            }
        }
    }
}
