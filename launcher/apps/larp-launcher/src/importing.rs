//! The first start of 3.0.0 brings settings, saves and shader caches over, which can be some gigabytes. This small window says so meanwhile.
//! It has nothing of the launcher's own page: that reads the settings which are still on their way.
use anyhow::{Result, anyhow};
use larp_launcher::saves::home;
use std::path::Path;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::time::Duration;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dwm::*;
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::GetDpiForSystem;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::w;

/// Shorter than this, nobody needs to be told.
const QUIET: Duration = Duration::from_millis(500);
const SIZE: (i32, i32) = (460, 250);
const LOGO: i32 = 88;
// The launcher's colours (graphite), as 0xRRGGBB.
const BACK: u32 = 0x0d0714;
const RAISED: u32 = 0x231930;
const TEXT: u32 = 0xffffff;
const MUTED: u32 = 0xaca2bd;
const ACCENT: u32 = 0xb07cff;

static OVER: AtomicBool = AtomicBool::new(false);

pub fn run(root: &Path) -> Result<()> {
    if home::initialized(root) {
        return home::initialize(root);
    }
    let folder = root.to_owned();
    let work = std::thread::spawn(move || {
        let done = home::initialize(&folder);
        OVER.store(true, Relaxed);
        done
    });
    let start = std::time::Instant::now();
    while !work.is_finished() && start.elapsed() < QUIET {
        std::thread::sleep(Duration::from_millis(10));
    }
    if !work.is_finished() {
        // SAFETY: a window of this thread alone, gone when this returns. Without it the work goes on all the same.
        let _ = unsafe { show() };
    }
    work.join().map_err(|_| anyhow!("Bringing your settings over stopped unexpectedly"))?
}

fn color(rgb: u32) -> COLORREF {
    COLORREF((rgb & 0xff) << 16 | rgb & 0xff00 | rgb >> 16)
}

fn percent() -> u32 {
    let (done, all) = home::progress();
    if all == 0 { 0 } else { (done.saturating_mul(100) / all).min(100) as u32 }
}

unsafe fn show() -> windows::core::Result<()> {
    // SAFETY: as the caller says; every handle made here is let go of here.
    unsafe {
        let instance: HINSTANCE = GetModuleHandleW(None)?.into();
        let fonts = 0u32;
        let bytes = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
        let font = AddFontMemResourceEx(bytes.as_ptr().cast(), bytes.len() as u32, None, &fonts);
        let class = w!("HuatweniImport");
        let made = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            hIcon: LoadIconW(Some(instance), windows::core::PCWSTR(1 as *const u16)).unwrap_or_default(),
            ..Default::default()
        };
        RegisterClassW(&made);
        let dpi = GetDpiForSystem() as i32;
        let (wide, high) = (SIZE.0 * dpi / 96, SIZE.1 * dpi / 96);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            w!("Huatweni Launcher"),
            WS_POPUP,
            (GetSystemMetrics(SM_CXSCREEN) - wide) / 2,
            (GetSystemMetrics(SM_CYSCREEN) - high) / 2,
            wide,
            high,
            None,
            None,
            Some(instance),
            None,
        )?;
        let (round, edge) = (2i32, color(ACCENT));
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, (&raw const round).cast(), 4);
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_BORDER_COLOR, (&raw const edge).cast(), 4);
        SetTimer(Some(hwnd), 1, 80, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            DispatchMessageW(&msg);
        }
        let _ = UnregisterClassW(class, Some(instance));
        if !font.is_invalid() {
            let _ = RemoveFontMemResourceEx(font);
        }
    }
    Ok(())
}

unsafe extern "system" fn proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // SAFETY: called by Windows for the window above.
    unsafe {
        match msg {
            WM_TIMER if OVER.load(Relaxed) => {
                let _ = DestroyWindow(hwnd);
            }
            WM_TIMER => {
                let _ = InvalidateRect(Some(hwnd), None, false);
            }
            // It cannot be closed half way, only moved.
            WM_CLOSE | WM_ERASEBKGND => return LRESULT(1),
            WM_NCHITTEST => return LRESULT(HTCAPTION as isize),
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let to = BeginPaint(hwnd, &mut ps);
                let mut area = RECT::default();
                let _ = GetClientRect(hwnd, &mut area);
                let memory = CreateCompatibleDC(Some(to));
                let page = CreateCompatibleBitmap(to, area.right, area.bottom);
                let was = SelectObject(memory, page.into());
                draw(memory, area.right, area.bottom, percent());
                let _ = BitBlt(to, 0, 0, area.right, area.bottom, Some(memory), 0, 0, SRCCOPY);
                SelectObject(memory, was);
                let _ = DeleteObject(page.into());
                let _ = DeleteDC(memory);
                let _ = EndPaint(hwnd, &ps);
            }
            WM_DESTROY => PostQuitMessage(0),
            _ => return DefWindowProcW(hwnd, msg, w, l),
        }
    }
    LRESULT(0)
}

