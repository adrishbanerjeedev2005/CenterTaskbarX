use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Visual backdrop/style applied to a taskbar window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskbarStyle {
    /// Leave Windows default taskbar appearance untouched.
    Default = 0,
    /// Fully transparent taskbar background.
    Transparent = 1,
    /// Classic Windows 10 blur-behind accent.
    Blur = 2,
    /// Acrylic blur with configurable RGBA tint.
    Acrylic = 3,
    /// Transparent when idle, colored/acrylic when a window is maximized.
    TransparentGradient = 4,
    /// Solid or semi-transparent custom RGBA color.
    Opaque = 5,
    /// Rounded floating pill dock.
    FloatingPill = 6,
}

impl TaskbarStyle {
    pub fn from_i32(v: i32) -> Self {
        match v {
            1 => Self::Transparent,
            2 => Self::Blur,
            3 => Self::Acrylic,
            4 => Self::TransparentGradient,
            5 => Self::Opaque,
            6 | 7 => Self::FloatingPill,
            _ => Self::Default,
        }
    }
}

/// Complete runtime configuration for CenterTaskBarX.
/// Stored in `%APPDATA%\CenterTaskBarX\config.toml` when saved, with TaskbarX-compatible CLI flags.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    // --- Centering ---
    pub dont_center_taskbar: bool,
    pub center_primary_only: bool,
    pub center_secondary_only: bool,
    pub center_in_between: bool,
    pub primary_taskbar_offset: i32,
    pub secondary_taskbar_offset: i32,
    pub revert_zero_beyond_tray: bool,
    pub fix_toolbars_on_tray_change: bool,

    // --- Animations & Performance ---
    pub animation_style: String,
    pub animation_speed_ms: u32,
    pub loop_refresh_ms: u32,
    pub on_battery_animation_style: String,
    pub on_battery_loop_refresh_ms: u32,

    // --- Windows 11 Look & Styling ---
    pub primary_style: TaskbarStyle,
    pub secondary_style: TaskbarStyle,
    pub style_on_max: TaskbarStyle,
    pub default_style_on_win_max: bool,
    pub color_r: u8,
    pub color_g: u8,
    pub color_b: u8,
    pub color_a: u8,
    pub taskbar_rounding: i32,
    pub taskbar_segments: bool,
    pub floating_margin_px: i32,
    pub total_primary_opacity: u8,
    pub total_secondary_opacity: u8,

    // --- Element Visibility & Centering Extras ---
    pub hide_primary_start_button: bool,
    pub hide_secondary_start_button: bool,
    pub hide_primary_notify_wnd: bool,
    pub hide_secondary_notify_wnd: bool,
    pub sticky_start_button: bool,
    pub hide_search_button: bool,

    // --- Behavior, GUI & Tray ---
    pub dark_mode: bool,
    pub check_fullscreen_app: bool,
    pub show_tray_icon: bool,
    pub pause: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            dont_center_taskbar: false,
            center_primary_only: false,
            center_secondary_only: false,
            center_in_between: false,
            primary_taskbar_offset: 0,
            secondary_taskbar_offset: 0,
            revert_zero_beyond_tray: true,
            fix_toolbars_on_tray_change: true,

            animation_style: "cubiceaseinout".to_string(),
            animation_speed_ms: 300,
            loop_refresh_ms: 250,
            on_battery_animation_style: "linear".to_string(),
            on_battery_loop_refresh_ms: 500,

            primary_style: TaskbarStyle::Default,
            secondary_style: TaskbarStyle::Default,
            style_on_max: TaskbarStyle::Default,
            default_style_on_win_max: false,
            color_r: 32,
            color_g: 32,
            color_b: 32,
            color_a: 210,
            taskbar_rounding: 0,
            taskbar_segments: false,
            floating_margin_px: 0,
            total_primary_opacity: 255,
            total_secondary_opacity: 255,

            hide_primary_start_button: false,
            hide_secondary_start_button: false,
            hide_primary_notify_wnd: false,
            hide_secondary_notify_wnd: false,
            sticky_start_button: false,
            hide_search_button: false,

            dark_mode: true,
            check_fullscreen_app: true,
            show_tray_icon: true,
            pause: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CliAction {
    Run,
    StopExisting,
    ShowStartMenu,
    PrintHelp,
}

