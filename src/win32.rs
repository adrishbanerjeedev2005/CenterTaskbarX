use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::{BOOL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, HMONITOR, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ,
};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{
    GetDpiForWindow, SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumChildWindows, EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, GetForegroundWindow,
    GetParent, GetWindowLongW, GetWindowPlacement, GetWindowRect, GetWindowThreadProcessId,
    IsWindow, IsWindowVisible, PostMessageW, SendMessageW, SetWindowPos, ShowWindow, GWL_EXSTYLE,
    GWL_STYLE, HWND_TOP, SWP_ASYNCWINDOWPOS, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER, SW_HIDE,
    SW_MAXIMIZE, SW_SHOW, WINDOWPLACEMENT, WM_CLOSE, WS_CAPTION, WS_EX_TOOLWINDOW,
};

pub fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

pub fn enable_per_monitor_dpi() {
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
}

#[derive(Debug, Clone)]
pub struct TaskbarInfo {
    pub hwnd: HWND,
    pub is_primary: bool,
    pub rebar_hwnd: Option<HWND>,
    pub task_sw_hwnd: Option<HWND>,
    pub task_list_hwnd: Option<HWND>,
    pub start_hwnd: Option<HWND>,
    pub tray_hwnd: Option<HWND>,
    pub rect: RECT,
    pub is_horizontal: bool,
    pub dpi: u32,
}

pub fn get_class_name(hwnd: HWND) -> String {
    let mut buf = [0u16; 128];
    let len = unsafe { GetClassNameW(hwnd, &mut buf) };
    if len <= 0 {
        return String::new();
    }
    String::from_utf16_lossy(&buf[..len as usize])
}

pub fn get_window_rect(hwnd: HWND) -> Option<RECT> {
    let mut rect = RECT::default();
    unsafe {
        if GetWindowRect(hwnd, &mut rect).is_ok() {
            Some(rect)
        } else {
            None
        }
    }
}

pub fn find_window_by_class(class_name: &str) -> Option<HWND> {
    let wide = to_wide(class_name);
    let hwnd = unsafe { FindWindowW(PCWSTR(wide.as_ptr()), PCWSTR::null()) }.ok()?;
    if hwnd.0.is_null() {
        None
    } else {
        Some(hwnd)
    }
}

pub fn find_child_by_class(parent: HWND, class_name: &str) -> Option<HWND> {
    let wide = to_wide(class_name);
    let hwnd = unsafe {
        FindWindowExW(
            parent,
            HWND::default(),
            PCWSTR(wide.as_ptr()),
            PCWSTR::null(),
        )
    }
    .ok()?;
    if hwnd.0.is_null() {
        None
    } else {
        Some(hwnd)
    }
}

/// Discover primary (`Shell_TrayWnd`) and secondary (`Shell_SecondaryTrayWnd`) taskbars.
pub fn discover_taskbars() -> Vec<TaskbarInfo> {
    let mut list = Vec::new();

    if let Some(primary) = find_window_by_class("Shell_TrayWnd") {
        if let Some(info) = inspect_taskbar(primary, true) {
            list.push(info);
        }
    }

    let mut secondary_hwnds: Vec<HWND> = Vec::new();
    unsafe extern "system" fn enum_sec(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let out = &mut *(lparam.0 as *mut Vec<HWND>);
        if get_class_name(hwnd) == "Shell_SecondaryTrayWnd" {
            out.push(hwnd);
        }
        BOOL(1)
    }
    unsafe {
        let _ = EnumWindows(
            Some(enum_sec),
            LPARAM(&mut secondary_hwnds as *mut _ as isize),
        );
    }

    for sec in secondary_hwnds {
        if let Some(info) = inspect_taskbar(sec, false) {
            list.push(info);
        }
    }

    list
}

