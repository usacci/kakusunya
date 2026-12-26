#![windows_subsystem = "windows"]

mod app;
mod config;
mod error_log;
mod icon_bank;
mod overlay_preview;
mod taskbar;
mod tray;
mod tray_icons;

use crate::app::App;
use crate::config::CatThemeConfig;
use crate::icon_bank::IconBank;
use crate::tray::{
    Tray, IDM_CAT_BLACK, IDM_CAT_WHITE, IDM_ERROR_LOG, IDM_EXIT, IDM_MONITOR, IDM_NOTIFICATIONS,
    IDM_STARTUP, WM_TRAYICON,
};
use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::{Mutex, OnceLock};
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Registry::{
    RegCloseKey, RegCreateKeyW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, PostQuitMessage,
    RegisterClassW, SetTimer, TranslateMessage, WM_APP, WM_DESTROY, WM_RBUTTONUP, WM_SETTINGCHANGE,
    WM_TIMER, WNDCLASSW,
};

const TIMER_TICK: usize = 1;
const WM_TRAY_CMD: u32 = WM_APP + 2;
const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const RUN_VALUE_NAME: &str = "Kakusunya";

struct AppSync(Mutex<App>);
unsafe impl Send for AppSync {}
unsafe impl Sync for AppSync {}

static APP_STATE: OnceLock<AppSync> = OnceLock::new();

fn to_wide_null(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

fn current_exe_quoted_path() -> Option<String> {
    let path = std::env::current_exe().ok()?;
    Some(format!("\"{}\"", path.display()))
}

fn is_theme_change(lparam: LPARAM) -> bool {
    if lparam == 0 {
        return false;
    }
    unsafe {
        let ptr = lparam as *const u16;
        let mut len = 0usize;
        while len < 128 && *ptr.add(len) != 0 {
            len += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(ptr, len));
        s == "ImmersiveColorSet" || s == "WindowsThemeElement"
    }
}

fn is_startup_enabled() -> bool {
    unsafe {
        let mut hkey: HKEY = std::ptr::null_mut();
        let subkey = to_wide_null(RUN_KEY_PATH);
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }
        let value_name = to_wide_null(RUN_VALUE_NAME);
        let mut value_type: u32 = 0;
        let mut size: u32 = 0;
        let status = RegQueryValueExW(
            hkey,
            value_name.as_ptr(),
            std::ptr::null_mut(),
            &mut value_type,
            std::ptr::null_mut(),
            &mut size,
        );
        let _ = RegCloseKey(hkey);
        status == 0 && value_type == REG_SZ && size > 0
    }
}

fn set_startup_enabled(enabled: bool) {
    unsafe {
        let subkey = to_wide_null(RUN_KEY_PATH);
        let value_name = to_wide_null(RUN_VALUE_NAME);

        if enabled {
            let Some(exe_cmd) = current_exe_quoted_path() else {
                return;
            };
            let mut hkey: HKEY = std::ptr::null_mut();
            let create_status = RegCreateKeyW(HKEY_CURRENT_USER, subkey.as_ptr(), &mut hkey);
            if create_status != 0 {
                error_log::log_failure("RegCreateKeyW(Run)", create_status as i64);
                return;
            }
            let wide = to_wide_null(&exe_cmd);
            let byte_len = (wide.len() * std::mem::size_of::<u16>()) as u32;
            let set_status = RegSetValueExW(
                hkey,
                value_name.as_ptr(),
                0,
                REG_SZ,
                wide.as_ptr() as *const u8,
                byte_len,
            );
            if set_status != 0 {
                error_log::log_failure("RegSetValueExW(Run)", set_status as i64);
            }
            let _ = RegCloseKey(hkey);
        } else {
            let mut hkey: HKEY = std::ptr::null_mut();
            let open_status =
                RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_SET_VALUE, &mut hkey);
            if open_status == 0 {
                let del_status = RegDeleteValueW(hkey, value_name.as_ptr());
                if del_status != 0 {
                    error_log::log_failure("RegDeleteValueW(Run)", del_status as i64);
                }
                let _ = RegCloseKey(hkey);
            } else {
                error_log::log_failure("RegOpenKeyExW(Run:DELETE)", open_status as i64);
            }
        }
    }
}