impl Config {
    /// Per-user AppData config path (`%APPDATA%\CenterTaskBarX\config.toml`) so the executable
    /// remains completely standalone in any directory.
    pub fn default_config_path() -> PathBuf {
        if let Some(appdata) = std::env::var_os("APPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(appdata)
                .join("CenterTaskBarX")
                .join("config.toml");
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA").filter(|v| !v.is_empty()) {
            return PathBuf::from(local)
                .join("CenterTaskBarX")
                .join("config.toml");
        }
        if let Some(home) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return PathBuf::from(home)
                .join(".config")
                .join("CenterTaskBarX")
                .join("config.toml");
        }
        PathBuf::from("config.toml")
    }

    /// Resolve `--config=<path>` / `-config=<path>` override or fall back to [`Self::default_config_path`].
    pub fn resolve_config_path<I: IntoIterator<Item = String>>(args: I) -> PathBuf {
        for arg in args.into_iter().skip(1) {
            if let Some((key, val)) = arg.split_once('=') {
                if key.trim_start_matches('-') == "config" && !val.trim().is_empty() {
                    return PathBuf::from(val.trim());
                }
            }
        }
        Self::default_config_path()
    }

    /// Load existing configuration or return built-in defaults without creating files beside the `.exe`.
    pub fn load_or_default(path: &Path) -> Self {
        if path.exists() {
            if let Ok(text) = fs::read_to_string(path) {
                if let Ok(cfg) = toml::from_str::<Config>(&text) {
                    return cfg;
                }
            }
        }
        Self::default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let content = toml::to_string_pretty(self).unwrap_or_default();
        fs::write(path, content)
    }

    /// Apply TaskbarX-compatible CLI flags (e.g. `-tbs=7 -color=32;32;32;210 -as=cubiceaseinout`).
    pub fn apply_cli_args<I: IntoIterator<Item = String>>(&mut self, args: I) -> CliAction {
        let mut action = CliAction::Run;

        for arg in args.into_iter().skip(1) {
            match arg.as_str() {
                "-stop" | "--stop" => return CliAction::StopExisting,
                "-showstartmenu" | "--show-start-menu" => return CliAction::ShowStartMenu,
                "-h" | "--help" | "/?" => return CliAction::PrintHelp,
                _ => {}
            }

            if let Some((key, val)) = arg.split_once('=') {
                let k = key.trim_start_matches('-');
                match k {
                    "tbs" => self.primary_style = parse_style(val, self.primary_style),
                    "stbs" => self.secondary_style = parse_style(val, self.secondary_style),
                    "tbsom" => self.style_on_max = parse_style(val, self.style_on_max),
                    "color" => {
                        let parts: Vec<u8> =
                            val.split(';').filter_map(|s| s.parse().ok()).collect();
                        if parts.len() >= 3 {
                            self.color_r = parts[0];
                            self.color_g = parts[1];
                            self.color_b = parts[2];
                            if parts.len() >= 4 {
                                self.color_a = parts[3];
                            }
                        }
                    }
                    "ptbo" => {
                        self.primary_taskbar_offset =
                            val.parse().unwrap_or(self.primary_taskbar_offset)
                    }
                    "stbo" => {
                        self.secondary_taskbar_offset =
                            val.parse().unwrap_or(self.secondary_taskbar_offset)
                    }
                    "cpo" => self.center_primary_only = parse_bool(val),
                    "cso" => self.center_secondary_only = parse_bool(val),
                    "cib" => self.center_in_between = parse_bool(val),
                    "dct" => self.dont_center_taskbar = parse_bool(val),
                    "as" => self.animation_style = val.to_lowercase(),
                    "asp" => {
                        self.animation_speed_ms = val.parse().unwrap_or(self.animation_speed_ms)
                    }
                    "lr" => self.loop_refresh_ms = val.parse().unwrap_or(self.loop_refresh_ms),
                    "obas" => self.on_battery_animation_style = val.to_lowercase(),
                    "oblr" => {
                        self.on_battery_loop_refresh_ms =
                            val.parse().unwrap_or(self.on_battery_loop_refresh_ms)
                    }
                    "ftotc" => self.fix_toolbars_on_tray_change = parse_bool(val),
                    "rzbt" => self.revert_zero_beyond_tray = parse_bool(val),
                    "dtbsowm" => self.default_style_on_win_max = parse_bool(val),
                    "cfsa" => self.check_fullscreen_app = parse_bool(val),
                    "hps" => self.hide_primary_start_button = parse_bool(val),
                    "hss" => self.hide_secondary_start_button = parse_bool(val),
                    "hpt" => self.hide_primary_notify_wnd = parse_bool(val),
                    "hst" => self.hide_secondary_notify_wnd = parse_bool(val),
                    "sti" => self.show_tray_icon = parse_bool(val),
                    "stsb" => self.sticky_start_button = parse_bool(val),
                    "tpop" => {
                        self.total_primary_opacity =
                            val.parse().unwrap_or(self.total_primary_opacity)
                    }
                    "tsop" => {
                        self.total_secondary_opacity =
                            val.parse().unwrap_or(self.total_secondary_opacity)
                    }
                    "tbr" => self.taskbar_rounding = val.parse().unwrap_or(self.taskbar_rounding),
                    "tbsg" => self.taskbar_segments = parse_bool(val),
                    _ => {}
                }
            } else if arg == "--pause" {
                self.pause = true;
            } else {
                // Keep action as Run
                action = CliAction::Run;
            }
        }

        action
    }
}

fn parse_bool(v: &str) -> bool {
    matches!(v.trim(), "1" | "true" | "True" | "TRUE")
}

