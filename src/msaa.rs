use windows::core::{Interface, VARIANT};
use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CoInitializeEx, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Accessibility::{
    AccessibleChildren, AccessibleObjectFromWindow, IAccessible,
};
use windows::Win32::UI::WindowsAndMessaging::OBJID_CLIENT;

/// Initialize COM on the current thread (safe to call multiple times).
pub fn init_com() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
    }
}

/// Bounding span of all taskbar button items inside `MSTaskListWClass`.
#[derive(Debug, Clone, Copy)]
pub struct TaskListSpan {
    pub start: i32,
    pub end: i32,
    pub count: usize,
}

impl TaskListSpan {
    pub fn length(&self) -> i32 {
        (self.end - self.start).max(0)
    }
}

/// Query MSAA (`IAccessible`) on `MSTaskListWClass` to measure the exact span
/// of visible taskbar buttons along the primary axis (`horizontal`).
pub fn measure_tasklist_span(task_list_hwnd: HWND, horizontal: bool) -> Option<TaskListSpan> {
    unsafe {
        let mut acc_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        if AccessibleObjectFromWindow(
            task_list_hwnd,
            OBJID_CLIENT.0 as u32,
            &IAccessible::IID,
            &mut acc_ptr,
        )
        .is_err()
            || acc_ptr.is_null()
        {
            return None;
        }
        let acc = IAccessible::from_raw(acc_ptr);
        let count = acc.accChildCount().ok()? as usize;
        if count == 0 {
            return None;
        }

        let mut children = vec![VARIANT::default(); count];
        let mut obtained: i32 = 0;
        if AccessibleChildren(&acc, 0, &mut children, &mut obtained).is_err() || obtained <= 0 {
            return None;
        }

        let mut min_pos = i32::MAX;
        let mut max_pos = i32::MIN;
        let mut valid_count = 0usize;

        for var in children.into_iter().take(obtained as usize) {
            // Child elements can be VT_I4 (simple child IDs) or VT_DISPATCH.
            let mut x = 0i32;
            let mut y = 0i32;
            let mut w = 0i32;
            let mut h = 0i32;

            let is_i4 = i32::try_from(&var).is_ok();
            if is_i4
                && acc
                    .accLocation(&mut x, &mut y, &mut w, &mut h, &var)
                    .is_ok()
                && w > 0
                && h > 0
            {
                if horizontal {
                    min_pos = min_pos.min(x);
                    max_pos = max_pos.max(x + w);
                } else {
                    min_pos = min_pos.min(y);
                    max_pos = max_pos.max(y + h);
                }
                valid_count += 1;
            }
        }

        if valid_count == 0 || min_pos >= max_pos {
            None
        } else {
            Some(TaskListSpan {
                start: min_pos,
                end: max_pos,
                count: valid_count,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win32::discover_taskbars;

    #[test]
    fn live_taskbar_discovery_and_msaa_span() {
        init_com();
        assert!(measure_tasklist_span(HWND::default(), true).is_none());

        let taskbars = discover_taskbars();
        if taskbars.is_empty() && std::env::var_os("CI").is_some() {
            return;
        }
        assert!(
            !taskbars.is_empty(),
            "Expected at least primary Shell_TrayWnd"
        );
        let primary = taskbars
            .iter()
            .find(|t| t.is_primary)
            .expect("Primary taskbar");
        let list_hwnd = primary.task_list_hwnd.expect("MSTaskListWClass");
        let span = measure_tasklist_span(list_hwnd, primary.is_horizontal);
        if span.is_none() && std::env::var_os("CI").is_some() {
            return;
        }
        assert!(
            span.is_some(),
            "Expected non-empty MSAA span on live taskbar"
        );
        let s = span.unwrap();
        assert!(s.count >= 1 && s.length() > 0);
    }
}
