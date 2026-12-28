//! Initial display selection adapted from Darner 2026.12.27.01 system/screens.rs (GPL-3.0-or-later).
//! The launcher resolves the saved index to a Windows device name. Never assume the enumeration order agrees.
use windows_sys::Win32::Foundation::{LPARAM, RECT};
use windows_sys::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO, MONITORINFOEXW};

struct Search {
    device: String,
    found: Option<HMONITOR>,
}

fn matches(device: &str, name: &[u16]) -> bool {
    let end = name.iter().position(|&n| n == 0).unwrap_or(name.len());
    end > 0 && String::from_utf16_lossy(&name[..end]).eq_ignore_ascii_case(device)
}

/// If the selected display is gone, leave the original primary monitor fallback in charge.
pub(crate) fn selected() -> Option<HMONITOR> {
    unsafe extern "system" fn visit(monitor: HMONITOR, _: HDC, _: *mut RECT, data: LPARAM) -> i32 {
        // SAFETY: EnumDisplayMonitors calls synchronously with our live Search pointer.
        unsafe {
            let search = &mut *(data as *mut Search);
            let mut info: MONITORINFOEXW = std::mem::zeroed();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            if GetMonitorInfoW(monitor, (&raw mut info).cast::<MONITORINFO>()) != 0 && matches(&search.device, &info.szDevice) {
                search.found = Some(monitor);
                return 0;
            }
        }
        1
    }
    let mut search = Search { device: std::env::var("HUATWENI_MONITOR").ok()?, found: None };
    // SAFETY: this stack frame outlives every visit.
    unsafe { EnumDisplayMonitors(std::ptr::null_mut(), std::ptr::null(), Some(visit), &raw mut search as LPARAM) };
    search.found
}

#[test]
fn device_names_are_exact_and_stop_at_nul() {
    let name: Vec<_> = r"\\.\DISPLAY12".encode_utf16().chain([0, 65]).collect();
    assert!(matches(r"\\.\display12", &name));
    assert!(!matches(r"\\.\DISPLAY1", &name));
    assert!(!matches("", &[0]));
}
