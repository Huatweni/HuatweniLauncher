//! Pausing stops the vehicle distance update, but positions keep arriving. The update
//! has space for 256 distances, up to seven per position including the vehicle itself.
//! Based on PengVIn 789ee140 and Suspect's six-camera bound (GPL-3.0-or-later).
use std::mem::MaybeUninit;

const LIMIT: usize = 256 / 7 - 1;
const COUNT: usize = 0x4cc;
const ENTRIES: usize = 0x4d0;
const APPEND: usize = 0x314_bc94;
const READ_AND_COMPARE: [u8; 12] = [0x8b, 0x85, 0xcc, 4, 0, 0, 0x3b, 0x85, 0xc8, 4, 0, 0];

// Only the position, scale and flag are written by the title. Do not compare the padding.
#[derive(Clone, Copy)]
#[repr(C)]
struct Entry {
    data: [u8; 21],
    padding: [MaybeUninit<u8>; 11],
}
const _: () = assert!(size_of::<Entry>() == 32);

/// Keep the latest occurrence of each position in chronological order. Reserve one
/// slot for the append that follows. Called only when the list reaches the limit.
fn compact(entries: &mut [Entry]) -> usize {
    let mut latest = [[0u8; 21]; LIMIT - 1];
    let mut first = latest.len();
    for entry in entries.iter().rev() {
        if !latest[first..].contains(&entry.data) {
            first -= 1;
            latest[first] = entry.data;
            if first == 0 {
                break;
            }
        }
    }
    for (out, data) in entries.iter_mut().zip(&latest[first..]) {
        out.data = *data;
    }
    latest.len() - first
}

/// # Safety
/// The caller owns the vehicle's position list at the point of append.
unsafe extern "system" fn make_room(vehicle: *mut u8) -> u32 {
    // SAFETY: the list fields are those read by the title immediately before the store.
    unsafe {
        let count = vehicle.add(COUNT).cast::<u32>();
        let before = count.read();
        let entries = vehicle.add(ENTRIES).cast::<*mut Entry>().read();
        if entries.is_null() || before > vehicle.add(COUNT - 4).cast::<u32>().read() {
            return before;
        }
        let kept = compact(std::slice::from_raw_parts_mut(entries, before as usize)) as u32;
        count.write(kept);
        kept
    }
}

/// The original count load and capacity comparison, with a call only for full lists.
/// RDX is live across the call. The title keeps the new position and scale in XMM7
/// and XMM6, both preserved by the Windows calling convention.
fn stub() -> Vec<u8> {
    let mut code = READ_AND_COMPARE[..6].to_vec();
    code.extend([0x83, 0xf8, LIMIT as u8, 0x72, 25]); // cmp eax, 35 / jb compare
    code.extend([0x52, 0x48, 0x83, 0xec, 0x20]); // push rdx / reserve shadow space
    code.extend([0x48, 0x89, 0xe9, 0x48, 0xb8]); // mov rcx, rbp / mov rax, ...
    code.extend((make_room as *const () as usize).to_le_bytes());
    code.extend([0xff, 0xd0, 0x48, 0x83, 0xc4, 0x20, 0x5a]); // call rax / restore stack and rdx
    code.extend(&READ_AND_COMPARE[6..]);
    code.push(0xc3);
    code
}

/// # Safety
/// The verified retail image is mapped at `base`, before its threads start.
pub(super) unsafe fn install(base: usize) {
    // SAFETY: two complete instructions with no intervening branch target. call_stub
    // checks both instructions before changing the image.
    if let Err(error) = unsafe { larp_loader::call_stub(base + APPEND, &READ_AND_COMPARE, &stub()) } {
        tracing::warn!(%error, "vehicle distance guard was left off");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: u8) -> Entry {
        Entry { data: [id; 21], padding: [MaybeUninit::uninit(); 11] }
    }

    #[test]
    fn a_long_pause_preserves_recent_distinct_positions_and_flags() {
        let mut positions = [entry(1); 1000];
        positions[997].data[20] = 2;
        positions[998] = entry(3);
        assert_eq!(compact(&mut positions), 3);
        assert_eq!(positions[0].data[20], 2);
        assert_eq!(positions[1].data, entry(3).data);
        assert_eq!(positions[2].data, entry(1).data);
    }

    #[test]
    fn six_extra_cameras_fit_after_the_next_append() {
        let mut list: Vec<_> = (0..100).map(entry).collect();
        let n = compact(&mut list);
        assert_eq!(n, 34);
        assert_eq!(list[0].data, entry(66).data);
        assert_eq!(list[n - 1].data, entry(99).data);
        assert!((n + 2) * 7 <= 256);
    }

    #[test]
    fn the_fast_path_jumps_to_the_original_comparison() {
        let code = stub();
        assert_eq!(&code[..6], &READ_AND_COMPARE[..6]);
        assert_eq!(&code[6..10], &[0x83, 0xf8, 35, 0x72]);
        let compare = 11 + code[10] as usize;
        assert_eq!(&code[compare..compare + 6], &READ_AND_COMPARE[6..]);
        assert_eq!(&code[compare + 6..], &[0xc3]);
    }
}
