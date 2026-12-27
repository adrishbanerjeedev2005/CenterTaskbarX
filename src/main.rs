#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod centerer;
mod config;
mod dcomp_egui;
mod easings;
mod liquid_ui;
mod msaa;
mod styler;
mod tray;
mod win32;

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::WindowsAndMessaging::{
    DefWindowProcW, DispatchMessageW, GetMessageW, KillTimer, PostMessageW, PostQuitMessage,
    SetTimer, TranslateMessage, EVENT_OBJECT_CREATE, EVENT_OBJECT_DESTROY,
    EVENT_OBJECT_LOCATIONCHANGE, EVENT_OBJECT_REORDER, EVENT_SYSTEM_FOREGROUND,
    EVENT_SYSTEM_MINIMIZEEND, EVENT_SYSTEM_MINIMIZESTART, MSG, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_CLOSE, WM_COMMAND, WM_DESTROY, WM_DISPLAYCHANGE, WM_LBUTTONDBLCLK,
    WM_RBUTTONUP, WM_SETTINGCHANGE, WM_TIMER,
};

use centerer::TaskbarCenterer;
use config::{CliAction, Config};
use liquid_ui::{launch_liquid_gui, WM_GUI_APPLY, WM_GUI_EXIT, WM_GUI_SAVE};
use styler::TaskbarStyler;
use tray::{
    TrayHost, CMD_EXIT, CMD_PAUSE, CMD_RELOAD, CMD_SETTINGS, WM_TASKBAR_EVENT, WM_TRAY_CALLBACK,
};
use win32::{
    discover_taskbars, enable_per_monitor_dpi, get_window_pid, is_fullscreen_app_active,
    is_on_battery, is_window_valid, show_start_menu, stop_existing_instance, TaskbarInfo,
};

const TIMER_TICK_ID: usize = 1;

struct AppState {
    cfg: Config,
    config_path: PathBuf,
    centerer: TaskbarCenterer,
    styler: TaskbarStyler,
    taskbars: Vec<TaskbarInfo>,
    tray_hwnd: HWND,
    current_timer_ms: u32,
    shared_gui_cfg: Arc<Mutex<Option<Config>>>,
    gui_open: Arc<AtomicBool>,
    ticks_since_discover: u32,
    explorer_hook: HWINEVENTHOOK,
    explorer_pid: u32,
}

static TRAY_HWND_RAW: AtomicIsize = AtomicIsize::new(0);
static LAST_EVENT_MS: AtomicU64 = AtomicU64::new(0);
static EVENT_PENDING: AtomicBool = AtomicBool::new(false);
static MONOTONIC_EPOCH: OnceLock<Instant> = OnceLock::new();

fn monotonic_ms() -> u64 {
    MONOTONIC_EPOCH
        .get_or_init(Instant::now)
        .elapsed()
        .as_millis() as u64
}

fn sync_explorer_hook(taskbars: &[TaskbarInfo], hook: &mut HWINEVENTHOOK, hook_pid: &mut u32) {
    let target_pid = taskbars
        .first()
        .and_then(|t| get_window_pid(t.hwnd))
        .unwrap_or(0);
    if target_pid == *hook_pid && !hook.is_invalid() {
        return;
    }
    unsafe {
        if !hook.is_invalid() {
            let _ = UnhookWinEvent(*hook);
            *hook = HWINEVENTHOOK::default();
        }
        *hook_pid = target_pid;
        if target_pid != 0 {
            *hook = SetWinEventHook(
                EVENT_OBJECT_CREATE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(win_event_proc),
                target_pid,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            );
        }
    }
}

thread_local! {
    static APP: RefCell<Option<AppState>> = const { RefCell::new(None) };
}