/// The logo over the background, `side` pixels wide, as Windows wants it: blue, green, red, nothing.
fn logo(side: u32) -> &'static [u8] {
    static MADE: OnceLock<Vec<u8>> = OnceLock::new();
    MADE.get_or_init(|| {
        let Ok(image) = image::load_from_memory(include_bytes!("../assets/huatweni.png")) else { return vec![0; (side * side * 4) as usize] };
        let image = image::imageops::resize(&image.into_rgba8(), side, side, image::imageops::FilterType::Lanczos3);
        let under = [BACK & 0xff, BACK >> 8 & 0xff, BACK >> 16];
        image
            .pixels()
            .flat_map(|p| {
                let a = u32::from(p[3]);
                let over = |n: usize| ((u32::from(p[2 - n]) * a + under[n] * (255 - a)) / 255) as u8;
                [over(0), over(1), over(2), 0]
            })
            .collect()
    })
}

unsafe fn fill(dc: HDC, area: RECT, rgb: u32) {
    // SAFETY: the brush is made and let go of here.
    unsafe {
        let brush = CreateSolidBrush(color(rgb));
        FillRect(dc, &area, brush);
        let _ = DeleteObject(brush.into());
    }
}

unsafe fn write(dc: HDC, text: &str, (top, bottom): (i32, i32), wide: i32, size: i32, rgb: u32, face: windows::core::PCWSTR) {
    // SAFETY: the font is made and let go of here; the text outlives the call.
    unsafe {
        let font = CreateFontW(-size, 0, 0, 0, 600, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, face);
        let was = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, color(rgb));
        let mut words: Vec<u16> = text.encode_utf16().collect();
        DrawTextW(dc, &mut words, &mut RECT { left: 0, top, right: wide, bottom }, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
        SelectObject(dc, was);
        let _ = DeleteObject(font.into());
    }
}

unsafe fn draw(dc: HDC, wide: i32, high: i32, percent: u32) {
    let s = |v: i32| v * wide / SIZE.0;
    // SAFETY: a device context of the caller's; the picture is as large as its header says.
    unsafe {
        fill(dc, RECT { left: 0, top: 0, right: wide, bottom: high }, BACK);
        let side = s(LOGO);
        let head = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: side,
                biHeight: -side,
                biPlanes: 1,
                biBitCount: 32,
                ..Default::default()
            },
            ..Default::default()
        };
        SetDIBitsToDevice(dc, (wide - side) / 2, s(26), side as u32, side as u32, 0, 0, 0, side as u32, logo(side as u32).as_ptr().cast(), &head, DIB_RGB_COLORS);
        write(dc, "Moving your settings and saves", (s(124), s(152)), wide, s(17), TEXT, w!("Inter SemiBold"));
        write(dc, "Only this once. Your old files stay where they are.", (s(152), s(176)), wide, s(13), MUTED, w!("Inter SemiBold"));
        let (left, right, top, bottom) = (s(60), wide - s(60), s(196), s(202));
        fill(dc, RECT { left, top, right, bottom }, RAISED);
        fill(dc, RECT { left, top, right: left + (right - left) * percent as i32 / 100, bottom }, ACCENT);
        write(dc, &format!("{percent}%"), (s(208), s(230)), wide, s(13), MUTED, w!("Inter SemiBold"));
    }
}

#[test]
fn the_window_shows_what_is_done() {
    // SAFETY: a picture in memory, let go of at the end.
    unsafe {
        let bytes = include_bytes!("../../../assets/fonts/Inter-SemiBold.ttf");
        let count = 0u32;
        let font = AddFontMemResourceEx(bytes.as_ptr().cast(), bytes.len() as u32, None, &count);
        assert!(!font.is_invalid());
        let screen = GetDC(None);
        let (dc, page) = (CreateCompatibleDC(Some(screen)), CreateCompatibleBitmap(screen, SIZE.0, SIZE.1));
        SelectObject(dc, page.into());
        draw(dc, SIZE.0, SIZE.1, 50);
        let at = |x, y| GetPixel(dc, x, y);
        assert_eq!((at(5, 5), at(100, 199), at(300, 199)), (color(BACK), color(ACCENT), color(RAISED)));
        assert!((180..280).any(|x| (30..110).any(|y| at(x, y) != color(BACK))), "no logo");
        if let Some(to) = std::env::var_os("HUATWENI_IMPORT_PICTURE") {
            image::RgbImage::from_fn(SIZE.0 as u32, SIZE.1 as u32, |x, y| {
                let c = at(x as i32, y as i32).0;
                image::Rgb([c as u8, (c >> 8) as u8, (c >> 16) as u8])
            })
            .save(to)
            .unwrap();
        }
        let _ = DeleteDC(dc);
        let _ = DeleteObject(page.into());
        ReleaseDC(None, screen);
        let _ = RemoveFontMemResourceEx(font);
    }
}
