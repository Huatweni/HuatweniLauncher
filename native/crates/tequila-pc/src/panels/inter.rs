//! Private GDI faces for the Windows panels. Windows copies the bytes and
//! releases these process-local registrations when the process exits.
use std::sync::OnceLock;
use windows_sys::Win32::Graphics::Gdi::AddFontMemResourceEx;

pub(super) fn family(bold: bool) -> &'static str {
    static FACES: OnceLock<[bool; 2]> = OnceLock::new();
    let loaded = FACES.get_or_init(|| {
        let fonts: [&[u8]; 2] = [
            include_bytes!("../../../larp-ui/assets/fonts/Inter-Regular.ttf"),
            include_bytes!("../../../larp-ui/assets/fonts/Inter-SemiBold.ttf"),
        ];
        fonts.map(|font| {
            let mut count = 0;
            // SAFETY: immutable font bytes live for the process, count is writable.
            unsafe { !AddFontMemResourceEx(font.as_ptr().cast(), font.len() as u32, std::ptr::null(), &mut count).is_null() }
        })
    });
    match (bold, loaded) {
        (true, [_, true]) => "Inter SemiBold",
        (_, [true, _]) => "Inter",
        _ => "Segoe UI",
    }
}