fn main() {
    enable_per_monitor_dpi();
    msaa::init_com();

    let config_path = Config::resolve_config_path(std::env::args());
    let mut cfg = Config::load_or_default(&config_path);
    match cfg.apply_cli_args(std::env::args()) {
        CliAction::StopExisting => {
            stop_existing_instance();
            return;
        }
        CliAction::ShowStartMenu => {
            show_start_menu();
            return;
        }
        CliAction::PrintHelp => {
            print_help();
            return;
        }
        CliAction::Run => {}
    }

    let taskbars = discover_taskbars();
    let styler = TaskbarStyler::new();
    let mut centerer = TaskbarCenterer::new();

    if !cfg.pause {
        styler.apply(&taskbars, &cfg);
        let _ = centerer.tick(&taskbars, &cfg);
    }

    let silent = std::env::args().any(|a| a == "-silent" || a == "--silent");
    let tray = TrayHost::create(cfg.show_tray_icon, wnd_proc).expect("Failed to create tray host");
    TRAY_HWND_RAW.store(tray.hwnd.0 as isize, Ordering::Relaxed);
    let initial_interval = desired_idle_interval(&cfg);
    let initial_cfg_for_gui = cfg.clone();
    let shared_gui_cfg = Arc::new(Mutex::new(None));
    let gui_open = Arc::new(AtomicBool::new(false));

    let mut explorer_hook = HWINEVENTHOOK::default();
    let mut explorer_pid = 0u32;
    sync_explorer_hook(&taskbars, &mut explorer_hook, &mut explorer_pid);

    APP.with(|cell| {
        *cell.borrow_mut() = Some(AppState {
            cfg,
            config_path,
            centerer,
            styler,
            taskbars,
            tray_hwnd: tray.hwnd,
            current_timer_ms: initial_interval,
            shared_gui_cfg: shared_gui_cfg.clone(),
            gui_open: gui_open.clone(),
            ticks_since_discover: 0,
            explorer_hook,
            explorer_pid,
        });
    });

    if !silent {
        launch_liquid_gui(tray.hwnd, initial_cfg_for_gui, shared_gui_cfg, gui_open);
    }

    unsafe {
        let _ = SetTimer(tray.hwnd, TIMER_TICK_ID, initial_interval, None);
    }

    // Lightweight global hooks for foreground/minimize state changes (Explorer UI events are scoped to explorer_pid).
    let hook_fg = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_FOREGROUND,
            EVENT_SYSTEM_FOREGROUND,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };
    let hook_min = unsafe {
        SetWinEventHook(
            EVENT_SYSTEM_MINIMIZESTART,
            EVENT_SYSTEM_MINIMIZEEND,
            None,
            Some(win_event_proc),
            0,
            0,
            WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
        )
    };

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        APP.with(|cell| {
            if let Some(state) = cell.borrow_mut().as_mut() {
                if !state.explorer_hook.is_invalid() {
                    let _ = UnhookWinEvent(state.explorer_hook);
                    state.explorer_hook = HWINEVENTHOOK::default();
                }
            }
        });
        if !hook_fg.is_invalid() {
            let _ = UnhookWinEvent(hook_fg);
        }
        if !hook_min.is_invalid() {
            let _ = UnhookWinEvent(hook_min);
        }
    }
}

fn desired_idle_interval(cfg: &Config) -> u32 {
    if is_on_battery() {
        cfg.on_battery_loop_refresh_ms.max(100)
    } else {
        cfg.loop_refresh_ms.max(50)
    }
}

fn run_tick(rediscover: bool) {
    APP.with(|cell| {
        let Ok(mut borrow) = cell.try_borrow_mut() else {
            return;
        };
        let Some(state) = borrow.as_mut() else {
            return;
        };

        state.ticks_since_discover = state.ticks_since_discover.saturating_add(1);
        let stale_handles = state.taskbars.iter().any(|tb| {
            !is_window_valid(tb.hwnd) || tb.task_list_hwnd.is_some_and(|l| !is_window_valid(l))
        });
        if rediscover
            || stale_handles
            || state.taskbars.is_empty()
            || state.ticks_since_discover >= 8
        {
            state.taskbars = discover_taskbars();
            state.ticks_since_discover = 0;
            sync_explorer_hook(
                &state.taskbars,
                &mut state.explorer_hook,
                &mut state.explorer_pid,
            );
        }

        if state.cfg.pause {
            return;
        }

        if state.cfg.check_fullscreen_app && is_fullscreen_app_active() {
            return;
        }

        state.styler.apply(&state.taskbars, &state.cfg);
        let animating = state.centerer.tick(&state.taskbars, &state.cfg);

        let next_ms = if animating {
            16 // ~60 FPS while easing
        } else {
            desired_idle_interval(&state.cfg)
        };

        if next_ms != state.current_timer_ms {
            state.current_timer_ms = next_ms;
            unsafe {
                let _ = SetTimer(state.tray_hwnd, TIMER_TICK_ID, next_ms, None);
            }
        }
    });
}

