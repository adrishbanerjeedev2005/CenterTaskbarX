use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use windows::core::s;
use windows::Win32::Foundation::{BOOL, COLORREF, HWND};
use windows::Win32::Graphics::Gdi::{
    CombineRgn, CreateRectRgn, CreateRoundRectRgn, DeleteObject, MonitorFromWindow, SetWindowRgn,
    HRGN, MONITOR_DEFAULTTONEAREST, RGN_OR,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleA, GetProcAddress};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, GWL_EXSTYLE, LWA_ALPHA,
    WS_EX_LAYERED,
};

use crate::config::{Config, TaskbarStyle};
use crate::msaa::measure_tasklist_span;
use crate::win32::{
    get_window_rect, has_maximized_window_on_monitor, set_window_visible, TaskbarInfo,
};

// Undocumented Windows 10/11 SetWindowCompositionAttribute types
#[repr(C)]
#[derive(Clone, Copy)]
enum AccentState {
    Disabled = 0,
    EnableGradient = 1,
    EnableTransparentGradient = 2,
    EnableBlurBehind = 3,
    EnableAcrylicBlurBehind = 4,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32, // ABGR
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttributeData {
    attribute: u32,
    data: *mut c_void,
    size_of_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttributeData) -> BOOL;

const WCA_ACCENT_POLICY: u32 = 19;

#[derive(PartialEq, Eq, Clone, Copy)]
struct RegionKey {
    w: i32,
    h: i32,
    radius: i32,
    margin: i32,
    segments: bool,
    span_start: i32,
    span_end: i32,
}

pub struct TaskbarStyler {
    swca: Option<SetWindowCompositionAttributeFn>,
    last_regions: Mutex<HashMap<isize, RegionKey>>,
    last_backdrops: Mutex<HashMap<isize, (u32, u32, Instant)>>,
}

impl TaskbarStyler {
    pub fn new() -> Self {
        let swca = unsafe {
            let user32 = GetModuleHandleA(s!("user32.dll")).ok();
            user32.and_then(|h| {
                GetProcAddress(h, s!("SetWindowCompositionAttribute"))
                    .map(|p| std::mem::transmute::<_, SetWindowCompositionAttributeFn>(p))
            })
        };
        Self {
            swca,
            last_regions: Mutex::new(HashMap::new()),
            last_backdrops: Mutex::new(HashMap::new()),
        }
    }

    pub fn apply(&self, taskbars: &[TaskbarInfo], cfg: &Config) {
        if cfg.pause {
            return;
        }

        for tb in taskbars {
            let mon = unsafe { MonitorFromWindow(tb.hwnd, MONITOR_DEFAULTTONEAREST) };
            let is_max = has_maximized_window_on_monitor(mon);

            let effective_style = if is_max && cfg.default_style_on_win_max {
                cfg.style_on_max
            } else {
                cfg.primary_style
            };

            self.apply_backdrop(tb.hwnd, effective_style, cfg);
            self.apply_region(tb, effective_style, is_max, cfg);
            self.apply_opacity(tb, cfg);
            self.apply_visibility(tb, cfg);
        }
    }

    pub fn reset_all(&self, taskbars: &[TaskbarInfo]) {
        if let Ok(mut map) = self.last_regions.lock() {
            map.clear();
        }
        if let Ok(mut map) = self.last_backdrops.lock() {
            map.clear();
        }
        for tb in taskbars {
            self.set_accent(tb.hwnd, AccentState::Disabled, 0);
            unsafe {
                let _ = SetWindowRgn(tb.hwnd, HRGN::default(), true);
            }
            if let Some(start) = tb.start_hwnd {
                set_window_visible(start, true);
            }
            if let Some(tray) = tb.tray_hwnd {
                set_window_visible(tray, true);
            }
        }
    }

