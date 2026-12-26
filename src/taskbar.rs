use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::{LPARAM, WPARAM};
use windows_sys::Win32::UI::Shell::{
    SHAppBarMessage, ABM_GETSTATE, ABM_SETSTATE, ABS_AUTOHIDE, APPBARDATA,
};

pub fn is_tray_settings(lparam: LPARAM) -> bool {
    if lparam == 0 {
        return false;
    }
    unsafe {
        let mut ptr = lparam as *const u16;
        let mut len = 0usize;
        while len < 64 && *ptr != 0 {
            len += 1;
            ptr = ptr.add(1);
        }
        let slice = std::slice::from_raw_parts(lparam as *const u16, len);
        let target: Vec<u16> = OsStr::new("TraySettings").encode_wide().collect();
        slice == target.as_slice()
    }
}

pub fn is_autohide_enabled() -> bool {
    let mut abd: APPBARDATA = unsafe { std::mem::zeroed() };
    abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
    let state = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) } as u32;
    (state & ABS_AUTOHIDE) != 0
}

pub fn enable_autohide() {
    let mut abd: APPBARDATA = unsafe { std::mem::zeroed() };
    abd.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
    let current = unsafe { SHAppBarMessage(ABM_GETSTATE, &mut abd) } as u32;
    abd.lParam = (current | ABS_AUTOHIDE) as WPARAM as LPARAM;
    unsafe {
        SHAppBarMessage(ABM_SETSTATE, &mut abd);
    }
}