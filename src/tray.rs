use crate::error_log;
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows_sys::Win32::Foundation::{GetLastError, HWND, POINT};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE,
    NIM_MODIFY, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow, TrackPopupMenu,
    HICON, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, TPM_NONOTIFY, TPM_RETURNCMD,
    WM_APP,
};

pub const WM_TRAYICON: u32 = WM_APP + 1;
const TRAY_UID: u32 = 1;

pub const IDM_MONITOR: usize = 1001;
pub const IDM_NOTIFICATIONS: usize = 1002;
pub const IDM_STARTUP: usize = 1003;
pub const IDM_CAT_WHITE: usize = 1004;
pub const IDM_CAT_BLACK: usize = 1005;
pub const IDM_ERROR_LOG: usize = 1006;
pub const IDM_EXIT: usize = 1099;

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn to_wide_fixed<const N: usize>(s: &str) -> [u16; N] {
    let mut buf = [0u16; N];
    let wide: Vec<u16> = OsStr::new(s).encode_wide().collect();
    let len = wide.len().min(N.saturating_sub(1));
    buf[..len].copy_from_slice(&wide[..len]);
    buf
}

pub struct Tray {
    hwnd: HWND,
    current_icon: HICON,
    added: bool,
}

impl Tray {
    pub fn new(hwnd: HWND, initial_icon: HICON) -> Self {
        let mut tray = Self {
            hwnd,
            current_icon: initial_icon,
            added: false,
        };
        tray.add();
        tray
    }

    fn base_nid(&self) -> NOTIFYICONDATAW {
        let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
        nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = self.hwnd;
        nid.uID = TRAY_UID;
        nid.uCallbackMessage = WM_TRAYICON;
        nid
    }

    fn add(&mut self) {
        let mut nid = self.base_nid();
        nid.uFlags = NIF_MESSAGE | NIF_TIP | if self.current_icon.is_null() { 0 } else { NIF_ICON };
        nid.hIcon = self.current_icon;
        nid.szTip = to_wide_fixed::<128>("カクスニャー");
        let status = unsafe { Shell_NotifyIconW(NIM_ADD, &mut nid) };
        if status == 0 {
            error_log::log_failure("Shell_NotifyIconW(NIM_ADD)", unsafe { GetLastError() } as i64);
        }
        self.added = status != 0;
    }

    pub fn set_icon(&mut self, icon: HICON) {
        if icon.is_null() {
            return;
        }
        self.current_icon = icon;
        let mut nid = self.base_nid();
        nid.uFlags = NIF_ICON;
        nid.hIcon = self.current_icon;
        let op = if self.added { NIM_MODIFY } else { NIM_ADD };
        let status = unsafe { Shell_NotifyIconW(op, &mut nid) };
        if status == 0 {
            let label = if self.added {
                "Shell_NotifyIconW(NIM_MODIFY:ICON)"
            } else {
                "Shell_NotifyIconW(NIM_ADD:ICON)"
            };
            error_log::log_failure(label, unsafe { GetLastError() } as i64);
        }
        self.added = true;
    }

    pub fn set_tip(&self, tip: &str) {
        if !self.added {
            return;
        }
        let mut nid = self.base_nid();
        nid.uFlags = NIF_TIP;
        nid.szTip = to_wide_fixed::<128>(tip);
        let status = unsafe { Shell_NotifyIconW(NIM_MODIFY, &mut nid) };
        if status == 0 {
            error_log::log_failure("Shell_NotifyIconW(NIM_MODIFY:TIP)", unsafe {
                GetLastError()
            } as i64);
        }
    }

    pub fn show_balloon(&self, message: &str) {
        if !self.added {
            return;
        }
        let mut nid = self.base_nid();
        nid.uFlags = NIF_INFO;
        nid.szInfoTitle = to_wide_fixed::<64>("カクスニャー");
        nid.szInfo = to_wide_fixed::<256>(message);
        nid.dwInfoFlags = 0;
        nid.hBalloonIcon = std::ptr::null_mut();
        let sent = unsafe { Shell_NotifyIconW(NIM_MODIFY, &mut nid) };
        if sent == 0 {
            error_log::log_failure("Shell_NotifyIconW(NIM_MODIFY:INFO)", unsafe {
                GetLastError()
            } as i64);
        }
    }

    pub fn show_context_menu_at(
        hwnd: HWND,
        monitoring_enabled: bool,
        notifications_enabled: bool,
        startup_enabled: bool,
        is_black_cat: bool,
        error_log_enabled: bool,
    ) -> usize {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return 0;
            }

            let monitor_flag = if monitoring_enabled {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            let notify_flag = if notifications_enabled {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            let startup_flag = if startup_enabled {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            let white_flag = if !is_black_cat {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            let black_flag = if is_black_cat {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };
            let error_log_flag = if error_log_enabled {
                MF_STRING | MF_CHECKED
            } else {
                MF_STRING | MF_UNCHECKED
            };

            let _ = AppendMenuW(
                menu,
                monitor_flag,
                IDM_MONITOR,
                to_wide_null("自動監視を有効にする").as_ptr(),
            );
            let _ = AppendMenuW(
                menu,
                notify_flag,
                IDM_NOTIFICATIONS,
                to_wide_null("バルーン通知を表示する").as_ptr(),
            );
            let _ = AppendMenuW(
                menu,
                startup_flag,
                IDM_STARTUP,
                to_wide_null("スタートアップに登録する").as_ptr(),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            let _ = AppendMenuW(
                menu,
                white_flag,
                IDM_CAT_WHITE,
                to_wide_null("白猫").as_ptr(),
            );
            let _ = AppendMenuW(
                menu,
                black_flag,
                IDM_CAT_BLACK,
                to_wide_null("黒猫").as_ptr(),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            let _ = AppendMenuW(
                menu,
                error_log_flag,
                IDM_ERROR_LOG,
                to_wide_null("エラーログを保存する").as_ptr(),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, std::ptr::null());
            let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, to_wide_null("終了").as_ptr());

            let mut pt = POINT { x: 0, y: 0 };
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let cmd = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY,
                pt.x,
                pt.y,
                0,
                hwnd,
                std::ptr::null(),
            );
            let _ = DestroyMenu(menu);
            cmd as usize
        }
    }
}

impl Drop for Tray {
    fn drop(&mut self) {
        if self.added {
            let mut nid = self.base_nid();
            let status = unsafe { Shell_NotifyIconW(NIM_DELETE, &mut nid) };
            if status == 0 {
                error_log::log_failure("Shell_NotifyIconW(NIM_DELETE)", unsafe {
                    GetLastError()
                } as i64);
            }
        }
    }
}