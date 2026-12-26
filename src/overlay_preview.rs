use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::{Mutex, Once};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    BeginPaint, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, EndPaint,
    InvalidateRect, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, COLORONCOLOR, DIB_RGB_COLORS, HBITMAP, HDC, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GetClientRect, RegisterClassW,
    SetLayeredWindowAttributes, SetWindowPos, ShowWindow, SystemParametersInfoW, HWND_TOPMOST,
    LWA_COLORKEY, SPI_GETWORKAREA, SWP_NOACTIVATE, SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, WM_PAINT,
    WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};

const TARGET_SCALE: i32 = 40;
const COLORKEY_GREEN: u32 = 0x0000_FF00;

struct OverlayState {
    hwnd: HWND,
    src_w: i32,
    src_h: i32,
    src_bgra: Vec<u8>,
}

unsafe impl Send for OverlayState {}

static REGISTER_ONCE: Once = Once::new();
static OVERLAY_STATE: Mutex<OverlayState> = Mutex::new(OverlayState {
    hwnd: std::ptr::null_mut(),
    src_w: 32,
    src_h: 32,
    src_bgra: Vec::new(),
});

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn clamp_scale_to_workarea(src_w: i32, src_h: i32, work: &RECT, desired_scale: i32) -> i32 {
    let work_w = (work.right - work.left).max(1);
    let work_h = (work.bottom - work.top).max(1);
    desired_scale
        .min(work_w / src_w.max(1))
        .min(work_h / src_h.max(1))
        .max(1)
}

fn rgba_to_colorkey_bgra(src_rgba: &[u8], src_w: usize, src_h: usize) -> Vec<u8> {
    let expected = src_w.saturating_mul(src_h).saturating_mul(4);
    let mut out = vec![0u8; expected];
    for i in (0..expected.min(src_rgba.len())).step_by(4) {
        if src_rgba[i + 3] < 128 {
            out[i] = 0;
            out[i + 1] = 255;
            out[i + 2] = 0;
            out[i + 3] = 255;
        } else {
            out[i] = src_rgba[i + 2];
            out[i + 1] = src_rgba[i + 1];
            out[i + 2] = src_rgba[i];
            out[i + 3] = 255;
        }
    }
    out
}

unsafe fn create_src_dib(hdc: HDC, src_w: i32, src_h: i32, src_bgra: &[u8]) -> Option<HBITMAP> {
    let w = src_w.max(1);
    let h = src_h.max(1);
    let expected = (w as usize) * (h as usize) * 4;
    if src_bgra.len() < expected {
        return None;
    }

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = w;
    bmi.bmiHeader.biHeight = -h;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbm = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits, std::ptr::null_mut(), 0);
    if hbm.is_null() || bits.is_null() {
        if !hbm.is_null() {
            DeleteObject(hbm);
        }
        return None;
    }

    std::ptr::copy_nonoverlapping(src_bgra.as_ptr(), bits as *mut u8, expected);
    Some(hbm)
}

