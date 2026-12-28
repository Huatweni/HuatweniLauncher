//! A guard in the title's `tex_mip_job_add_entry_q`. For a class whose
//! entries are laid out one behind another it takes from an entry's end the
//! end of the entry before it, and does so for entry 0 too: the index before
//! it is 0xFFFF_FFFF, and the read is 8 GB past the class (0xC0000005 at
//! +0xFD193).
//!
//! Entry 0 now goes the way the title has for a class laid out otherwise:
//! nothing is taken off. The registers and the flags are then those of that
//! way, so what follows meets nothing it does not know.
//!
//! From larp v1.4.0 (`apps/larp/src/mips/first_range.rs`), GPL-3.0-or-later.
//! `LARP_FIRST_RANGE_GUARD=0` leaves the title as it is.

const SWITCH: &str = "LARP_FIRST_RANGE_GUARD";

/// Where `tex_mip_job_add_entry_q` takes the end of the entry before from an
/// entry's end: r14d the entry's index, r15 the class, whose entries' ends
/// are u16s from +0x18, r9w the end.
#[derive(Debug, Clone, Copy)]
pub struct FirstRange {
    pub rva: usize,
    pub code: [u8; 17],
}

/// That of the retail build. Whole instructions, and no jump of the function goes between them (looked at when this was written; the build is
/// known by its hash).
const KNOWN: FirstRange = FirstRange {
    rva: 0xF_D188,
    code: [
        0x80, 0x7C, 0x24, 0x2E, 0x00, // cmp byte [rsp+2Eh], 0
        0x74, 0x0A, // je past the two
        0x45, 0x8D, 0x46, 0xFF, // lea r8d, [r14-1]
        0x66, 0x47, 0x2B, 0x4C, 0x47, 0x18, // sub r9w, [r15+r8*2+18h]
    ],
};

/// What stands in for the title's instructions
/// ([`FirstRange::code`]), called there: its return address
/// lies between RSP and the title's local, now at +0x36.
const GUARDED: [u8; 23] = [
    0x80, 0x7C, 0x24, 0x36, 0x00, // cmp byte [rsp+36h], 0
    0x74, 0x0F, // je out
    0x45, 0x85, 0xF6, // test r14d, r14d: entry 0, and the flags of the test above when equal
    0x74, 0x0A, // jz out
    0x45, 0x8D, 0x46, 0xFF, // lea r8d, [r14-1]
    0x66, 0x47, 0x2B, 0x4C, 0x47, 0x18, // sub r9w, [r15+r8*2+18h]
    0xC3, // out: ret
];

/// Places the guard in the image at `base`, where it is the retail build's.
/// Without it the title is as it was.
///
/// # Safety
/// The image is mapped at `base` and no title thread runs yet.
pub(super) unsafe fn install(hash: &str, base: usize) {
    const WITHOUT: &str = "a texture asked for whole may end the title at its first level";
    if larp_core::switch::asked(SWITCH) == Some(false) {
        tracing::info!("mips: the first level's range as the title has it ({SWITCH})");
        return;
    }
    if !crate::title::BUILD.eq_ignore_ascii_case(hash) {
        return;
    }
    let site = &KNOWN;
    // SAFETY: whole instructions no jump enters but at the first, compared by
    // the call; the stub does what they did.
    match unsafe { larp_loader::call_stub(base + site.rva, &site.code, &GUARDED) } {
        Ok(()) => tracing::debug!("hook: the first level's range at title+{:#x} (mips)", site.rva),
        Err(e) => tracing::warn!("mips: the first level's range at title+{:#x}: {e}: {WITHOUT}", site.rva),
    }
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::Memory::{MEM_COMMIT, MEM_RESERVE, PAGE_EXECUTE_READWRITE, VirtualAlloc};

    fn code() -> [u8; 17] {
        super::KNOWN.code
    }

    /// `fn(entry index, class, end, laid out one behind another) -> range`
    /// around the title's instructions: r14, r15 and r9 as it has them and
    /// its flag at [rsp+2Eh].
    const BEFORE: [u8; 25] = [
        0x41, 0x56, 0x41, 0x57, // push r14; push r15
        0x48, 0x83, 0xEC, 0x38, // sub rsp, 38h
        0x49, 0x89, 0xCE, // mov r14, rcx
        0x49, 0x89, 0xD7, // mov r15, rdx
        0x44, 0x88, 0x4C, 0x24, 0x2E, // mov [rsp+2Eh], r9b
        0x4D, 0x89, 0xC1, // mov r9, r8
        0x0F, 0x1F, 0x00, // nop
    ];
    const AFTER: [u8; 13] = [
        0x41, 0x0F, 0xB7, 0xC1, // movzx eax, r9w
        0x48, 0x83, 0xC4, 0x38, // add rsp, 38h
        0x41, 0x5F, 0x41, 0x5E, 0xC3, // pop r15; pop r14; ret
    ];

    type Range = unsafe extern "system" fn(u64, *const u16, u64, u64) -> u32;

    /// The code in a page of its own, never freed.
    fn function() -> usize {
        // SAFETY: a fresh page of the test's own, longer than the code.
        unsafe {
            let page = VirtualAlloc(std::ptr::null(), 0x1000, MEM_COMMIT | MEM_RESERVE, PAGE_EXECUTE_READWRITE);
            assert!(!page.is_null());
            let all: Vec<u8> = [&BEFORE[..], &code(), &AFTER].concat();
            std::ptr::copy_nonoverlapping(all.as_ptr(), page.cast(), all.len());
            page as usize
        }
    }

    #[test]
    fn the_first_level_has_nothing_before_it_and_the_others_are_as_they_were() {
        // The entries' ends from +0x18 of the class.
        let mut class = [0u16; 16];
        class[12..15].copy_from_slice(&[5, 9, 14]);
        let at = function();
        // SAFETY: the function above, with a class it reads inside of.
        let range = |(entry, end, laid): (u64, u64, u64)| unsafe {
            std::mem::transmute::<usize, Range>(at)(entry, class.as_ptr(), end, laid)
        };
        let known = [(1, 9, 1), (2, 14, 1), (1, 9, 0), (0, 5, 0)];
        assert_eq!(known.map(range), [4, 5, 9, 5]);
        // SAFETY: whole instructions of a function no thread runs.
        unsafe { larp_loader::call_stub(at + BEFORE.len(), &code(), &super::GUARDED) }.unwrap();
        assert_eq!(known.map(range), [4, 5, 9, 5]);
        // The one that read past the class.
        assert_eq!(range((0, 5, 1)), 5);
    }
}
