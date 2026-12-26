//! A buffer the engine gave up already, asked for its memory once more.
//!
//! A step of the engine's gives buffers their memory again after some frames (title+0x75240) and asks how large the one before was, without a look
//! whether there still is one. When the view changes twice within a moment (first person and back) there may be none, and the game ended there:
//! `read 0x10` at title+0x51216AA, seen with first person switched on and off within half a second. Nothing has no size, and the engine then leaves
//! that buffer alone, as it does with any of less than 65 bytes.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};

const CALL: usize = 0x0007_52EB;
const CODE: [u8; 5] = [0xE8, 0xB0, 0x57, 0x4A, 0x00];
const SIZE: usize = 0x0051_AAA0;

static OWN: AtomicUsize = AtomicUsize::new(0);

extern "system" fn size(buffer: usize) -> u64 {
    if buffer == 0 {
        static SAID: AtomicBool = AtomicBool::new(false);
        if !SAID.swap(true, Relaxed) {
            tracing::info!("the engine: a buffer that is gone was asked for its size; it is left alone (the game would have ended here)");
        }
        return 0;
    }
    // SAFETY: the engine's own function with its own argument.
    unsafe { std::mem::transmute::<usize, extern "system" fn(usize) -> u64>(OWN.load(Relaxed))(buffer) }
}

/// # Safety
/// As [`super::install`].
pub(super) unsafe fn install(base: usize) -> Result<(), String> {
    OWN.store(base + SIZE, Relaxed);
    // SAFETY: by contract; the call's bytes are compared.
    unsafe { larp_loader::call_site(base + CALL, &CODE, size as *const () as usize) }.map_err(|e| format!("the engine: a buffer's size at +{CALL:#x}: {e}"))
}

#[test]
fn nothing_has_no_size_and_the_call_is_the_engines() {
    assert_eq!(size(0), 0);
    let to = i32::from_le_bytes(CODE[1..].try_into().unwrap());
    assert_eq!(CALL as i64 + 5 + i64::from(to), SIZE as i64);
}