fn inspect_taskbar(hwnd: HWND, is_primary: bool) -> Option<TaskbarInfo> {
    let rect = get_window_rect(hwnd)?;
    let width = rect.right - rect.left;
    let height = rect.bottom - rect.top;
    let is_horizontal = width >= height;
    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96);

    let mut start_hwnd = find_child_by_class(hwnd, "Start");
    let mut tray_hwnd = find_child_by_class(hwnd, "TrayNotifyWnd");
    let mut rebar_hwnd = find_child_by_class(hwnd, "ReBarWindow32");
    let mut task_sw_hwnd = rebar_hwnd.and_then(|r| find_child_by_class(r, "MSTaskSwWClass"));
    let mut task_list_hwnd =
        task_sw_hwnd.and_then(|sw| find_child_by_class(sw, "MSTaskListWClass"));

    // Secondary taskbars or Win11 builds may nest WorkerW / MSTaskListWClass differently.
    if task_list_hwnd.is_none() {
        let mut found: (Option<HWND>, Option<HWND>, Option<HWND>, Option<HWND>) =
            (start_hwnd, tray_hwnd, rebar_hwnd, task_list_hwnd);
        unsafe extern "system" fn enum_child(child: HWND, lparam: LPARAM) -> BOOL {
            let f =
                &mut *(lparam.0 as *mut (Option<HWND>, Option<HWND>, Option<HWND>, Option<HWND>));
            let cls = get_class_name(child);
            match cls.as_str() {
                "Start" if f.0.is_none() => f.0 = Some(child),
                "TrayNotifyWnd" if f.1.is_none() => f.1 = Some(child),
                "WorkerW" | "ReBarWindow32" if f.2.is_none() => f.2 = Some(child),
                "MSTaskListWClass" if f.3.is_none() => f.3 = Some(child),
                _ => {}
            }
            BOOL(1)
        }
        unsafe {
            let _ = EnumChildWindows(
                hwnd,
                Some(enum_child),
                LPARAM(&mut found as *mut _ as isize),
            );
        }
        start_hwnd = found.0;
        tray_hwnd = found.1;
        rebar_hwnd = found.2;
        task_list_hwnd = found.3;
    }

    if task_sw_hwnd.is_none() {
        task_sw_hwnd = find_child_by_class(hwnd, "MSTaskSwWClass");
    }

    Some(TaskbarInfo {
        hwnd,
        is_primary,
        rebar_hwnd,
        task_sw_hwnd,
        task_list_hwnd,
        start_hwnd,
        tray_hwnd,
        rect,
        is_horizontal,
        dpi,
    })
}

pub fn set_window_pos_only(hwnd: HWND, x: i32, y: i32) {
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            x,
            y,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS,
        );
    }
}

pub fn set_window_pos_top(hwnd: HWND, x: i32, y: i32) {
    const SWP_NOSENDCHANGING: u32 = 0x0400;
    unsafe {
        let _ = SetWindowPos(
            hwnd,
            HWND_TOP,
            x,
            y,
            0,
            0,
            windows::Win32::UI::WindowsAndMessaging::SET_WINDOW_POS_FLAGS(
                SWP_NOSIZE.0 | SWP_NOACTIVATE.0 | SWP_ASYNCWINDOWPOS.0 | SWP_NOSENDCHANGING,
            ),
        );
    }
}

pub fn set_window_visible(hwnd: HWND, visible: bool) {
    unsafe {
        let _ = ShowWindow(hwnd, if visible { SW_SHOW } else { SW_HIDE });
    }
}

pub fn is_window_valid(hwnd: HWND) -> bool {
    !hwnd.0.is_null() && unsafe { IsWindow(hwnd).as_bool() }
}

pub fn get_window_pid(hwnd: HWND) -> Option<u32> {
    if hwnd.0.is_null() {
        return None;
    }
    let mut pid = 0u32;
    let tid = unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    if tid != 0 && pid != 0 {
        Some(pid)
    } else {
        None
    }
}

pub fn is_on_battery() -> bool {
    let mut status = SYSTEM_POWER_STATUS::default();
    unsafe {
        if GetSystemPowerStatus(&mut status).is_ok() {
            status.ACLineStatus == 0
        } else {
            false
        }
    }
}

pub fn is_fullscreen_app_active() -> bool {
    unsafe {
        let fg = GetForegroundWindow();
        if fg.0.is_null() || !IsWindowVisible(fg).as_bool() {
            return false;
        }
        if get_window_pid(fg) == Some(GetCurrentProcessId()) {
            return false;
        }
        let ex_style = GetWindowLongW(fg, GWL_EXSTYLE);
        if (ex_style & WS_EX_TOOLWINDOW.0 as i32) != 0 {
            return false;
        }
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            fg,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut _,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return false;
        }

        let cls = get_class_name(fg);
        if matches!(
            cls.as_str(),
            "Shell_TrayWnd"
                | "Shell_SecondaryTrayWnd"
                | "Progman"
                | "WorkerW"
                | "Windows.UI.Core.CoreWindow"
                | "Shell_InputSwitchTopLevelWindow"
        ) {
            return false;
        }

        // Ignore normal maximized captioned desktop windows (e.g. when auto-hide taskbar
        // or DWM shadow bounds extend past rcMonitor.bottom).
        let style = GetWindowLongW(fg, GWL_STYLE);
        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(fg, &mut wp).is_ok()
            && wp.showCmd == SW_MAXIMIZE.0 as u32
            && (style & WS_CAPTION.0 as i32) == WS_CAPTION.0 as i32
        {
            return false;
        }

        let Some(rect) = get_window_rect(fg) else {
            return false;
        };
        let monitor = MonitorFromWindow(fg, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(monitor, &mut mi).as_bool() {
            return false;
        }
        rect.left <= mi.rcMonitor.left
            && rect.top <= mi.rcMonitor.top
            && rect.right >= mi.rcMonitor.right
            && rect.bottom >= mi.rcMonitor.bottom
    }
}

