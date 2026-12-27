use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DestroyMenu, GetCursorPos, GetSystemMetrics,
    LoadIconW, LoadImageW, PostQuitMessage, RegisterClassW, SetForegroundWindow, TrackPopupMenu,
    CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, HICON, IDI_APPLICATION, IMAGE_ICON, LR_DEFAULTCOLOR,
    LR_SHARED, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, SM_CXICON, SM_CXSMICON,
    TPM_BOTTOMALIGN, TPM_LEFTALIGN, WINDOW_EX_STYLE, WM_APP, WM_COMMAND, WM_DESTROY, WM_RBUTTONUP,
    WNDCLASSW, WS_OVERLAPPEDWINDOW,
};

use crate::win32::to_wide;

/// Load the embedded multi-size application icon resource (ID 1) at the OS metric size,
/// falling back to `IDI_APPLICATION` if no custom resource is embedded.
pub fn load_app_icon(small: bool) -> HICON {
    unsafe {
        let hinst = GetModuleHandleW(PCWSTR::null()).unwrap_or_default();
        let metric = if small { SM_CXSMICON } else { SM_CXICON };
        let cx = GetSystemMetrics(metric).max(if small { 16 } else { 32 });
        if let Ok(h) = LoadImageW(
            hinst,
            PCWSTR(std::ptr::without_provenance::<u16>(1)),
            IMAGE_ICON,
            cx,
            cx,
            LR_DEFAULTCOLOR | LR_SHARED,
        ) {
            if !h.0.is_null() {
                return HICON(h.0);
            }
        }
        LoadIconW(None, IDI_APPLICATION).unwrap_or_default()
    }
}

pub const WM_TRAY_CALLBACK: u32 = WM_APP + 1;
pub const WM_TASKBAR_EVENT: u32 = WM_APP + 2;

pub const CMD_SETTINGS: usize = 1000;
pub const CMD_PAUSE: usize = 1001;
pub const CMD_RELOAD: usize = 1002;
pub const CMD_EXIT: usize = 1003;

pub struct TrayHost {
    pub hwnd: HWND,
    nid: NOTIFYICONDATAW,
    icon_added: bool,
}

impl TrayHost {
    pub fn create(
        show_icon: bool,
        wnd_proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
    ) -> windows::core::Result<Self> {
        let class_name = to_wide("CenterTaskBarX_TrayHost");
        let hinstance = unsafe { GetModuleHandleW(PCWSTR::null())? };

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        unsafe {
            RegisterClassW(&wc);
        }

        let title = to_wide("CenterTaskBarX");
        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE(0),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                WS_OVERLAPPEDWINDOW,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                None,
                None,
                hinstance,
                None,
            )?
        };

        let mut nid = NOTIFYICONDATAW {
            cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: WM_TRAY_CALLBACK,
            hIcon: load_app_icon(true),
            ..Default::default()
        };

        let tip = to_wide("CenterTaskBarX — Double-click for Settings");
        let copy_len = tip.len().min(nid.szTip.len());
        nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);

        let mut icon_added = false;
        if show_icon {
            unsafe {
                icon_added = Shell_NotifyIconW(NIM_ADD, &nid).as_bool();
            }
        }

        Ok(Self {
            hwnd,
            nid,
            icon_added,
        })
    }
}

pub fn set_tray_icon_visible(hwnd: HWND, visible: bool) {
    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: 1,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_CALLBACK,
        hIcon: load_app_icon(true),
        ..Default::default()
    };
    let tip = to_wide("CenterTaskBarX — Double-click for Settings");
    let copy_len = tip.len().min(nid.szTip.len());
    nid.szTip[..copy_len].copy_from_slice(&tip[..copy_len]);
    unsafe {
        let _ = Shell_NotifyIconW(if visible { NIM_ADD } else { NIM_DELETE }, &nid);
    }
}

pub fn show_context_menu(hwnd: HWND, paused: bool) {
    unsafe {
        let Ok(menu) = CreatePopupMenu() else {
            return;
        };
        let settings_txt = to_wide("Open Settings");
        let pause_flag = if paused { MF_CHECKED } else { MF_UNCHECKED };
        let pause_txt = to_wide("Pause Centering & Styling");
        let reload_txt = to_wide("Reload Config");
        let exit_txt = to_wide("Exit (Restore Taskbar)");

        let _ = AppendMenuW(menu, MF_STRING, CMD_SETTINGS, PCWSTR(settings_txt.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(
            menu,
            MF_STRING | pause_flag,
            CMD_PAUSE,
            PCWSTR(pause_txt.as_ptr()),
        );
        let _ = AppendMenuW(menu, MF_STRING, CMD_RELOAD, PCWSTR(reload_txt.as_ptr()));
        let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
        let _ = AppendMenuW(menu, MF_STRING, CMD_EXIT, PCWSTR(exit_txt.as_ptr()));

        let mut pt = POINT::default();
        let _ = GetCursorPos(&mut pt);
        let _ = SetForegroundWindow(hwnd);
        let _ = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_BOTTOMALIGN,
            pt.x,
            pt.y,
            0,
            hwnd,
            None,
        );
        let _ = DestroyMenu(menu);
    }
}

impl Drop for TrayHost {
    fn drop(&mut self) {
        if self.icon_added {
            unsafe {
                let _ = Shell_NotifyIconW(NIM_DELETE, &self.nid);
            }
        }
    }
}

#[allow(dead_code)]
fn _unused_consts() {
    let _ = (WM_COMMAND, WM_DESTROY, WM_RBUTTONUP, PostQuitMessage);
}