    fn apply_backdrop(&self, hwnd: HWND, style: TaskbarStyle, cfg: &Config) {
        let abgr = ((cfg.color_a as u32) << 24)
            | ((cfg.color_b as u32) << 16)
            | ((cfg.color_g as u32) << 8)
            | (cfg.color_r as u32);

        match style {
            TaskbarStyle::Default => self.set_accent(hwnd, AccentState::Disabled, 0),
            TaskbarStyle::Transparent => {
                self.set_accent(hwnd, AccentState::EnableTransparentGradient, 0x0000_0000);
            }
            TaskbarStyle::Blur => {
                self.set_accent(hwnd, AccentState::EnableBlurBehind, abgr);
            }
            TaskbarStyle::Acrylic | TaskbarStyle::FloatingPill => {
                self.set_accent(hwnd, AccentState::EnableAcrylicBlurBehind, abgr);
            }
            TaskbarStyle::TransparentGradient => {
                // Semi-transparent tinted gradient
                self.set_accent(hwnd, AccentState::EnableGradient, abgr);
            }
            TaskbarStyle::Opaque => {
                // Solid opaque custom RGB color (force alpha = 255)
                let solid_abgr = 0xFF00_0000 | (abgr & 0x00FF_FFFF);
                self.set_accent(hwnd, AccentState::EnableGradient, solid_abgr);
            }
        }
    }

    fn apply_region(&self, tb: &TaskbarInfo, style: TaskbarStyle, is_max: bool, cfg: &Config) {
        let wants_floating = style == TaskbarStyle::FloatingPill && !is_max;
        let dpi_scale = |px: i32| (px * tb.dpi as i32) / 96;
        let radius = if cfg.taskbar_rounding > 0 {
            dpi_scale(cfg.taskbar_rounding)
        } else if wants_floating {
            dpi_scale(12)
        } else {
            0
        };

        if radius <= 0 && !cfg.taskbar_segments {
            unsafe {
                let _ = SetWindowRgn(tb.hwnd, HRGN::default(), true);
            }
            return;
        }

        let w = tb.rect.right - tb.rect.left;
        let h = tb.rect.bottom - tb.rect.top;
        if w <= 0 || h <= 0 {
            return;
        }

        let span = tb
            .task_list_hwnd
            .and_then(|tl| measure_tasklist_span(tl, tb.is_horizontal));
        let margin = if wants_floating || radius > 0 {
            cfg.floating_margin_px.max(0)
        } else {
            0
        };
        let key = RegionKey {
            w,
            h,
            radius,
            margin,
            segments: cfg.taskbar_segments,
            span_start: span.map(|s| s.start).unwrap_or(0),
            span_end: span.map(|s| s.end).unwrap_or(0),
        };
        if let Ok(mut map) = self.last_regions.lock() {
            let k = tb.hwnd.0 as isize;
            if map.get(&k) == Some(&key) {
                return;
            }
            map.insert(k, key);
        }

        unsafe {
            if cfg.taskbar_segments {
                // Segmented floating pills: Start + TaskList + Tray
                let combined = CreateRectRgn(0, 0, 0, 0);
                let mut has_any = false;
                let top_y = 4;
                let bot_y = (h - 4).max(8);

                if let Some(start_rect) = tb.start_hwnd.and_then(get_window_rect) {
                    let l = (start_rect.left - tb.rect.left + 2).max(2);
                    let right = (start_rect.right - tb.rect.left - 2).min(w - 2);
                    if right > l {
                        let r = CreateRoundRectRgn(l, top_y, right, bot_y, radius, radius);
                        let _ = CombineRgn(combined, combined, r, RGN_OR);
                        let _ = DeleteObject(r);
                        has_any = true;
                    }
                }

                if let Some(task_list) = tb.task_list_hwnd {
                    if let Some(span) = measure_tasklist_span(task_list, tb.is_horizontal) {
                        if tb.is_horizontal {
                            let l = (span.start - tb.rect.left - 8).max(2);
                            let right = (span.end - tb.rect.left + 8).min(w - 2);
                            if right > l {
                                let r = CreateRoundRectRgn(l, top_y, right, bot_y, radius, radius);
                                let _ = CombineRgn(combined, combined, r, RGN_OR);
                                let _ = DeleteObject(r);
                                has_any = true;
                            }
                        }
                    }
                }

                if let Some(tray_rect) = tb.tray_hwnd.and_then(get_window_rect) {
                    let l = (tray_rect.left - tb.rect.left - 4).max(2);
                    let right = (tray_rect.right - tb.rect.left - 2).min(w - 2);
                    if right > l {
                        let r = CreateRoundRectRgn(l, top_y, right, bot_y, radius, radius);
                        let _ = CombineRgn(combined, combined, r, RGN_OR);
                        let _ = DeleteObject(r);
                        has_any = true;
                    }
                }

                if has_any {
                    let _ = SetWindowRgn(tb.hwnd, combined, true);
                } else {
                    let _ = DeleteObject(combined);
                }
            } else {
                let margin = if wants_floating || radius > 0 {
                    cfg.floating_margin_px.max(0)
                } else {
                    0
                };
                let margin_y = if margin > 0 { (margin / 2).max(2) } else { 0 };
                let rgn = CreateRoundRectRgn(
                    margin,
                    margin_y,
                    (w - margin).max(margin + 1),
                    (h - margin_y).max(margin_y + 1),
                    radius,
                    radius,
                );
                let _ = SetWindowRgn(tb.hwnd, rgn, true);
            }
        }
    }