pub fn has_maximized_window_on_monitor(target_mon: HMONITOR) -> bool {
    struct State {
        target_mon: HMONITOR,
        found: bool,
    }
    unsafe extern "system" fn enum_win(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &mut *(lparam.0 as *mut State);
        if state.found {
            return BOOL(0);
        }
        if !IsWindowVisible(hwnd).as_bool() {
            return BOOL(1);
        }
        let mut cloaked: u32 = 0;
        let _ = DwmGetWindowAttribute(
            hwnd,
            DWMWA_CLOAKED,
            &mut cloaked as *mut _ as *mut _,
            std::mem::size_of::<u32>() as u32,
        );
        if cloaked != 0 {
            return BOOL(1);
        }

        let mut wp = WINDOWPLACEMENT {
            length: std::mem::size_of::<WINDOWPLACEMENT>() as u32,
            ..Default::default()
        };
        if GetWindowPlacement(hwnd, &mut wp).is_ok() && wp.showCmd == SW_MAXIMIZE.0 as u32 {
            let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
            if mon == state.target_mon {
                let cls = get_class_name(hwnd);
                if !matches!(
                    cls.as_str(),
                    "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Progman"
                ) {
                    state.found = true;
                    return BOOL(0);
                }
            }
        }
        BOOL(1)
    }

    let mut state = State {
        target_mon,
        found: false,
    };
    unsafe {
        let _ = EnumWindows(Some(enum_win), LPARAM(&mut state as *mut _ as isize));
    }
    state.found
}

pub fn stop_existing_instance() {
    let wide = to_wide("CenterTaskBarX_TrayHost");
    if let Ok(hwnd) = unsafe { FindWindowW(PCWSTR(wide.as_ptr()), PCWSTR::null()) } {
        if !hwnd.0.is_null() {
            unsafe {
                let _ = PostMessageW(hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
            }
        }
    }
}

pub fn show_start_menu() {
    // Toggle Start via Taskbar WM_SYSCOMMAND / SC_TASKLIST
    if let Some(shell) = find_window_by_class("Shell_TrayWnd") {
        unsafe {
            let _ = SendMessageW(
                shell,
                0x0112, /* WM_SYSCOMMAND */
                WPARAM(0xF130 /* SC_TASKLIST */),
                LPARAM(0),
            );
        }
    }
}

pub fn get_parent_hwnd(hwnd: HWND) -> Option<HWND> {
    let p = unsafe { GetParent(hwnd) }.ok()?;
    if p.0.is_null() {
        None
    } else {
        Some(p)
    }
}

const RUN_KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN_VALUE: &str = "CenterTaskBarX";

pub fn is_autostart_enabled() -> bool {
    let subkey = to_wide(RUN_KEY);
    let val_name = to_wide(RUN_VALUE);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_READ,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let mut len: u32 = 0;
        let exists = RegQueryValueExW(
            hkey,
            PCWSTR(val_name.as_ptr()),
            None,
            None,
            None,
            Some(&mut len),
        )
        .is_ok();
        let _ = RegCloseKey(hkey);
        exists
    }
}

pub fn set_autostart_enabled(enable: bool) -> bool {
    let subkey = to_wide(RUN_KEY);
    let val_name = to_wide(RUN_VALUE);
    unsafe {
        let mut hkey = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(subkey.as_ptr()),
            0,
            KEY_SET_VALUE,
            &mut hkey,
        )
        .is_err()
        {
            return false;
        }
        let ok = if enable {
            if let Ok(exe) = std::env::current_exe() {
                let cmd = format!("\"{}\" --silent", exe.display());
                let cmd_w = to_wide(&cmd);
                let bytes =
                    std::slice::from_raw_parts(cmd_w.as_ptr() as *const u8, cmd_w.len() * 2);
                RegSetValueExW(hkey, PCWSTR(val_name.as_ptr()), 0, REG_SZ, Some(bytes)).is_ok()
            } else {
                false
            }
        } else {
            RegDeleteValueW(hkey, PCWSTR(val_name.as_ptr())).is_ok()
        };
        let _ = RegCloseKey(hkey);
        ok
    }
}

#[allow(dead_code)]
pub fn unused_pwstr_keep(_: PWSTR, _: POINT, _: LRESULT) {}
