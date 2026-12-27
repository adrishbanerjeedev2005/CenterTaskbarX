use std::collections::HashMap;
use std::time::Instant;
use windows::Win32::Foundation::HWND;

use crate::config::Config;
use crate::easings::resolve_easing;
use crate::msaa::measure_tasklist_span;
use crate::win32::{
    get_parent_hwnd, get_window_rect, is_on_battery, set_window_pos_only, set_window_pos_top,
    TaskbarInfo,
};

#[derive(Debug, Clone)]
struct AnimState {
    current_pos: i32,
    start_pos: i32,
    target_pos: i32,
    started_at: Instant,
    animating: bool,
    last_item_count: usize,
}

pub struct TaskbarCenterer {
    states: HashMap<isize, AnimState>,
}

impl TaskbarCenterer {
    pub fn new() -> Self {
        Self {
            states: HashMap::new(),
        }
    }

    /// Update target positions and advance any active animations.
    /// Returns `true` if any animation is currently in progress (so the caller can tick at 60Hz).
    pub fn tick(&mut self, taskbars: &[TaskbarInfo], cfg: &Config) -> bool {
        if cfg.pause || cfg.dont_center_taskbar {
            return false;
        }

        let on_battery = is_on_battery();
        let easing_name = if on_battery {
            &cfg.on_battery_animation_style
        } else {
            &cfg.animation_style
        };
        let easing_fn = resolve_easing(easing_name);
        let duration_ms = cfg.animation_speed_ms.max(1) as f64;
        let now = Instant::now();
        let mut any_animating = false;

        for tb in taskbars {
            if tb.is_primary && cfg.center_secondary_only {
                continue;
            }
            if !tb.is_primary && cfg.center_primary_only {
                continue;
            }
            let Some(task_list) = tb.task_list_hwnd else {
                continue;
            };
            let Some(task_list_rect) = get_window_rect(task_list) else {
                continue;
            };
            let Some(span) = measure_tasklist_span(task_list, tb.is_horizontal) else {
                continue;
            };

            let container_hwnd = get_parent_hwnd(task_list)
                .or(tb.task_sw_hwnd)
                .or(tb.rebar_hwnd)
                .unwrap_or(tb.hwnd);
            let Some(container_rect) = get_window_rect(container_hwnd) else {
                continue;
            };

            let (tb_start, tb_end) = if tb.is_horizontal {
                (tb.rect.left, tb.rect.right)
            } else {
                (tb.rect.top, tb.rect.bottom)
            };

            // Compute desired center point in screen coordinates.
            // Note: when sticky_start_button or center_search_button is enabled,
            // those controls move with the icons, so center against the full taskbar.
            let mut center_anchor = (tb_start + tb_end) / 2;
            if cfg.center_in_between && !cfg.sticky_start_button {
                let left_bound = tb
                    .start_hwnd
                    .and_then(get_window_rect)
                    .map(|r| if tb.is_horizontal { r.right } else { r.bottom })
                    .unwrap_or(tb_start);
                let right_bound = tb
                    .tray_hwnd
                    .and_then(get_window_rect)
                    .map(|r| if tb.is_horizontal { r.left } else { r.top })
                    .unwrap_or(tb_end);
                if right_bound > left_bound {
                    center_anchor = (left_bound + right_bound) / 2;
                }
            }

            let user_offset = if tb.is_primary {
                cfg.primary_taskbar_offset
            } else {
                cfg.secondary_taskbar_offset
            };

            let mut desired_span_start = center_anchor - (span.length() / 2) + user_offset;

            // Never allow icons to overlap the System Tray
            if let Some(tray_rect) = tb.tray_hwnd.and_then(get_window_rect) {
                let tray_start = if tb.is_horizontal {
                    tray_rect.left
                } else {
                    tray_rect.top
                };
                let max_span_start = tray_start - span.length() - 12;
                if desired_span_start > max_span_start {
                    if cfg.revert_zero_beyond_tray {
                        desired_span_start = tb_start;
                    } else {
                        desired_span_start = max_span_start.max(tb_start);
                    }
                }
            }

            let mut target_rel = if tb.is_horizontal {
                let current_inner_offset = span.start - task_list_rect.left;
                let desired_list_left = desired_span_start - current_inner_offset;
                desired_list_left - container_rect.left
            } else {
                let current_inner_offset = span.start - task_list_rect.top;
                let desired_list_top = desired_span_start - current_inner_offset;
                desired_list_top - container_rect.top
            };

            if target_rel < 0 {
                target_rel = 0;
            }

            let key = task_list.0 as isize;
            let current_rel = if tb.is_horizontal {
                task_list_rect.left - container_rect.left
            } else {
                task_list_rect.top - container_rect.top
            };

            let state = self.states.entry(key).or_insert_with(|| AnimState {
                current_pos: current_rel,
                start_pos: current_rel,
                target_pos: current_rel,
                started_at: now,
                animating: false,
                last_item_count: span.count,
            });

            if (state.target_pos - target_rel).abs() > 1 {
                state.start_pos = current_rel;
                state.target_pos = target_rel;
                state.started_at = now;
                state.animating = easing_fn.is_some();
                state.last_item_count = span.count;

                if easing_fn.is_none() {
                    state.current_pos = target_rel;
                    apply_pos(task_list, tb.is_horizontal, target_rel);
                }
            } else if !state.animating && (current_rel - state.target_pos).abs() > 2 {
                // Explorer can reset MSTaskListWClass back to 0 during layout/badge/hover passes
                // without changing span length; immediately snap back to centered target.
                state.current_pos = state.target_pos;
                apply_pos(task_list, tb.is_horizontal, state.target_pos);
            }

            if state.animating {
                if let Some(ease) = easing_fn {
                    let elapsed = now.duration_since(state.started_at).as_secs_f64() * 1000.0;
                    if elapsed >= duration_ms {
                        state.current_pos = state.target_pos;
                        state.animating = false;
                        apply_pos(task_list, tb.is_horizontal, state.target_pos);
                    } else {
                        let delta = (state.target_pos - state.start_pos) as f64;
                        let next_pos = ease(elapsed, state.start_pos as f64, delta, duration_ms)
                            .round() as i32;
                        if next_pos != state.current_pos {
                            state.current_pos = next_pos;
                            apply_pos(task_list, tb.is_horizontal, next_pos);
                        }
                        any_animating = true;
                    }
                }
            }

            // Optional sticky Start button (placed above ReBarWindow32)
            if let Some(start_hwnd) = tb.start_hwnd {
                if cfg.sticky_start_button {
                    if let Some(start_rect) = get_window_rect(start_hwnd) {
                        let start_w = if tb.is_horizontal {
                            start_rect.right - start_rect.left
                        } else {
                            start_rect.bottom - start_rect.top
                        };
                        let desired_start_pos = (desired_span_start - start_w - 4).max(tb_start);
                        let cur_start_pos = if tb.is_horizontal {
                            start_rect.left
                        } else {
                            start_rect.top
                        };
                        if (cur_start_pos - desired_start_pos).abs() > 2 {
                            apply_pos_top(
                                start_hwnd,
                                tb.is_horizontal,
                                desired_start_pos - tb_start,
                            );
                        }
                    }
                } else if let Some(start_rect) = get_window_rect(start_hwnd) {
                    let cur = if tb.is_horizontal {
                        start_rect.left
                    } else {
                        start_rect.top
                    };
                    if (cur - tb_start).abs() > 2 {
                        apply_pos_top(start_hwnd, tb.is_horizontal, 0);
                    }
                }
            }
        }

        any_animating
    }

    pub fn revert_all(&mut self, taskbars: &[TaskbarInfo]) {
        for tb in taskbars {
            if let Some(task_list) = tb.task_list_hwnd {
                set_window_pos_only(task_list, 0, 0);
            }
            if let Some(start_hwnd) = tb.start_hwnd {
                set_window_pos_top(start_hwnd, 0, 0);
            }
        }
        self.states.clear();
    }
}

fn apply_pos(hwnd: HWND, horizontal: bool, pos: i32) {
    if horizontal {
        set_window_pos_only(hwnd, pos, 0);
    } else {
        set_window_pos_only(hwnd, 0, pos);
    }
}

fn apply_pos_top(hwnd: HWND, horizontal: bool, pos: i32) {
    if horizontal {
        set_window_pos_top(hwnd, pos, 0);
    } else {
        set_window_pos_top(hwnd, 0, pos);
    }
}
