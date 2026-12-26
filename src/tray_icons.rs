use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateDIBSection, DeleteObject, GetDC, ReleaseDC, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_CURRENT_USER, KEY_READ, REG_DWORD,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, HICON, ICONINFO};

const TRAY_LIGHT_PNG: &[u8] = include_bytes!("../icon/tray_light_32.png");
const TRAY_DARK_PNG: &[u8] = include_bytes!("../icon/tray_dark_32.png");

struct IconCache {
    tray_light: Option<HICON>,
    tray_dark: Option<HICON>,
}

unsafe impl Send for IconCache {}
unsafe impl Sync for IconCache {}

static ICON_CACHE: OnceLock<Mutex<IconCache>> = OnceLock::new();

fn cache() -> &'static Mutex<IconCache> {
    ICON_CACHE.get_or_init(|| {
        Mutex::new(IconCache {
            tray_light: None,
            tray_dark: None,
        })
    })
}

pub fn is_system_light_theme() -> bool {
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return true;
        }
        let value_name: Vec<u16> = "SystemUsesLightTheme"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let mut value: u32 = 1;
        let mut value_type: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            (&mut value as *mut u32) as *mut u8,
            &mut size,
        );
        let _ = RegCloseKey(hkey);
        if status == 0 && value_type == REG_DWORD {
            value != 0
        } else {
            true
        }
    }
}

fn png_to_hicon(png_bytes: &[u8]) -> Option<HICON> {
    let img = image::load_from_memory(png_bytes).ok()?.into_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 {
        return None;
    }

    let width = w as i32;
    let height = h as i32;
    let pixel_count = (w as usize) * (h as usize);
    let mut bgra = vec![0u8; pixel_count * 4];

    for (src, dst) in img.pixels().zip(bgra.chunks_exact_mut(4)) {
        let [r, g, b, a] = src.0;
        dst[0] = b;
        dst[1] = g;
        dst[2] = r;
        dst[3] = a;
    }

    unsafe {
        let hdc = GetDC(std::ptr::null_mut());
        if hdc.is_null() {
            return None;
        }

        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = width;
        bmi.bmiHeader.biHeight = -height;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB;

        let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
        let color_bmp: HBITMAP = CreateDIBSection(
            hdc,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits,
            std::ptr::null_mut(),
            0,
        );
        ReleaseDC(std::ptr::null_mut(), hdc);

        if color_bmp.is_null() || bits.is_null() {
            if !color_bmp.is_null() {
                DeleteObject(color_bmp);
            }
            return None;
        }
        std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits as *mut u8, bgra.len());

        let mask_bmp: HBITMAP = CreateBitmap(width, height, 1, 1, std::ptr::null());
        if mask_bmp.is_null() {
            DeleteObject(color_bmp);
            return None;
        }

        let mut info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let hicon = CreateIconIndirect(&mut info);

        DeleteObject(color_bmp);
        DeleteObject(mask_bmp);

        if hicon.is_null() {
            None
        } else {
            Some(hicon)
        }
    }
}

pub fn current_tray_icon() -> HICON {
    let light = is_system_light_theme();
    let mut guard = cache().lock().unwrap_or_else(|e| e.into_inner());
    let slot = if light {
        &mut guard.tray_light
    } else {
        &mut guard.tray_dark
    };
    if let Some(h) = *slot {
        return h;
    }
    let bytes = if light { TRAY_LIGHT_PNG } else { TRAY_DARK_PNG };
    let created = png_to_hicon(bytes).unwrap_or(std::ptr::null_mut());
    *slot = Some(created);
    created
}