    fn apply_opacity(&self, tb: &TaskbarInfo, cfg: &Config) {
        let alpha = if tb.is_primary {
            cfg.total_primary_opacity
        } else {
            cfg.total_secondary_opacity
        };
        if alpha == 255 {
            return;
        }
        unsafe {
            let ex = GetWindowLongW(tb.hwnd, GWL_EXSTYLE);
            if (ex & WS_EX_LAYERED.0 as i32) == 0 {
                let _ = SetWindowLongW(tb.hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as i32);
            }
            let _ = SetLayeredWindowAttributes(tb.hwnd, COLORREF(0), alpha, LWA_ALPHA);
        }
    }

    fn apply_visibility(&self, tb: &TaskbarInfo, cfg: &Config) {
        if let Some(start) = tb.start_hwnd {
            let hide = if tb.is_primary {
                cfg.hide_primary_start_button
            } else {
                cfg.hide_secondary_start_button
            };
            if hide {
                set_window_visible(start, false);
            }
        }
        if let Some(tray) = tb.tray_hwnd {
            let hide = if tb.is_primary {
                cfg.hide_primary_notify_wnd
            } else {
                cfg.hide_secondary_notify_wnd
            };
            if hide {
                set_window_visible(tray, false);
            }
        }
    }

    fn set_accent(&self, hwnd: HWND, state: AccentState, gradient_color: u32) {
        let state_u32 = state as u32;
        if let Ok(mut map) = self.last_backdrops.lock() {
            let key = hwnd.0 as isize;
            if let Some(&(prev_state, prev_col, prev_time)) = map.get(&key) {
                if prev_state == state_u32
                    && prev_col == gradient_color
                    && (state_u32 == AccentState::Disabled as u32
                        || prev_time.elapsed() < Duration::from_secs(2))
                {
                    return;
                }
            }
            map.insert(key, (state_u32, gradient_color, Instant::now()));
        }
        let Some(swca) = self.swca else {
            return;
        };
        let mut policy = AccentPolicy {
            accent_state: state as u32,
            accent_flags: 2,
            gradient_color,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttributeData {
            attribute: WCA_ACCENT_POLICY,
            data: &mut policy as *mut _ as *mut c_void,
            size_of_data: std::mem::size_of::<AccentPolicy>(),
        };
        unsafe {
            let _ = swca(hwnd, &mut data);
        }
    }
}

/// Enable Windows DWM Gaussian blur behind a custom HWND without creating a full TaskbarStyler.
pub(crate) fn enable_window_blur(hwnd: HWND, abgr: u32) {
    unsafe {
        let user32 = GetModuleHandleA(s!("user32.dll")).ok();
        let swca: Option<SetWindowCompositionAttributeFn> = user32
            .and_then(|h| GetProcAddress(h, s!("SetWindowCompositionAttribute")))
            .map(|p| std::mem::transmute(p));
        let Some(swca) = swca else {
            return;
        };
        let mut policy = AccentPolicy {
            accent_state: AccentState::EnableBlurBehind as u32,
            accent_flags: 2,
            gradient_color: abgr,
            animation_id: 0,
        };
        let mut data = WindowCompositionAttributeData {
            attribute: WCA_ACCENT_POLICY,
            data: &mut policy as *mut _ as *mut c_void,
            size_of_data: std::mem::size_of::<AccentPolicy>(),
        };
        let _ = swca(hwnd, &mut data);
    }
}