fn handle_tray_command(cmd: usize) {
    if cmd == IDM_STARTUP {
        let next = !is_startup_enabled();
        set_startup_enabled(next);
        return;
    }

    let should_quit = {
        let Some(lock) = APP_STATE.get() else {
            return;
        };
        let mut app = lock.0.lock().unwrap_or_else(|e| e.into_inner());
        let mut quit = false;

        match cmd {
            IDM_MONITOR => app.toggle_monitoring(),
            IDM_NOTIFICATIONS => app.toggle_notifications(),
            IDM_CAT_WHITE => app.set_cat_theme(CatThemeConfig::White),
            IDM_CAT_BLACK => app.set_cat_theme(CatThemeConfig::Black),
            IDM_ERROR_LOG => {
                app.config.error_log_enabled = !app.config.error_log_enabled;
                error_log::set_enabled(app.config.error_log_enabled);
                app.config.save();
            }
            IDM_EXIT => quit = true,
            _ => {}
        }
        quit
    };

    if should_quit {
        unsafe { PostQuitMessage(0) };
    }
}

unsafe extern "system" fn main_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_SETTINGCHANGE => {
            if is_theme_change(lparam) || taskbar::is_tray_settings(lparam) {
                if let Some(lock) = APP_STATE.get() {
                    let mut app = lock.0.lock().unwrap_or_else(|e| e.into_inner());
                    app.on_tray_settings_changed();
                    app.sync_tray_svg_icon();
                }
            }
            0
        }
        WM_TIMER if wparam == TIMER_TICK => {
            if let Some(lock) = APP_STATE.get() {
                let mut app = lock.0.lock().unwrap_or_else(|e| e.into_inner());
                app.on_tick();
            }
            0
        }
        WM_TRAYICON => {
            let event = (lparam as u32) & 0xFFFF;
            match event {
                0x0202 => {
                    // WM_LBUTTONUP
                    if let Some(lock) = APP_STATE.get() {
                        let mut app = lock.0.lock().unwrap_or_else(|e| e.into_inner());
                        app.on_left_click();
                    }
                }
                WM_RBUTTONUP => {
                    let (mon, notif, is_black, err_log) = if let Some(lock) = APP_STATE.get() {
                        let app = lock.0.lock().unwrap_or_else(|e| e.into_inner());
                        (
                            app.config.monitoring_enabled,
                            app.config.notifications_enabled,
                            matches!(app.config.cat_theme, CatThemeConfig::Black),
                            app.config.error_log_enabled,
                        )
                    } else {
                        (true, true, false, false)
                    };

                    let cmd = Tray::show_context_menu_at(
                        hwnd,
                        mon,
                        notif,
                        is_startup_enabled(),
                        is_black,
                        err_log,
                    );
                    if cmd != 0 {
                        handle_tray_command(cmd);
                    }
                }
                _ => {}
            }
            0
        }
        WM_TRAY_CMD => {
            handle_tray_command(wparam);
            0
        }
        WM_DESTROY => {
            let _ = KillTimer(hwnd, TIMER_TICK);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub fn main() -> Result<(), String> {
    let class_name = to_wide_null("KakusunyaTrayWindow");
    unsafe {
        let hinstance = GetModuleHandleW(std::ptr::null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(main_wnd_proc),
            hInstance: hinstance,
            lpszClassName: class_name.as_ptr(),
            ..std::mem::zeroed()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            class_name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            hinstance,
            std::ptr::null(),
        );
        if hwnd.is_null() {
            return Err("failed to create tray window".to_string());
        }

        let icons = IconBank::load()?;
        let config = crate::config::Config::load();
        error_log::set_enabled(config.error_log_enabled);
        let initial_icon = tray_icons::current_tray_icon();
        let tray = Tray::new(hwnd, initial_icon);
        let app = App::new(icons, tray, config, tray_icons::current_tray_icon);
        let _ = APP_STATE.set(AppSync(Mutex::new(app)));

        let _ = SetTimer(hwnd, TIMER_TICK, 50, None);

        let mut msg = std::mem::zeroed();
        while GetMessageW(&mut msg, std::ptr::null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }
    Ok(())
}