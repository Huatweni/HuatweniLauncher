//! Windows local-session ABI. Keep the two independent builds' live_wire.rs identical.
//! One writer (panel thread), one or more read-only views. No pointers or Rust enums.
use std::sync::atomic::{AtomicU32, Ordering, fence};
#[cfg(windows)]
use windows::{
    Win32::{Foundation::*, System::Memory::*},
    core::HSTRING,
};

pub const MAGIC: u32 = u32::from_le_bytes(*b"HLIV");
pub const VERSION: u32 = 1;
pub const WORDS: usize = 128;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub magic: u32,
    pub version: u32,
    pub pid: u32,
    pub tick_ms: u32,
    pub seconds: u32,
    pub count: u32,
    pub base: f32,
    pub fps: f32,
    pub ms: f32,
    pub low: f32,
    pub cpu: f32,
    pub gpu: f32,
    pub vram: f32,
    pub total: f32,
    pub ram: f32,
    pub render: [u32; 2],
    pub output: [u32; 2],
    pub graph: [f32; 60],
    pub upscaler: [u8; 32],
    pub quality: [u8; 32],
    pub generation: [u8; 32],
    pub card: [u8; 96],
}

const _: () = assert!(size_of::<Sample>() == (WORDS - 1) * 4);

pub fn game(pid: u32) -> String {
    format!("Local\\HuatweniLive-{pid}")
}

// The --play supervisor can outlive several successive game processes.
pub fn directory(parent: u32) -> String {
    format!("Local\\HuatweniGame-{parent}")
}

#[cfg(windows)]
pub struct View<const N: usize>(MEMORY_MAPPED_VIEW_ADDRESS, HANDLE);

#[cfg(windows)]
impl<const N: usize> View<N> {
    pub fn map(name: String, create: bool) -> Option<Self> {
        let name = HSTRING::from(name);
        let bytes = N * 4;
        // SAFETY: a page-file mapping, with exactly N aligned atomic words in our view.
        // Keep the handle open so the name remains available to late readers.
        unsafe {
            let handle = if create {
                CreateFileMappingW(
                    INVALID_HANDLE_VALUE,
                    None,
                    PAGE_READWRITE,
                    0,
                    bytes as u32,
                    &name,
                )
                .ok()?
            } else {
                OpenFileMappingW(FILE_MAP_READ.0, false, &name).ok()?
            };
            let view = MapViewOfFile(
                handle,
                if create {
                    FILE_MAP_WRITE
                } else {
                    FILE_MAP_READ
                },
                0,
                0,
                bytes,
            );
            if view.Value.is_null() {
                let _ = CloseHandle(handle);
                None
            } else {
                Some(Self(view, handle))
            }
        }
    }

    pub fn words(&self) -> &[AtomicU32; N] {
        // SAFETY: map checked the size and holds this aligned view until drop.
        unsafe { &*self.0.Value.cast() }
    }
}

#[cfg(windows)]
impl<const N: usize> Drop for View<N> {
    fn drop(&mut self) {
        unsafe {
            let _ = UnmapViewOfFile(self.0);
            let _ = CloseHandle(self.1);
        }
    }
}

// Read-only mappings must never be written through. Only the publisher calls this.
#[allow(dead_code)]
pub fn publish(words: &[AtomicU32; WORDS], sample: Sample) {
    // SAFETY: repr(C), exclusively four-byte fields or multiples of four, no padding.
    let data: [u32; WORDS - 1] = unsafe { std::mem::transmute(sample) };
    let odd = words[0].load(Ordering::Relaxed).wrapping_add(1) | 1;
    words[0].store(odd, Ordering::Relaxed);
    fence(Ordering::Release);
    for (dst, src) in words[1..].iter().zip(data) {
        dst.store(src, Ordering::Relaxed);
    }
    words[0].store(odd.wrapping_add(1), Ordering::Release);
}

#[allow(dead_code)]
pub fn read(words: &[AtomicU32; WORDS], pid: u32, now: u32) -> Option<Sample> {
    let seq = words[0].load(Ordering::Acquire);
    if seq == 0 || seq & 1 != 0 {
        return None;
    }
    let data: [u32; WORDS - 1] = std::array::from_fn(|i| words[i + 1].load(Ordering::Relaxed));
    fence(Ordering::Acquire);
    if words[0].load(Ordering::Relaxed) != seq {
        return None;
    }
    // SAFETY: every bit pattern of the integer, byte and float fields is valid.
    let s: Sample = unsafe { std::mem::transmute(data) };
    (s.magic == MAGIC
        && s.version == VERSION
        && s.pid == pid
        && s.count <= 60
        && now.wrapping_sub(s.tick_ms) <= 2000)
        .then_some(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layout_and_incomplete_stale_or_incompatible_samples() {
        assert_eq!(size_of::<[AtomicU32; WORDS]>(), 512);
        assert_eq!(std::mem::offset_of!(Sample, graph), 76);
        assert_eq!(std::mem::offset_of!(Sample, card), 412);
        let words = [const { AtomicU32::new(0) }; WORDS];
        assert!(read(&words, 42, 0).is_none());
        let mut s: Sample = unsafe { std::mem::zeroed() };
        s.magic = MAGIC;
        s.version = VERSION;
        s.tick_ms = u32::MAX - 99;
        s.pid = 42;
        s.fps = 81.5;
        publish(&words, s);
        assert_eq!(read(&words, 42, 100).unwrap().fps, 81.5);
        assert!(read(&words, 43, 100).is_none());
        assert!(read(&words, 42, 1901).is_none());
        words[0].store(3, Ordering::Release);
        assert!(read(&words, 42, 100).is_none());
        s.version += 1;
        publish(&words, s);
        assert!(read(&words, 42, 100).is_none());
    }
}
