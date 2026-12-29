//! Darner Native v2026.12.27.01 (trustno1-coder and contributors, GPL-3.0-or-later).
//! Long draw distances and heavy traffic can exhaust the 1,500 fully loaded
//! world objects and stop the title at +0x515566b. Reserve another 2.7 MiB.
//! The separate 40,000-entry pool is already enlarged by `texture_room`.

const AT: usize = 0x05bb_10e0;
const QUERY: [u8; 5] = [0xe8, 0x5b, 0xde, 0x51, 0xff];
const PLACES: u32 = 3000;
const _: () = assert!(PLACES > 1500 && PLACES < 0x1_fffe);

/// # Safety
/// This build's image is at `base` before the engine runs.
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    let [a, b, c, d] = PLACES.to_le_bytes();
    // SAFETY: replace only the checked query with its answer in eax.
    unsafe { super::mend(base, AT, &QUERY, &[0xb8, a, b, c, d], "room for the world's objects") }
}

#[test]
fn replaces_the_pool_count_query() {
    let offset = i32::from_le_bytes(QUERY[1..].try_into().unwrap());
    assert_eq!((AT + QUERY.len()).wrapping_add_signed(offset as isize), 0x050c_ef40);
}