unsafe extern "system" fn overlay_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);

            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            let _ = GetClientRect(hwnd, &mut rect);
            let dst_w = (rect.right - rect.left).max(1);
            let dst_h = (rect.bottom - rect.top).max(1);

            let (src_w, src_h, src_bgra) = {
                let guard = OVERLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
                (guard.src_w, guard.src_h, guard.src_bgra.clone())
            };

            if let Some(hbm) = create_src_dib(hdc, src_w, src_h, &src_bgra) {
                let src_dc = CreateCompatibleDC(hdc);
                if !src_dc.is_null() {
                    let old = SelectObject(src_dc, hbm);
                    SetStretchBltMode(hdc, COLORONCOLOR);
                    StretchBlt(
                        hdc,
                        0,
                        0,
                        dst_w,
                        dst_h,
                        src_dc,
                        0,
                        0,
                        src_w.max(1),
                        src_h.max(1),
                        SRCCOPY,
                    );
                    SelectObject(src_dc, old);
                    DeleteDC(src_dc);
                }
                DeleteObject(hbm);
            }

            EndPaint(hwnd, &ps);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn place_and_show_overlay(hwnd: HWND, src_w: i32, src_h: i32) {
    let mut work = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    if SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut work as *mut RECT as *mut _, 0) == 0 {
        work.right = 1920;
        work.bottom = 1080;
    }

    let scale = clamp_scale_to_workarea(src_w, src_h, &work, TARGET_SCALE);
    let dst_w = src_w.max(1) * scale;
    let dst_h = src_h.max(1) * scale;
    let x = work.left + ((work.right - work.left) - dst_w) / 2;
    let y = work.bottom - dst_h;

    SetLayeredWindowAttributes(hwnd, COLORKEY_GREEN, 255, LWA_COLORKEY);
    ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    SetWindowPos(
        hwnd,
        HWND_TOPMOST,
        x,
        y,
        dst_w,
        dst_h,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
    InvalidateRect(hwnd, std::ptr::null(), 1);
}

unsafe fn ensure_hwnd(initial_w: i32, initial_h: i32) -> HWND {
    {
        let guard = OVERLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
        if !guard.hwnd.is_null() {
            return guard.hwnd;
        }
    }

    let class_name = to_wide_null("KakusunyaOverlay40xGreenKey");
    REGISTER_ONCE.call_once(|| {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(overlay_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);
    });

    let hinstance = GetModuleHandleW(std::ptr::null());
    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE
            | WS_EX_TRANSPARENT
            | WS_EX_LAYERED,
        class_name.as_ptr(),
        class_name.as_ptr(),
        WS_POPUP,
        0,
        0,
        initial_w.max(1),
        initial_h.max(1),
        std::ptr::null_mut(),
        std::ptr::null_mut(),
        hinstance,
        std::ptr::null(),
    );

    if !hwnd.is_null() {
        let mut guard = OVERLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
        if guard.hwnd.is_null() {
            guard.hwnd = hwnd;
        } else {
            DestroyWindow(hwnd);
            return guard.hwnd;
        }
    }
    hwnd
}

pub fn show_scaled_rgba(src_rgba: &[u8], src_w: u32, src_h: u32) {
    if src_w == 0 || src_h == 0 || src_rgba.is_empty() {
        return;
    }
    let w = src_w as i32;
    let h = src_h as i32;
    let bgra = rgba_to_colorkey_bgra(src_rgba, src_w as usize, src_h as usize);

    unsafe {
        let hwnd = ensure_hwnd(w * TARGET_SCALE, h * TARGET_SCALE);
        if hwnd.is_null() {
            return;
        }
        {
            let mut guard = OVERLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
            guard.src_w = w;
            guard.src_h = h;
            guard.src_bgra = bgra;
        }
        place_and_show_overlay(hwnd, w, h);
    }
}

pub fn update_scaled_rgba(src_rgba: &[u8], src_w: u32, src_h: u32) {
    if src_w == 0 || src_h == 0 || src_rgba.is_empty() {
        return;
    }
    let w = src_w as i32;
    let h = src_h as i32;
    let bgra = rgba_to_colorkey_bgra(src_rgba, src_w as usize, src_h as usize);

    unsafe {
        let hwnd = {
            let mut guard = OVERLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
            if guard.hwnd.is_null() {
                return;
            }
            guard.src_w = w;
            guard.src_h = h;
            guard.src_bgra = bgra;
            guard.hwnd
        };
        place_and_show_overlay(hwnd, w, h);
    }
}

pub fn hide_scaled_icon() {
    unsafe {
        let hwnd = {
            let mut guard = OVERLAY_STATE.lock().unwrap_or_else(|e| e.into_inner());
            let h = guard.hwnd;
            guard.hwnd = std::ptr::null_mut();
            guard.src_bgra.clear();
            h
        };
        if !hwnd.is_null() {
            DestroyWindow(hwnd);
        }
    }
}