fn parse_style(v: &str, fallback: TaskbarStyle) -> TaskbarStyle {
    if let Ok(n) = v.parse::<i32>() {
        return TaskbarStyle::from_i32(n);
    }
    match v.trim().to_lowercase().as_str() {
        "default" => TaskbarStyle::Default,
        "transparent" => TaskbarStyle::Transparent,
        "blur" => TaskbarStyle::Blur,
        "acrylic" => TaskbarStyle::Acrylic,
        "transparentgradient" | "transparent_gradient" => TaskbarStyle::TransparentGradient,
        "opaque" => TaskbarStyle::Opaque,
        "floating" | "floatingpill" | "floating_pill" => TaskbarStyle::FloatingPill,
        _ => fallback,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_flags_override_config() {
        let mut cfg = Config::default();
        let action = cfg.apply_cli_args(vec![
            "CenterTaskBarX.exe".into(),
            "-tbs=3".into(),
            "-stbs=6".into(),
            "-tbsom=5".into(),
            "-color=10;20;30;180".into(),
            "-ptbo=-12".into(),
            "-stbo=8".into(),
            "-cpo=1".into(),
            "-cso=0".into(),
            "-cib=1".into(),
            "-dct=0".into(),
            "-as=expoeaseout".into(),
            "-asp=450".into(),
            "-lr=120".into(),
            "-obas=linear".into(),
            "-oblr=600".into(),
            "-ftotc=0".into(),
            "-rzbt=0".into(),
            "-dtbsowm=0".into(),
            "-cfsa=0".into(),
            "-hps=1".into(),
            "-hss=1".into(),
            "-hpt=1".into(),
            "-hst=1".into(),
            "-sti=0".into(),
            "-stsb=1".into(),
            "-tpop=200".into(),
            "-tsop=180".into(),
            "-tbr=16".into(),
            "-tbsg=1".into(),
            "--pause".into(),
        ]);
        assert_eq!(action, CliAction::Run);
        assert_eq!(cfg.primary_style, TaskbarStyle::Acrylic);
        assert_eq!(cfg.secondary_style, TaskbarStyle::FloatingPill);
        assert_eq!(cfg.style_on_max, TaskbarStyle::Opaque);
        assert_eq!(
            (cfg.color_r, cfg.color_g, cfg.color_b, cfg.color_a),
            (10, 20, 30, 180)
        );
        assert_eq!(
            (cfg.primary_taskbar_offset, cfg.secondary_taskbar_offset),
            (-12, 8)
        );
        assert!(cfg.center_primary_only && !cfg.center_secondary_only);
        assert!(cfg.center_in_between && !cfg.dont_center_taskbar);
        assert_eq!(cfg.animation_style, "expoeaseout");
        assert_eq!((cfg.animation_speed_ms, cfg.loop_refresh_ms), (450, 120));
        assert_eq!(cfg.on_battery_animation_style, "linear");
        assert_eq!(cfg.on_battery_loop_refresh_ms, 600);
        assert!(!cfg.fix_toolbars_on_tray_change && !cfg.revert_zero_beyond_tray);
        assert!(!cfg.default_style_on_win_max && !cfg.check_fullscreen_app);
        assert!(cfg.hide_primary_start_button && cfg.hide_secondary_start_button);
        assert!(cfg.hide_primary_notify_wnd && cfg.hide_secondary_notify_wnd);
        assert!(!cfg.show_tray_icon && cfg.sticky_start_button);
        assert_eq!(
            (cfg.total_primary_opacity, cfg.total_secondary_opacity),
            (200, 180)
        );
        assert_eq!(cfg.taskbar_rounding, 16);
        assert!(cfg.taskbar_segments && cfg.pause);
    }

    #[test]
    fn toml_roundtrip_and_cli_actions() {
        let orig = Config::default();
        let serialized = toml::to_string_pretty(&orig).unwrap();
        let parsed: Config = toml::from_str(&serialized).unwrap();
        assert_eq!(parsed.primary_style, orig.primary_style);
        assert_eq!(parsed.taskbar_rounding, orig.taskbar_rounding);
        assert_eq!(parsed.dark_mode, orig.dark_mode);

        let mut c = Config::default();
        assert_eq!(
            c.apply_cli_args(["app".into(), "-stop".into()]),
            CliAction::StopExisting
        );
        assert_eq!(
            c.apply_cli_args(["app".into(), "-showstartmenu".into()]),
            CliAction::ShowStartMenu
        );
        assert_eq!(
            c.apply_cli_args(["app".into(), "--help".into()]),
            CliAction::PrintHelp
        );

        let def_path = Config::default_config_path();
        assert!(def_path.ends_with(Path::new("CenterTaskBarX").join("config.toml")));
        let custom = Config::resolve_config_path(["app".into(), "--config=custom/my.toml".into()]);
        assert_eq!(custom, PathBuf::from("custom/my.toml"));
    }
}