fn cleanup_and_restore() {
    APP.with(|cell| {
        let mut borrow = cell.borrow_mut();
        if let Some(state) = borrow.as_mut() {
            let taskbars = discover_taskbars();
            state.centerer.revert_all(&taskbars);
            state.styler.reset_all(&taskbars);
        }
    });
}

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    _hwnd: HWND,
    _id_object: i32,
    _id_child: i32,
    _id_event_thread: u32,
    _dwms_event_time: u32,
) {
    if matches!(
        event,
        EVENT_OBJECT_CREATE
            | EVENT_OBJECT_DESTROY
            | EVENT_OBJECT_REORDER
            | EVENT_OBJECT_LOCATIONCHANGE
            | EVENT_SYSTEM_FOREGROUND
            | EVENT_SYSTEM_MINIMIZESTART
            | EVENT_SYSTEM_MINIMIZEEND
    ) {
        let raw = TRAY_HWND_RAW.load(Ordering::Relaxed);
        if raw == 0 {
            return;
        }
        let now = monotonic_ms();
        let prev = LAST_EVENT_MS.load(Ordering::Relaxed);
        let is_noisy_obj = matches!(
            event,
            EVENT_OBJECT_CREATE
                | EVENT_OBJECT_DESTROY
                | EVENT_OBJECT_REORDER
                | EVENT_OBJECT_LOCATIONCHANGE
        );
        if is_noisy_obj && now.saturating_sub(prev) < 25 {
            return;
        }
        if EVENT_PENDING.swap(true, Ordering::AcqRel) {
            return;
        }
        LAST_EVENT_MS.store(now, Ordering::Relaxed);
        let hwnd = HWND(raw as *mut _);
        if PostMessageW(hwnd, WM_TASKBAR_EVENT, WPARAM(0), LPARAM(0)).is_err() {
            EVENT_PENDING.store(false, Ordering::Release);
        }
    }
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TIMER if wparam.0 == TIMER_TICK_ID => {
            run_tick(false);
            LRESULT(0)
        }
        WM_TASKBAR_EVENT => {
            EVENT_PENDING.store(false, Ordering::Release);
            run_tick(false);
            LRESULT(0)
        }
        WM_DISPLAYCHANGE | WM_SETTINGCHANGE | 0x0219 /* WM_DEVICECHANGE */ | 0x02E0 /* WM_DPICHANGED */ => {
            run_tick(true);
            LRESULT(0)
        }
        WM_TRAY_CALLBACK => {
            let ev = lparam.0 as u32;
            if ev == WM_RBUTTONUP {
                let paused = APP.with(|c| c.borrow().as_ref().map(|s| s.cfg.pause).unwrap_or(false));
                tray::show_context_menu(hwnd, paused);
            } else if ev == WM_LBUTTONDBLCLK {
                APP.with(|c| {
                    if let Some(s) = c.borrow().as_ref() {
                        launch_liquid_gui(
                            hwnd,
                            s.cfg.clone(),
                            s.shared_gui_cfg.clone(),
                            s.gui_open.clone(),
                        );
                    }
                });
            }
            LRESULT(0)
        }
        WM_GUI_APPLY | WM_GUI_SAVE => {
            APP.with(|cell| {
                if let Some(state) = cell.borrow_mut().as_mut() {
                    let pending = state.shared_gui_cfg.lock().ok().and_then(|mut g| g.take());
                    if let Some(new_cfg) = pending {
                        state.cfg = new_cfg;
                        tray::set_tray_icon_visible(hwnd, state.cfg.show_tray_icon);
                        let _ = state.cfg.save(&state.config_path);
                        state.taskbars = discover_taskbars();
                        if state.cfg.pause {
                            state.centerer.revert_all(&state.taskbars);
                            state.styler.reset_all(&state.taskbars);
                        } else {
                            state.styler.apply(&state.taskbars, &state.cfg);
                            if state.centerer.tick(&state.taskbars, &state.cfg) {
                                state.current_timer_ms = 16;
                                let _ = SetTimer(state.tray_hwnd, TIMER_TICK_ID, 16, None);
                            }
                        }
                    }
                }
            });
            LRESULT(0)
        }
        WM_GUI_EXIT => {
            cleanup_and_restore();
            let _ = KillTimer(hwnd, TIMER_TICK_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                CMD_SETTINGS => {
                    APP.with(|c| {
                        if let Some(s) = c.borrow().as_ref() {
                            launch_liquid_gui(
                                hwnd,
                                s.cfg.clone(),
                                s.shared_gui_cfg.clone(),
                                s.gui_open.clone(),
                            );
                        }
                    });
                }
                CMD_PAUSE => {
                    APP.with(|cell| {
                        if let Some(state) = cell.borrow_mut().as_mut() {
                            state.cfg.pause = !state.cfg.pause;
                            if state.cfg.pause {
                                state.centerer.revert_all(&state.taskbars);
                                state.styler.reset_all(&state.taskbars);
                            } else {
                                state.styler.apply(&state.taskbars, &state.cfg);
                                let _ = state.centerer.tick(&state.taskbars, &state.cfg);
                            }
                        }
                    });
                }
                CMD_RELOAD => {
                    APP.with(|cell| {
                        if let Some(state) = cell.borrow_mut().as_mut() {
                            state.cfg = Config::load_or_default(&state.config_path);
                            state.taskbars = discover_taskbars();
                            if !state.cfg.pause {
                                state.styler.apply(&state.taskbars, &state.cfg);
                                let _ = state.centerer.tick(&state.taskbars, &state.cfg);
                            }
                        }
                    });
                }
                CMD_EXIT => {
                    cleanup_and_restore();
                    let _ = KillTimer(hwnd, TIMER_TICK_ID);
                    PostQuitMessage(0);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE | WM_DESTROY => {
            cleanup_and_restore();
            let _ = KillTimer(hwnd, TIMER_TICK_ID);
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn print_help() {
    println!(
        "CenterTaskBarX v{}\n\
         Usage: CenterTaskBarX.exe [options]\n\
         \n\
         Options (TaskbarX-compatible):\n\
           -tbs=<0..6>          Primary style (0=Default, 1=Transparent, 2=Blur, 3=Acrylic, 4=Gradient, 5=Opaque, 6=FloatingPill)\n\
           -stbs=<0..6>         Secondary monitor taskbar style\n\
           -color=R;G;B;A       Taskbar tint RGBA (e.g. 32;32;32;210)\n\
           -as=<easing>         Animation easing (cubiceaseinout, expoeaseout, linear, none, ...)\n\
           -asp=<ms>            Animation duration in ms (default 300)\n\
           -tbr=<px>            Corner rounding radius in px (default 0)\n\
           -tbsg=<0|1>          Segmented floating pills (Start / Apps / Tray)\n\
           -cib=<0|1>           Center between Start and Tray\n\
           -stsb=<0|1>          Sticky Start button next to centered icons\n\
           -config=<path>       Override config path (default: %APPDATA%\\CenterTaskBarX\\config.toml)\n\
           -silent              Start background tray service without opening Settings UI\n\
           -stop                Stop running CenterTaskBarX instance\n\
           -showstartmenu       Toggle Start menu",
        env!("CARGO_PKG_VERSION")
    );
}
