use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use egui::{
    Align, Align2, Color32, Context, FontFamily, FontId, Id, Key, LayerId, Order, Painter, Pos2,
    Rect, RichText, Sense, Stroke, Ui, UiBuilder, Vec2,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;

use crate::config::{Config, TaskbarStyle};
use crate::dcomp_egui::{run_liquid_window, WindowActions};
use crate::easings::resolve_easing;
use crate::win32::{is_autostart_enabled, set_autostart_enabled};

pub const WM_GUI_APPLY: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 10;
pub const WM_GUI_SAVE: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 11;
pub const WM_GUI_EXIT: u32 = windows::Win32::UI::WindowsAndMessaging::WM_APP + 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TabSection {
    Taskbar,
    Motion,
    System,
}

#[derive(Clone, Copy)]
struct TintPreset {
    r: u8,
    g: u8,
    b: u8,
}

const SF_PRO_REGULAR: &[u8] = include_bytes!("../assets/fonts/SF-Pro-Text-Regular.otf");
const SF_PRO_MEDIUM: &[u8] = include_bytes!("../assets/fonts/SF-Pro-Text-Medium.otf");
const SF_PRO_SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/SF-Pro-Display-Semibold.otf");

const TINT_PRESETS: [TintPreset; 5] = [
    TintPreset {
        r: 32,
        g: 32,
        b: 32,
    },
    TintPreset {
        r: 10,
        g: 10,
        b: 12,
    },
    TintPreset {
        r: 28,
        g: 36,
        b: 50,
    },
    TintPreset {
        r: 24,
        g: 48,
        b: 84,
    },
    TintPreset {
        r: 235,
        g: 237,
        b: 242,
    },
];

const EASING_NAMES: [&str; 12] = [
    "cubiceaseinout",
    "cubiceaseout",
    "expoeaseout",
    "expoeaseinout",
    "quadeaseinout",
    "sineeaseinout",
    "circeaseout",
    "backeaseout",
    "bounceeaseout",
    "elasticeaseout",
    "linear",
    "none",
];

#[derive(Default, Clone)]
struct ToggleSpring {
    pos: f32,
    vel: f32,
    squash: f32,
    squash_vel: f32,
    hover: f32,
    last_target: Option<bool>,
}

#[derive(Default, Clone)]
struct PillGlide {
    x: f32,
    vel: f32,
    initialized: bool,
}

#[derive(Default, Clone)]
struct ButtonAnim {
    press: f32,
    hover: f32,
    progress: f32,
    busy: bool,
    done_timer: f32,
    pop: f32,
    pop_vel: f32,
    check_draw: f32,
}

#[derive(Default, Clone)]
struct HoldAnim {
    hold: f32,
    hover: f32,
    press: f32,
    done_timer: f32,
    pop: f32,
    pop_vel: f32,
    check_draw: f32,
}

#[derive(Default, Clone)]
struct SwatchAnim {
    hover: f32,
    press: f32,
    ring_scale: f32,
    ring_vel: f32,
    last_sel: bool,
}

#[derive(Default, Clone)]
struct SliderAnim {
    hover: f32,
    active: f32,
    visual_t: f32,
    initialized: bool,
}

#[derive(Clone)]
struct OriginMenuState {
    id: Id,
    origin: Rect,
    open_anim: f32,
    closing: bool,
    hover_y: f32,
    hover_init: bool,
    items: Vec<String>,
    selected_idx: usize,
}

struct Palette {
    is_dark: bool,
    page_top: Color32,
    page_bot: Color32,
    page: Color32,
    card: Color32,
    card_border: Color32,
    card_rim: Color32,
    track: Color32,
    pill_active: Color32,
    pill_rim: Color32,
    raised_hover: Color32,
    divider: Color32,
    window_border: Color32,
    win_alpha: f32,
    top_rim_glow: f32,
    text_primary: Color32,
    text_secondary: Color32,
    text_muted: Color32,
    accent: Color32,
    accent_hover: Color32,
    primary_cta: Color32,
    primary_cta_hover: Color32,
    on_primary_cta: Color32,
    positive: Color32,
    negative: Color32,
    negative_soft: Color32,
    track_off: Color32,
    knob: Color32,
    shadow_subtle: Color32,
}

fn lerp_u8(a: u8, b: u8, t: f32) -> u8 {
    (a as f32 + (b as f32 - a as f32) * t)
        .round()
        .clamp(0.0, 255.0) as u8
}

fn lerp_c(light: Color32, dark: Color32, t: f32) -> Color32 {
    Color32::from_rgba_premultiplied(
        lerp_u8(light.r(), dark.r(), t),
        lerp_u8(light.g(), dark.g(), t),
        lerp_u8(light.b(), dark.b(), t),
        lerp_u8(light.a(), dark.a(), t),
    )
}

impl Palette {
    /// Quiet frosted Light & Dark glass surfaces with soft vertical ambient depth.
    fn from_blend(t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            is_dark: t >= 0.5,
            page_top: lerp_c(
                Color32::from_rgb(248, 249, 252),
                Color32::from_rgb(22, 22, 26),
                t,
            ),
            page_bot: lerp_c(
                Color32::from_rgb(238, 240, 246),
                Color32::from_rgb(11, 11, 13),
                t,
            ),
            page: lerp_c(
                Color32::from_rgb(244, 245, 249),
                Color32::from_rgb(16, 16, 19),
                t,
            ),
            card: lerp_c(
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(26, 26, 31),
                t,
            ),
            card_border: lerp_c(
                Color32::from_rgb(224, 226, 234),
                Color32::from_rgb(44, 44, 52),
                t,
            ),
            card_rim: lerp_c(
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(62, 62, 74),
                t,
            ),
            track: lerp_c(
                Color32::from_rgb(229, 231, 238),
                Color32::from_rgb(33, 33, 40),
                t,
            ),
            pill_active: lerp_c(
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(48, 48, 57),
                t,
            ),
            pill_rim: lerp_c(
                Color32::from_rgb(255, 255, 255),
                Color32::from_rgb(76, 76, 88),
                t,
            ),
            raised_hover: lerp_c(
                Color32::from_rgb(220, 222, 232),
                Color32::from_rgb(50, 50, 60),
                t,
            ),
            divider: lerp_c(
                Color32::from_rgba_unmultiplied(0, 0, 0, 15),
                Color32::from_rgba_unmultiplied(255, 255, 255, 13),
                t,
            ),
            window_border: lerp_c(
                Color32::from_rgba_unmultiplied(0, 0, 0, 28),
                Color32::from_rgba_unmultiplied(255, 255, 255, 26),
                t,
            ),
            win_alpha: 0.84 + 0.01 * t,
            top_rim_glow: 0.16 - 0.08 * t,
            text_primary: lerp_c(
                Color32::from_rgb(17, 17, 19),
                Color32::from_rgb(240, 240, 244),
                t,
            ),
            text_secondary: lerp_c(
                Color32::from_rgb(82, 82, 91),
                Color32::from_rgb(164, 164, 174),
                t,
            ),
            text_muted: lerp_c(
                Color32::from_rgb(113, 113, 122),
                Color32::from_rgb(128, 128, 138),
                t,
            ),
            accent: lerp_c(
                Color32::from_rgb(37, 99, 235),
                Color32::from_rgb(59, 130, 246),
                t,
            ),
            accent_hover: lerp_c(
                Color32::from_rgb(29, 78, 216),
                Color32::from_rgb(96, 165, 250),
                t,
            ),
            primary_cta: lerp_c(
                Color32::from_rgb(17, 17, 19),
                Color32::from_rgb(240, 240, 244),
                t,
            ),
            primary_cta_hover: lerp_c(
                Color32::from_rgb(44, 44, 50),
                Color32::from_rgb(255, 255, 255),
                t,
            ),
            on_primary_cta: lerp_c(Color32::WHITE, Color32::from_rgb(15, 15, 18), t),
            positive: lerp_c(
                Color32::from_rgb(22, 163, 74),
                Color32::from_rgb(52, 211, 153),
                t,
            ),
            negative: lerp_c(
                Color32::from_rgb(220, 38, 38),
                Color32::from_rgb(248, 113, 113),
                t,
            ),
            negative_soft: lerp_c(
                Color32::from_rgba_unmultiplied(220, 38, 38, 20),
                Color32::from_rgba_unmultiplied(239, 68, 68, 26),
                t,
            ),
            track_off: lerp_c(
                Color32::from_rgb(212, 212, 220),
                Color32::from_rgb(52, 52, 60),
                t,
            ),
            knob: Color32::WHITE,
            shadow_subtle: lerp_c(
                Color32::from_rgba_unmultiplied(0, 0, 0, 16),
                Color32::from_rgba_unmultiplied(0, 0, 0, 90),
                t,
            ),
        }
    }
}

struct UiState {
    cfg: Config,
    host_hwnd: HWND,
    tab: TabSection,
    tab_anim: f32,
    tab_dir: f32,
    pills: HashMap<&'static str, PillGlide>,
    toggles: HashMap<&'static str, ToggleSpring>,
    buttons: HashMap<&'static str, ButtonAnim>,
    seg_press: HashMap<(&'static str, usize), f32>,
    seg_hover: HashMap<(&'static str, usize), f32>,
    swatches: HashMap<usize, SwatchAnim>,
    holds: HashMap<&'static str, HoldAnim>,
    sliders: HashMap<&'static str, SliderAnim>,
    origin_menu: Option<OriginMenuState>,
    theme_t: f32,
    theme_spin: f32,
    theme_spin_vel: f32,
    chevron_open: f32,
    autostart: bool,
    needs_repaint: bool,
}

fn semibold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("semibold".into()))
}

fn medium_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("medium".into()))
}

fn regular_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

fn rounded_rect_points(rect: Rect, radius: f32, segs_per_corner: usize) -> Vec<Pos2> {
    let r = radius
        .min(rect.width() * 0.5)
        .min(rect.height() * 0.5)
        .max(0.0);
    if r <= 0.1 {
        return vec![
            rect.left_top(),
            rect.right_top(),
            rect.right_bottom(),
            rect.left_bottom(),
        ];
    }
    let mut pts = Vec::with_capacity((segs_per_corner + 1) * 4);
    let corners = [
        (
            Pos2::new(rect.max.x - r, rect.min.y + r),
            -std::f32::consts::FRAC_PI_2,
            0.0,
        ),
        (
            Pos2::new(rect.max.x - r, rect.max.y - r),
            0.0,
            std::f32::consts::FRAC_PI_2,
        ),
        (
            Pos2::new(rect.min.x + r, rect.max.y - r),
            std::f32::consts::FRAC_PI_2,
            std::f32::consts::PI,
        ),
        (
            Pos2::new(rect.min.x + r, rect.min.y + r),
            std::f32::consts::PI,
            std::f32::consts::PI * 1.5,
        ),
    ];
    for (center, a0, a1) in corners {
        for s in 0..=segs_per_corner {
            let t = s as f32 / segs_per_corner as f32;
            let ang = a0 + (a1 - a0) * t;
            pts.push(Pos2::new(
                center.x + r * ang.cos(),
                center.y + r * ang.sin(),
            ));
        }
    }
    pts
}

fn smooth_rounded_shape(rect: Rect, radius: f32, fill: Color32) -> egui::Shape {
    egui::Shape::Path(egui::epaint::PathShape::convex_polygon(
        rounded_rect_points(rect, radius, 24),
        fill,
        Stroke::NONE,
    ))
}

fn paint_smooth_rect(p: &Painter, rect: Rect, radius: f32, fill: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    p.add(smooth_rounded_shape(rect, radius, fill));
}

fn paint_tilted_smooth_rect(p: &Painter, rect: Rect, radius: f32, skew_x: f32, fill: Color32) {
    if rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let mut pts = rounded_rect_points(rect, radius, 24);
    let cy = rect.center().y;
    let half_h = (rect.height() * 0.5).max(1.0);
    for pt in &mut pts {
        // Lean top forward & bottom back smoothly into glide velocity
        pt.x += ((cy - pt.y) / half_h) * skew_x;
    }
    p.add(egui::Shape::Path(egui::epaint::PathShape::convex_polygon(
        pts,
        fill,
        Stroke::NONE,
    )));
}

fn paint_smooth_circle(p: &Painter, center: Pos2, radius: f32, fill: Color32) {
    if radius <= 0.0 {
        return;
    }
    let segs = 56;
    let mut pts = Vec::with_capacity(segs);
    for i in 0..segs {
        let ang = (i as f32 / segs as f32) * std::f32::consts::TAU;
        pts.push(Pos2::new(
            center.x + radius * ang.cos(),
            center.y + radius * ang.sin(),
        ));
    }
    p.add(egui::epaint::PathShape::convex_polygon(
        pts,
        fill,
        Stroke::NONE,
    ));
}

fn paint_smooth_ring(
    p: &Painter,
    center: Pos2,
    outer_r: f32,
    thickness: f32,
    ring_col: Color32,
    bg_col: Color32,
) {
    paint_smooth_circle(p, center, outer_r, ring_col);
    paint_smooth_circle(p, center, (outer_r - thickness).max(0.0), bg_col);
}

#[inline]
fn ease_approach(current: &mut f32, target: f32, speed: f32, dt: f32, needs_repaint: &mut bool) {
    let diff = target - *current;
    if diff.abs() < 0.0012 {
        *current = target;
    } else {
        *current += diff * (1.0 - (-speed * dt).exp());
        *needs_repaint = true;
    }
}

#[inline]
fn spring_step(
    pos: &mut f32,
    vel: &mut f32,
    target: f32,
    stiffness: f32,
    damping: f32,
    dt: f32,
    needs_repaint: &mut bool,
) {
    let force = (target - *pos) * stiffness;
    *vel = (*vel + force * dt) * (-damping * dt).exp();
    *pos += *vel * dt;
    if (target - *pos).abs() < 0.0015 && vel.abs() < 0.005 {
        *pos = target;
        *vel = 0.0;
    } else {
        *needs_repaint = true;
    }
}

pub fn launch_liquid_gui(
    host_hwnd: HWND,
    initial_cfg: Config,
    shared_cfg: Arc<Mutex<Option<Config>>>,
    is_open: Arc<std::sync::atomic::AtomicBool>,
) {
    if is_open.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }

    let host_hwnd_raw = host_hwnd.0 as isize;
    std::thread::spawn(move || {
        let host_hwnd = HWND(host_hwnd_raw as *mut _);
        let autostart = is_autostart_enabled();
        let start_dark = if initial_cfg.dark_mode { 1.0 } else { 0.0 };

        let mut st = UiState {
            cfg: initial_cfg,
            host_hwnd,
            tab: TabSection::Taskbar,
            tab_anim: 1.0,
            tab_dir: 1.0,
            pills: HashMap::new(),
            toggles: HashMap::new(),
            buttons: HashMap::new(),
            seg_press: HashMap::new(),
            seg_hover: HashMap::new(),
            swatches: HashMap::new(),
            holds: HashMap::new(),
            sliders: HashMap::new(),
            origin_menu: None,
            theme_t: start_dark,
            theme_spin: 0.0,
            theme_spin_vel: 0.0,
            chevron_open: 0.0,
            autostart,
            needs_repaint: true,
        };

        let initial_dark = st.cfg.dark_mode;
        let _ = run_liquid_window(
            "CenterTaskBarX",
            540,
            624,
            |ctx| setup_fonts_and_style(ctx, initial_dark),
            |ctx, actions, dt| render_window(ctx, actions, &mut st, &shared_cfg, dt),
        );

        is_open.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

fn setup_fonts_and_style(ctx: &Context, dark: bool) {
    let mut fonts = egui::FontDefinitions::default();

    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\segoeui.ttf") {
        fonts
            .font_data
            .insert("segoe_ui".to_owned(), egui::FontData::from_owned(bytes));
        if let Some(vec) = fonts.families.get_mut(&FontFamily::Proportional) {
            vec.insert(0, "segoe_ui".to_owned());
        }
    }

    // Authentic Apple SF Pro (iPhone) font stack baked into the binary with Windows fallback.
    fonts.font_data.insert(
        "sf_regular".to_owned(),
        egui::FontData::from_static(SF_PRO_REGULAR),
    );
    fonts.font_data.insert(
        "sf_medium".to_owned(),
        egui::FontData::from_static(SF_PRO_MEDIUM),
    );
    fonts.font_data.insert(
        "sf_semibold".to_owned(),
        egui::FontData::from_static(SF_PRO_SEMIBOLD),
    );

    if let Some(vec) = fonts.families.get_mut(&FontFamily::Proportional) {
        vec.insert(0, "sf_regular".to_owned());
    }

    let base_prop = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();

    let mut med_chain = vec!["sf_medium".to_owned()];
    med_chain.extend(base_prop.iter().cloned());
    fonts
        .families
        .insert(FontFamily::Name("medium".into()), med_chain);

    let mut sb_chain = vec!["sf_semibold".to_owned(), "sf_medium".to_owned()];
    if let Ok(bytes) = std::fs::read(r"C:\Windows\Fonts\seguisb.ttf") {
        fonts
            .font_data
            .insert("segoe_sb".to_owned(), egui::FontData::from_owned(bytes));
        sb_chain.push("segoe_sb".to_owned());
    }
    sb_chain.extend(base_prop);
    fonts
        .families
        .insert(FontFamily::Name("semibold".into()), sb_chain);

    ctx.set_fonts(fonts);

    let mut style = (*ctx.style()).clone();
    style.spacing.window_margin = egui::Margin::same(0.0);
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.visuals.dark_mode = dark;
    ctx.set_style(style);
}

fn render_window(
    ctx: &Context,
    actions: &WindowActions,
    st: &mut UiState,
    shared_cfg: &Arc<Mutex<Option<Config>>>,
    dt: f32,
) -> bool {
    let mut keep_running = true;
    st.needs_repaint = false;

    let target_theme = if st.cfg.dark_mode { 1.0 } else { 0.0 };
    ease_approach(
        &mut st.theme_t,
        target_theme,
        16.0,
        dt,
        &mut st.needs_repaint,
    );
    if st.tab_anim < 1.0 {
        st.tab_anim = (st.tab_anim + dt / 0.16).min(1.0);
        st.needs_repaint = true;
    }

    let pal = Palette::from_blend(st.theme_t);
    actions.set_window_chrome(16.0, pal.window_border, pal.win_alpha, pal.top_rim_glow);

    let screen = ctx.screen_rect();
    // Soft ambient glass gradient backdrop; outer corners & rim rendered analytically in GPU Pass 2.
    let bg_painter = ctx.layer_painter(LayerId::background());
    let bg_rect = screen.expand(2.0);
    let mut bg_mesh = egui::Mesh::default();
    bg_mesh.colored_vertex(bg_rect.left_top(), pal.page_top);
    bg_mesh.colored_vertex(bg_rect.right_top(), pal.page_top);
    bg_mesh.colored_vertex(bg_rect.right_bottom(), pal.page_bot);
    bg_mesh.colored_vertex(bg_rect.left_bottom(), pal.page_bot);
    bg_mesh.add_triangle(0, 1, 2);
    bg_mesh.add_triangle(0, 2, 3);
    bg_painter.add(egui::Shape::mesh(bg_mesh));

    egui::CentralPanel::default()
        .frame(egui::Frame::none())
        .show(ctx, |ui| {
            let full = ui.available_rect_before_wrap();
            let header_h = 48.0;
            let pad_x = 18.0;

            let prev_cfg_str = toml::to_string(&st.cfg).unwrap_or_default();

            // --- Integrated Header ---
            let header_rect = Rect::from_min_size(full.min, Vec2::new(full.width(), header_h));
            let right_w = 224.0;
            let drag_rect = Rect::from_min_max(
                Pos2::new(header_rect.min.x + pad_x, header_rect.min.y + 4.0),
                Pos2::new(
                    (header_rect.max.x - right_w - 8.0).max(header_rect.min.x + 140.0),
                    header_rect.max.y - 4.0,
                ),
            );
            let drag_resp = ui.interact(
                drag_rect,
                Id::new("header_drag_zone"),
                Sense::click_and_drag(),
            );
            draw_app_mark(
                ui.painter(),
                Pos2::new(drag_rect.min.x, drag_rect.center().y - 9.0),
                &pal,
            );
            let title_x = drag_rect.min.x + 26.0;
            ui.painter().text(
                Pos2::new(title_x, drag_rect.center().y),
                Align2::LEFT_CENTER,
                "CenterTaskBarX",
                semibold_font(14.5),
                pal.text_primary,
            );
            if st.cfg.pause {
                let badge = Rect::from_min_size(
                    Pos2::new(title_x + 114.0, drag_rect.center().y - 9.0),
                    Vec2::new(50.0, 18.0),
                );
                paint_smooth_rect(ui.painter(), badge, 9.0, pal.track);
                ui.painter().text(
                    badge.center(),
                    Align2::CENTER_CENTER,
                    "Paused",
                    semibold_font(10.5),
                    pal.text_secondary,
                );
            }
            if drag_resp.drag_started() {
                actions.start_drag();
            }

            let right_rect = Rect::from_min_max(
                Pos2::new(header_rect.max.x - right_w, header_rect.min.y),
                Pos2::new(header_rect.max.x - pad_x, header_rect.max.y),
            );
            let mut right_ui = ui.new_child(UiBuilder::new().max_rect(right_rect));
            right_ui.with_layout(egui::Layout::right_to_left(Align::Center), |ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                if chrome_button(ui, st, "win_close", true, &pal, dt) {
                    keep_running = false;
                    actions.close();
                }
                if chrome_button(ui, st, "win_min", false, &pal, dt) {
                    actions.minimize();
                }
                if save_action_button(ui, st, "save_cfg", &pal, dt) {
                    let path = Config::resolve_config_path(std::env::args());
                    if st.cfg.save(&path).is_ok() {
                        push_cfg(st, shared_cfg, WM_GUI_SAVE);
                    }
                }
                if theme_toggle_button(ui, st, &pal, dt) {
                    st.cfg.dark_mode = !st.cfg.dark_mode;
                }
            });

            // --- Scrollbar-Free Body ---
            let body_outer = Rect::from_min_max(
                Pos2::new(full.min.x, header_rect.max.y + 2.0),
                Pos2::new(full.max.x, full.max.y - 14.0),
            );
            let mut body_ui =
                ui.new_child(UiBuilder::new().max_rect(body_outer.shrink2(Vec2::new(pad_x, 0.0))));

            let tab_idx = match st.tab {
                TabSection::Taskbar => 0,
                TabSection::Motion => 1,
                TabSection::System => 2,
            };
            let next_tab = segmented_bar(
                &mut body_ui,
                st,
                "main_nav",
                &["Taskbar", "Motion", "System"],
                tab_idx,
                &pal,
                dt,
            );
            if next_tab != tab_idx {
                st.origin_menu = None;
                st.tab_dir = if next_tab > tab_idx { 1.0 } else { -1.0 };
                st.tab = match next_tab {
                    1 => TabSection::Motion,
                    2 => TabSection::System,
                    _ => TabSection::Taskbar,
                };
                st.tab_anim = 0.0;
                st.needs_repaint = true;
            }
            body_ui.add_space(12.0);

            let ease_t = 1.0 - (1.0 - st.tab_anim).powi(3);
            let content_rect = body_ui.available_rect_before_wrap();
            let slide_x = st.tab_dir * (1.0 - ease_t) * 18.0;
            let mut tab_ui = body_ui.new_child(
                UiBuilder::new().max_rect(content_rect.translate(Vec2::new(slide_x, 0.0))),
            );
            tab_ui.set_clip_rect(content_rect);
            tab_ui.multiply_opacity((0.20 + 0.80 * ease_t).clamp(0.0, 1.0));

            match st.tab {
                TabSection::Taskbar => render_taskbar_tab(&mut tab_ui, st, &pal, dt),
                TabSection::Motion => render_motion_tab(&mut tab_ui, st, &pal, dt),
                TabSection::System => {
                    if render_system_tab(&mut tab_ui, st, shared_cfg, &pal, dt) {
                        keep_running = false;
                    }
                }
            }

            if toml::to_string(&st.cfg).unwrap_or_default() != prev_cfg_str {
                push_cfg(st, shared_cfg, WM_GUI_APPLY);
            }
        });

    render_origin_menu_overlay(ctx, st, shared_cfg, &pal, dt);

    if st.needs_repaint {
        ctx.request_repaint();
    } else {
        ctx.request_repaint_after(Duration::from_millis(800));
    }

    keep_running
}

fn draw_app_mark(p: &Painter, pos: Pos2, pal: &Palette) {
    let r = Rect::from_min_size(pos, Vec2::splat(18.0));
    paint_smooth_rect(p, r, 5.0, pal.track);
    let bar = Rect::from_center_size(
        Pos2::new(r.center().x, r.center().y + 3.0),
        Vec2::new(12.0, 4.0),
    );
    paint_smooth_rect(p, bar, 2.0, pal.accent);
    for dx in [-3.2_f32, 0.0, 3.2] {
        paint_smooth_circle(
            p,
            Pos2::new(r.center().x + dx, r.center().y - 3.0),
            1.25,
            pal.text_primary,
        );
    }
}

fn chrome_button(
    ui: &mut Ui,
    st: &mut UiState,
    key: &'static str,
    is_close: bool,
    pal: &Palette,
    dt: f32,
) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let anim = st.buttons.entry(key).or_default();
    ease_approach(
        &mut anim.hover,
        if resp.hovered() { 1.0 } else { 0.0 },
        18.0,
        dt,
        &mut st.needs_repaint,
    );
    ease_approach(
        &mut anim.press,
        if resp.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        26.0,
        dt,
        &mut st.needs_repaint,
    );

    let r = rect.expand(anim.hover * 0.7).shrink(anim.press * 1.9);
    let bg = if is_close {
        if anim.hover > 0.01 {
            lerp_c(pal.page, pal.negative, anim.hover)
        } else {
            Color32::TRANSPARENT
        }
    } else if anim.hover > 0.01 {
        lerp_c(pal.page, pal.raised_hover, anim.hover)
    } else {
        Color32::TRANSPARENT
    };

    if bg != Color32::TRANSPARENT {
        paint_smooth_rect(ui.painter(), r, 7.0, bg);
    }

    let fg = if is_close && anim.hover > 0.35 {
        Color32::WHITE
    } else if anim.hover > 0.1 {
        pal.text_primary
    } else {
        pal.text_secondary
    };

    let c = r.center();
    let icon_scale = 1.0 + anim.hover * 0.10 - anim.press * 0.14;
    if is_close {
        let s = 3.8 * icon_scale;
        ui.painter().line_segment(
            [c - Vec2::splat(s), c + Vec2::splat(s)],
            Stroke::new(1.5_f32, fg),
        );
        ui.painter().line_segment(
            [Pos2::new(c.x - s, c.y + s), Pos2::new(c.x + s, c.y - s)],
            Stroke::new(1.5_f32, fg),
        );
    } else {
        let w_line = 4.4 * icon_scale;
        ui.painter().line_segment(
            [Pos2::new(c.x - w_line, c.y), Pos2::new(c.x + w_line, c.y)],
            Stroke::new(1.5_f32, fg),
        );
    }

    resp.clicked()
}

fn theme_toggle_button(ui: &mut Ui, st: &mut UiState, pal: &Palette, dt: f32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::click());
    let anim = st.buttons.entry("theme_btn").or_default();
    ease_approach(
        &mut anim.hover,
        if resp.hovered() { 1.0 } else { 0.0 },
        18.0,
        dt,
        &mut st.needs_repaint,
    );
    ease_approach(
        &mut anim.press,
        if resp.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        26.0,
        dt,
        &mut st.needs_repaint,
    );

    let target_spin = if st.cfg.dark_mode {
        0.0
    } else {
        std::f32::consts::PI
    };
    spring_step(
        &mut st.theme_spin,
        &mut st.theme_spin_vel,
        target_spin,
        240.0,
        18.0,
        dt,
        &mut st.needs_repaint,
    );

    let r = rect.expand(anim.hover * 0.8).shrink(anim.press * 2.0);
    let bg = lerp_c(pal.track, pal.raised_hover, anim.hover);
    paint_smooth_rect(ui.painter(), r, 7.0, bg);

    let c = r.center();
    let fg = if anim.hover > 0.1 {
        pal.text_primary
    } else {
        pal.text_secondary
    };
    let rot = st.theme_spin;

    if pal.is_dark {
        paint_smooth_ring(ui.painter(), c, 3.6, 1.3, fg, bg);
        for i in 0..8 {
            let ang = rot + (i as f32) * std::f32::consts::FRAC_PI_4;
            let p1 = c + Vec2::new(ang.cos(), ang.sin()) * (4.8 + anim.hover * 0.4);
            let p2 = c + Vec2::new(ang.cos(), ang.sin()) * (6.4 + anim.hover * 0.5);
            ui.painter()
                .line_segment([p1, p2], Stroke::new(1.2_f32, fg));
        }
    } else {
        paint_smooth_circle(ui.painter(), c, 5.2 + anim.hover * 0.25, fg);
        let off = Vec2::new(2.4 * (-rot).cos(), -2.0 + 0.5 * rot.sin());
        paint_smooth_circle(ui.painter(), c + off, 4.4, bg);
    }

    resp.clicked()
}

fn save_action_button(
    ui: &mut Ui,
    st: &mut UiState,
    key: &'static str,
    pal: &Palette,
    dt: f32,
) -> bool {
    let b = st.buttons.entry(key).or_default();
    if b.busy {
        b.progress += dt * 3.0;
        st.needs_repaint = true;
        if b.progress >= 1.0 {
            b.busy = false;
            b.done_timer = 1.15;
            b.progress = 1.0;
            b.pop_vel = 2.4;
            b.check_draw = 0.0;
        }
    } else if b.done_timer > 0.0 {
        b.done_timer = (b.done_timer - dt).max(0.0);
        b.check_draw = (b.check_draw + dt * 5.2).min(1.0);
        st.needs_repaint = true;
    } else {
        b.check_draw = 0.0;
    }

    spring_step(
        &mut b.pop,
        &mut b.pop_vel,
        0.0,
        280.0,
        15.0,
        dt,
        &mut st.needs_repaint,
    );

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(88.0, 28.0), Sense::click());
    let clicked = resp.clicked();
    if clicked {
        b.busy = true;
        b.progress = 0.0;
        b.done_timer = 0.0;
        b.pop_vel = -1.6;
        st.needs_repaint = true;
    }

    ease_approach(
        &mut b.hover,
        if resp.hovered() { 1.0 } else { 0.0 },
        18.0,
        dt,
        &mut st.needs_repaint,
    );
    ease_approach(
        &mut b.press,
        if resp.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        28.0,
        dt,
        &mut st.needs_repaint,
    );

    let scale_delta = (b.hover * 0.65) - (b.press * 2.2) + (b.pop * 3.0);
    let r = rect.expand2(Vec2::new(scale_delta * 1.4, scale_delta * 0.6));
    let bg = if b.done_timer > 0.0 {
        pal.positive
    } else {
        lerp_c(pal.primary_cta, pal.primary_cta_hover, b.hover)
    };
    let fg = if b.done_timer > 0.0 {
        Color32::WHITE
    } else {
        pal.on_primary_cta
    };

    paint_smooth_rect(ui.painter(), r, 7.0, bg);
    if b.busy {
        let ease_p = 1.0 - (1.0 - b.progress).powi(2);
        let fill = Rect::from_min_size(r.min, Vec2::new(r.width() * ease_p, r.height()));
        let rest = Rect::from_min_max(Pos2::new(fill.max.x, r.min.y), r.max);
        let clipped_fill = ui.painter().with_clip_rect(fill);
        paint_smooth_rect(&clipped_fill, r, 7.0, pal.accent);
        clipped_fill.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Saving...",
            semibold_font(12.0),
            Color32::WHITE,
        );
        let clipped_rest = ui.painter().with_clip_rect(rest);
        clipped_rest.text(
            r.center(),
            Align2::CENTER_CENTER,
            "Saving...",
            semibold_font(12.0),
            fg,
        );
    } else if b.done_timer > 0.0 {
        let c = r.center();
        let tx = c.x - 18.0;
        draw_animated_check_icon(
            ui.painter(),
            Pos2::new(tx - 6.0, c.y),
            Color32::WHITE,
            b.check_draw,
        );
        ui.painter().text(
            Pos2::new(tx + 4.0, c.y),
            Align2::LEFT_CENTER,
            "Saved",
            semibold_font(12.0),
            Color32::WHITE,
        );
    } else {
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            "Save Config",
            semibold_font(12.0),
            fg,
        );
    }

    clicked
}

fn draw_animated_check_icon(p: &Painter, c: Pos2, color: Color32, t: f32) {
    let t = t.clamp(0.0, 1.0);
    if t <= 0.01 {
        return;
    }
    let p0 = Pos2::new(c.x - 3.6, c.y + 0.2);
    let p1 = Pos2::new(c.x - 0.8, c.y + 2.9);
    let p2 = Pos2::new(c.x + 3.9, c.y - 2.7);
    let seg1_t = (t / 0.42).clamp(0.0, 1.0);
    let cur1 = Pos2::new(p0.x + (p1.x - p0.x) * seg1_t, p0.y + (p1.y - p0.y) * seg1_t);
    p.line_segment([p0, cur1], Stroke::new(1.6_f32, color));
    if t > 0.42 {
        let seg2_t = ((t - 0.42) / 0.58).clamp(0.0, 1.0);
        let cur2 = Pos2::new(p1.x + (p2.x - p1.x) * seg2_t, p1.y + (p2.y - p1.y) * seg2_t);
        p.line_segment([p1, cur2], Stroke::new(1.6_f32, color));
    }
}

fn draw_check_icon(p: &Painter, c: Pos2, color: Color32) {
    draw_animated_check_icon(p, c, color, 1.0);
}

fn segmented_bar(
    ui: &mut Ui,
    st: &mut UiState,
    key: &'static str,
    labels: &[&str],
    selected: usize,
    pal: &Palette,
    dt: f32,
) -> usize {
    let w = ui.available_width();
    let h = 34.0;
    let pad = 3.0;
    let (track_rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());

    paint_smooth_rect(ui.painter(), track_rect, 9.0, pal.track);

    let seg_w = (w - pad * 2.0) / labels.len() as f32;
    let target_x = track_rect.min.x + pad + seg_w * selected as f32;
    let glide = st.pills.entry(key).or_default();
    if !glide.initialized {
        glide.x = target_x;
        glide.initialized = true;
    } else {
        spring_step(
            &mut glide.x,
            &mut glide.vel,
            target_x,
            260.0,
            24.0,
            dt,
            &mut st.needs_repaint,
        );
    }

    // Velocity-responsive pill glide & kinetic tilt skew
    let stretch = (glide.vel.abs() * 0.014).min(9.0);
    let skew_x = (glide.vel * 0.008).clamp(-5.0, 5.0);
    let pill_w = seg_w + stretch;
    let pill_x =
        (glide.x - stretch * 0.5).clamp(track_rect.min.x + pad, track_rect.max.x - pad - pill_w);
    let pill_rect = Rect::from_min_size(
        Pos2::new(pill_x, track_rect.min.y + pad),
        Vec2::new(pill_w, h - pad * 2.0),
    );
    paint_tilted_smooth_rect(
        ui.painter(),
        pill_rect.translate(Vec2::new(0.0, 1.0)),
        6.5,
        skew_x,
        pal.shadow_subtle,
    );
    paint_tilted_smooth_rect(ui.painter(), pill_rect, 6.5, skew_x, pal.pill_rim);
    let inner_pill = Rect::from_min_max(
        Pos2::new(pill_rect.min.x, pill_rect.min.y + 1.0),
        pill_rect.max,
    );
    paint_tilted_smooth_rect(ui.painter(), inner_pill, 6.0, skew_x, pal.pill_active);

    let mut chosen = selected;
    for (idx, label) in labels.iter().enumerate() {
        let seg_rect = Rect::from_min_size(
            Pos2::new(
                track_rect.min.x + pad + seg_w * idx as f32,
                track_rect.min.y + pad,
            ),
            Vec2::new(seg_w, h - pad * 2.0),
        );
        let resp = ui.interact(seg_rect, Id::new((key, idx)), Sense::click());
        let p_val = st.seg_press.entry((key, idx)).or_default();
        ease_approach(
            p_val,
            if resp.is_pointer_button_down_on() {
                1.0
            } else {
                0.0
            },
            28.0,
            dt,
            &mut st.needs_repaint,
        );
        let h_val = st.seg_hover.entry((key, idx)).or_default();
        ease_approach(
            h_val,
            if resp.hovered() && idx != selected {
                1.0
            } else {
                0.0
            },
            18.0,
            dt,
            &mut st.needs_repaint,
        );
        if *h_val > 0.02 {
            let hov_bg = lerp_c(pal.track, pal.raised_hover, *h_val * 0.45);
            paint_smooth_rect(ui.painter(), seg_rect.shrink(1.0), 6.0, hov_bg);
        }
        if resp.clicked() {
            chosen = idx;
        }
        let active = idx == selected;
        let col = if active {
            pal.text_primary
        } else if resp.hovered() {
            pal.text_secondary
        } else {
            pal.text_muted
        };
        let scale_press = 1.0 - *p_val * 0.055;
        let font = if active {
            semibold_font(12.5 * scale_press)
        } else {
            medium_font(12.5 * scale_press)
        };
        ui.painter()
            .text(seg_rect.center(), Align2::CENTER_CENTER, *label, font, col);
    }

    chosen
}

fn card(ui: &mut Ui, title: &str, pal: &Palette, add_contents: impl FnOnce(&mut Ui)) {
    ui.label(
        RichText::new(title)
            .font(semibold_font(12.0))
            .color(pal.text_secondary),
    );
    ui.add_space(5.0);
    let border_slot = ui.painter().add(egui::Shape::Noop);
    let rim_slot = ui.painter().add(egui::Shape::Noop);
    let bg_slot = ui.painter().add(egui::Shape::Noop);
    let frame_resp = egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(14.0, 10.0))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            ui.set_min_width(ui.available_width());
            add_contents(ui);
        });
    let card_rect = frame_resp.response.rect;
    ui.painter().set(
        border_slot,
        smooth_rounded_shape(card_rect, 12.0, pal.card_border),
    );
    ui.painter().set(
        rim_slot,
        smooth_rounded_shape(card_rect.shrink(1.0), 11.0, pal.card_rim),
    );
    let inner_body = Rect::from_min_max(
        Pos2::new(card_rect.min.x + 1.0, card_rect.min.y + 2.0),
        Pos2::new(card_rect.max.x - 1.0, card_rect.max.y - 1.0),
    );
    ui.painter()
        .set(bg_slot, smooth_rounded_shape(inner_body, 10.5, pal.card));
}

fn row_divider(ui: &mut Ui, pal: &Palette) {
    ui.add_space(5.0);
    let w = ui.available_width();
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, 1.0), Sense::hover());
    ui.painter().line_segment(
        [r.left_center(), r.right_center()],
        Stroke::new(1.0_f32, pal.divider),
    );
    ui.add_space(5.0);
}

#[allow(clippy::too_many_arguments)]
fn toggle_row(
    ui: &mut Ui,
    st: &mut UiState,
    key: &'static str,
    title: &str,
    desc: &str,
    value: bool,
    enabled: bool,
    pal: &Palette,
    dt: f32,
) -> bool {
    let w = ui.available_width();
    let row_h = 32.0;
    let (row_rect, row_resp) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::click());

    let text_col = if enabled {
        pal.text_primary
    } else {
        pal.text_muted
    };
    let desc_col = if enabled {
        pal.text_muted
    } else {
        lerp_c(pal.page, pal.text_muted, 0.5)
    };

    ui.painter().text(
        Pos2::new(row_rect.min.x, row_rect.min.y + 8.0),
        Align2::LEFT_CENTER,
        title,
        regular_font(13.0),
        text_col,
    );
    ui.painter().text(
        Pos2::new(row_rect.min.x, row_rect.min.y + 23.0),
        Align2::LEFT_CENTER,
        desc,
        regular_font(11.5),
        desc_col,
    );

    let mut out = value;
    if enabled && row_resp.clicked() {
        out = !out;
    }

    let anim = st.toggles.entry(key).or_insert_with(|| ToggleSpring {
        pos: if out { 1.0 } else { 0.0 },
        vel: 0.0,
        squash: 0.0,
        squash_vel: 0.0,
        hover: 0.0,
        last_target: Some(out),
    });

    if anim.last_target != Some(out) {
        anim.last_target = Some(out);
        // Kick rubbery squash impulse on state flip
        anim.squash_vel += 9.5;
        st.needs_repaint = true;
    }

    let target = if out { 1.0 } else { 0.0 };
    spring_step(
        &mut anim.pos,
        &mut anim.vel,
        target,
        320.0,
        22.0,
        dt,
        &mut st.needs_repaint,
    );
    spring_step(
        &mut anim.squash,
        &mut anim.squash_vel,
        0.0,
        280.0,
        14.0,
        dt,
        &mut st.needs_repaint,
    );
    ease_approach(
        &mut anim.hover,
        if enabled && row_resp.hovered() {
            1.0
        } else {
            0.0
        },
        18.0,
        dt,
        &mut st.needs_repaint,
    );

    let track_w = 40.0;
    let track_h = 22.0;
    let track = Rect::from_min_size(
        Pos2::new(
            row_rect.max.x - track_w,
            row_rect.center().y - track_h * 0.5,
        ),
        Vec2::new(track_w, track_h),
    );
    let on_bg = lerp_c(pal.accent, pal.accent_hover, anim.hover * 0.45);
    let off_bg = lerp_c(pal.track_off, pal.raised_hover, anim.hover * 0.35);
    let mut track_col = lerp_c(off_bg, on_bg, anim.pos.clamp(0.0, 1.0));
    if !enabled {
        track_col = pal.track;
    }
    paint_smooth_rect(ui.painter(), track, track_h * 0.5, track_col);

    // Volume-preserving toggle squash: elongates in flight, squashes softly at rest
    let speed_stretch = (anim.vel.abs() * 0.65).clamp(0.0, 5.0);
    let impact_squash = anim.squash.clamp(-0.35, 0.35);
    let base_knob = 16.0;
    let knob_w = (base_knob + speed_stretch - impact_squash * 4.5).clamp(13.0, 22.0);
    let knob_h = (base_knob - speed_stretch * 0.35 + impact_squash * 3.5).clamp(13.0, 18.5);
    let pad = 3.0;
    let travel_x = track_w - base_knob - pad * 2.0;
    let cx = (track.min.x + pad + base_knob * 0.5 + travel_x * anim.pos).clamp(
        track.min.x + pad + knob_w * 0.5,
        track.max.x - pad - knob_w * 0.5,
    );
    let knob_rect =
        Rect::from_center_size(Pos2::new(cx, track.center().y), Vec2::new(knob_w, knob_h));

    paint_smooth_rect(
        ui.painter(),
        knob_rect.translate(Vec2::new(0.0, 1.0)),
        knob_h * 0.5,
        pal.shadow_subtle,
    );
    paint_smooth_rect(
        ui.painter(),
        knob_rect,
        knob_h * 0.5,
        if enabled { pal.knob } else { pal.text_muted },
    );

    out
}

#[allow(clippy::too_many_arguments)]
fn slider_row(
    ui: &mut Ui,
    st: &mut UiState,
    key: &'static str,
    label: &str,
    val: &mut i32,
    range: std::ops::RangeInclusive<i32>,
    unit: &str,
    signed: bool,
    pal: &Palette,
    dt: f32,
) {
    let min = *range.start() as f32;
    let max = *range.end() as f32;
    let w = ui.available_width();
    let row_h = 26.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::hover());

    ui.painter().text(
        Pos2::new(row_rect.min.x, row_rect.center().y),
        Align2::LEFT_CENTER,
        label,
        regular_font(13.0),
        pal.text_primary,
    );

    let badge_w = 58.0;
    let badge_rect = Rect::from_min_size(
        Pos2::new(row_rect.max.x - badge_w, row_rect.center().y - 11.0),
        Vec2::new(badge_w, 22.0),
    );
    paint_smooth_rect(ui.painter(), badge_rect, 6.0, pal.track);
    let txt = if signed && *val > 0 {
        format!("+{}{unit}", *val)
    } else {
        format!("{}{unit}", *val)
    };
    ui.painter().text(
        badge_rect.center(),
        Align2::CENTER_CENTER,
        txt,
        semibold_font(11.5),
        pal.text_primary,
    );

    let track_w = 156.0;
    let hit_rect = Rect::from_min_size(
        Pos2::new(
            badge_rect.min.x - 12.0 - track_w,
            row_rect.center().y - 10.0,
        ),
        Vec2::new(track_w, 20.0),
    );
    let resp = ui.interact(hit_rect, Id::new(key), Sense::click_and_drag());
    if resp.dragged() || resp.clicked() {
        if let Some(pos) = resp.interact_pointer_pos() {
            let t = ((pos.x - hit_rect.min.x) / hit_rect.width()).clamp(0.0, 1.0);
            *val = (min + t * (max - min)).round() as i32;
        }
    }
    if resp.double_clicked() && signed {
        *val = 0;
    }

    let target_t = ((*val as f32 - min) / (max - min).max(1.0)).clamp(0.0, 1.0);
    let anim = st.sliders.entry(key).or_default();
    if !anim.initialized {
        anim.visual_t = target_t;
        anim.initialized = true;
    }
    ease_approach(
        &mut anim.visual_t,
        target_t,
        28.0,
        dt,
        &mut st.needs_repaint,
    );
    ease_approach(
        &mut anim.hover,
        if resp.hovered() { 1.0 } else { 0.0 },
        18.0,
        dt,
        &mut st.needs_repaint,
    );
    ease_approach(
        &mut anim.active,
        if resp.dragged() || resp.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        24.0,
        dt,
        &mut st.needs_repaint,
    );

    let t = anim.visual_t;
    let track_h = 4.0 + anim.hover * 0.5;
    let track_y = hit_rect.center().y - track_h * 0.5;
    let p = ui.painter();

    paint_smooth_rect(
        p,
        Rect::from_min_size(
            Pos2::new(hit_rect.min.x, track_y),
            Vec2::new(track_w, track_h),
        ),
        track_h * 0.5,
        pal.track_off,
    );
    paint_smooth_rect(
        p,
        Rect::from_min_size(
            Pos2::new(hit_rect.min.x, track_y),
            Vec2::new((track_w * t).max(track_h), track_h),
        ),
        track_h * 0.5,
        pal.accent,
    );

    let thumb_c = Pos2::new(hit_rect.min.x + track_w * t, hit_rect.center().y);
    let thumb_r = 6.0 + anim.hover * 0.9 + anim.active * 1.1;
    paint_smooth_circle(
        p,
        thumb_c + Vec2::new(0.0, 1.0),
        thumb_r + 1.0,
        pal.shadow_subtle,
    );
    paint_smooth_circle(p, thumb_c, thumb_r, pal.knob);
}

fn render_taskbar_tab(ui: &mut Ui, st: &mut UiState, pal: &Palette, dt: f32) {
    card(ui, "Backdrop & Style", pal, |ui| {
        let styles = [
            ("Default", TaskbarStyle::Default),
            ("Clear", TaskbarStyle::Transparent),
            ("Blur", TaskbarStyle::Blur),
            ("Acrylic", TaskbarStyle::Acrylic),
        ];
        let cur_idx = styles
            .iter()
            .position(|(_, s)| *s == st.cfg.primary_style)
            .unwrap_or(0);
        let style_labels: Vec<&str> = styles.iter().map(|(l, _)| *l).collect();
        let next_idx = segmented_bar(ui, st, "style_bar", &style_labels, cur_idx, pal, dt);
        let picked_style = styles[next_idx].1;
        if picked_style != st.cfg.primary_style {
            st.cfg.primary_style = picked_style;
            st.cfg.secondary_style = picked_style;
        }

        row_divider(ui, pal);

        let mut alpha_i32 = st.cfg.color_a as i32;
        slider_row(
            ui,
            st,
            "alpha_slider",
            "Tint Opacity",
            &mut alpha_i32,
            0..=255,
            "",
            false,
            pal,
            dt,
        );
        st.cfg.color_a = alpha_i32 as u8;

        row_divider(ui, pal);

        let w = ui.available_width();
        let (tint_rect, _) = ui.allocate_exact_size(Vec2::new(w, 24.0), Sense::hover());
        ui.painter().text(
            Pos2::new(tint_rect.min.x, tint_rect.center().y),
            Align2::LEFT_CENTER,
            "Backdrop Tint",
            regular_font(13.0),
            pal.text_primary,
        );
        let mut swatch_x = tint_rect.max.x - 10.0;
        for (i, preset) in TINT_PRESETS.iter().rev().enumerate() {
            let sr = Rect::from_center_size(
                Pos2::new(swatch_x, tint_rect.center().y),
                Vec2::splat(18.0),
            );
            let resp = ui.interact(sr.expand(2.0), Id::new(("tint_swatch", i)), Sense::click());
            let selected = st.cfg.color_r == preset.r
                && st.cfg.color_g == preset.g
                && st.cfg.color_b == preset.b;
            let sa = st.swatches.entry(i).or_insert_with(|| SwatchAnim {
                hover: 0.0,
                press: 0.0,
                ring_scale: if selected { 1.0 } else { 0.0 },
                ring_vel: 0.0,
                last_sel: selected,
            });
            if selected && !sa.last_sel {
                sa.ring_vel = 5.5;
            }
            sa.last_sel = selected;
            ease_approach(
                &mut sa.hover,
                if resp.hovered() { 1.0 } else { 0.0 },
                20.0,
                dt,
                &mut st.needs_repaint,
            );
            ease_approach(
                &mut sa.press,
                if resp.is_pointer_button_down_on() {
                    1.0
                } else {
                    0.0
                },
                28.0,
                dt,
                &mut st.needs_repaint,
            );
            spring_step(
                &mut sa.ring_scale,
                &mut sa.ring_vel,
                if selected { 1.0 } else { 0.0 },
                280.0,
                18.0,
                dt,
                &mut st.needs_repaint,
            );

            let sw_col = Color32::from_rgb(preset.r, preset.g, preset.b);
            let sw_rim = lerp_c(pal.card, pal.text_primary, 0.18);
            let body_scale = 1.0 + sa.hover * 0.10 - sa.press * 0.14;
            if sa.ring_scale > 0.05 {
                let outer = 9.0 + sa.ring_scale.clamp(0.0, 1.25) * 1.7;
                paint_smooth_ring(ui.painter(), sr.center(), outer, 1.8, pal.accent, pal.card);
            } else if sa.hover > 0.05 {
                paint_smooth_ring(
                    ui.painter(),
                    sr.center(),
                    9.2 + sa.hover * 1.0,
                    1.3,
                    pal.text_muted,
                    pal.card,
                );
            }
            paint_smooth_circle(ui.painter(), sr.center(), 7.8 * body_scale, sw_rim);
            paint_smooth_circle(ui.painter(), sr.center(), 7.0 * body_scale, sw_col);
            if resp.clicked() {
                st.cfg.color_r = preset.r;
                st.cfg.color_g = preset.g;
                st.cfg.color_b = preset.b;
            }
            swatch_x -= 26.0;
        }

        row_divider(ui, pal);

        let reset_on_max = toggle_row(
            ui,
            st,
            "max_reset_style",
            "Reset Backdrop on Maximize",
            "Restore Windows taskbar look when a window is maximized",
            st.cfg.default_style_on_win_max,
            true,
            pal,
            dt,
        );
        st.cfg.default_style_on_win_max = reset_on_max;
        if reset_on_max {
            st.cfg.style_on_max = TaskbarStyle::Default;
        }
    });

    ui.add_space(10.0);

    card(ui, "Centering & Layout", pal, |ui| {
        let center_on = toggle_row(
            ui,
            st,
            "center_icons",
            "Center Taskbar Icons",
            "Keep pinned and active app icons centered on every display",
            !st.cfg.dont_center_taskbar,
            true,
            pal,
            dt,
        );
        st.cfg.dont_center_taskbar = !center_on;

        row_divider(ui, pal);

        st.cfg.sticky_start_button = toggle_row(
            ui,
            st,
            "sticky_start",
            "Sticky Start Button",
            "Move the Windows Start button alongside your centered icons",
            st.cfg.sticky_start_button,
            center_on,
            pal,
            dt,
        );

        row_divider(ui, pal);

        let allow_between = center_on && !st.cfg.sticky_start_button;
        st.cfg.center_in_between = toggle_row(
            ui,
            st,
            "center_between",
            "Center Between Start & Tray",
            "Anchor between Start and Notification Area instead of screen center",
            st.cfg.center_in_between,
            allow_between,
            pal,
            dt,
        );

        row_divider(ui, pal);

        st.cfg.revert_zero_beyond_tray = toggle_row(
            ui,
            st,
            "revert_tray",
            "Prevent Tray Overlap",
            "Snap icons back left before touching the system tray",
            st.cfg.revert_zero_beyond_tray,
            center_on,
            pal,
            dt,
        );

        row_divider(ui, pal);

        st.cfg.check_fullscreen_app = toggle_row(
            ui,
            st,
            "pause_fullscreen",
            "Pause on Fullscreen",
            "Suspend centering while fullscreen games or videos run",
            st.cfg.check_fullscreen_app,
            center_on,
            pal,
            dt,
        );

        row_divider(ui, pal);

        let mut offset = st.cfg.primary_taskbar_offset;
        slider_row(
            ui,
            st,
            "offset_slider",
            "Center Offset (dbl-click resets)",
            &mut offset,
            -150..=150,
            " px",
            true,
            pal,
            dt,
        );
        st.cfg.primary_taskbar_offset = offset;
        st.cfg.secondary_taskbar_offset = offset;
    });
}

fn render_motion_tab(ui: &mut Ui, st: &mut UiState, pal: &Palette, dt: f32) {
    card(ui, "Easing Curve", pal, |ui| {
        let cur_idx = EASING_NAMES
            .iter()
            .position(|&n| n == st.cfg.animation_style)
            .unwrap_or(0);
        let picked = origin_dropdown_row(
            ui,
            st,
            Id::new("easing_pick"),
            "easing_btn",
            "Animation Easing",
            "Curve used when icons slide into center",
            &EASING_NAMES,
            cur_idx,
            pal,
            dt,
        );
        if picked != cur_idx {
            st.cfg.animation_style = EASING_NAMES[picked].to_string();
        }

        row_divider(ui, pal);
        draw_easing_graph(ui, &st.cfg.animation_style, pal);
    });

    ui.add_space(10.0);

    card(ui, "Timing & Power", pal, |ui| {
        let mut speed = st.cfg.animation_speed_ms as i32;
        slider_row(
            ui,
            st,
            "anim_speed",
            "Animation Duration",
            &mut speed,
            50..=1000,
            " ms",
            false,
            pal,
            dt,
        );
        st.cfg.animation_speed_ms = speed as u32;

        row_divider(ui, pal);

        let mut refresh = st.cfg.loop_refresh_ms as i32;
        slider_row(
            ui,
            st,
            "loop_refresh",
            "Background Check",
            &mut refresh,
            50..=1000,
            " ms",
            false,
            pal,
            dt,
        );
        st.cfg.loop_refresh_ms = refresh as u32;

        row_divider(ui, pal);

        let mut bat_refresh = st.cfg.on_battery_loop_refresh_ms as i32;
        slider_row(
            ui,
            st,
            "battery_refresh",
            "On-Battery Check",
            &mut bat_refresh,
            100..=1500,
            " ms",
            false,
            pal,
            dt,
        );
        st.cfg.on_battery_loop_refresh_ms = bat_refresh as u32;
    });
}

fn draw_easing_graph(ui: &mut Ui, easing_name: &str, pal: &Palette) {
    let w = ui.available_width();
    let h = 68.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    let p = ui.painter();

    paint_smooth_rect(p, rect, 8.0, pal.track);

    let pad_x = 12.0;
    let pad_y = 11.0;
    let inner = rect.shrink2(Vec2::new(pad_x, pad_y));
    p.line_segment(
        [
            Pos2::new(inner.min.x, inner.max.y),
            Pos2::new(inner.max.x, inner.max.y),
        ],
        Stroke::new(1.0_f32, pal.divider),
    );
    p.line_segment(
        [
            Pos2::new(inner.min.x, inner.min.y),
            Pos2::new(inner.max.x, inner.min.y),
        ],
        Stroke::new(1.0_f32, pal.divider),
    );

    let ease_fn = resolve_easing(easing_name);
    let steps = 48;
    let mut pts = Vec::with_capacity(steps + 1);
    for i in 0..=steps {
        let t = i as f32 / steps as f32;
        let y_norm = if let Some(f) = ease_fn {
            (f(t as f64, 0.0, 1.0, 1.0) as f32).clamp(-0.2, 1.25)
        } else {
            1.0
        };
        let px = inner.min.x + inner.width() * t;
        let py = inner.max.y - inner.height() * y_norm;
        pts.push(Pos2::new(px, py));
    }

    for seg in pts.windows(2) {
        p.line_segment([seg[0], seg[1]], Stroke::new(1.8_f32, pal.accent));
    }
    if let Some(last) = pts.last() {
        paint_smooth_circle(p, *last, 3.0, pal.accent);
    }
}

fn render_system_tab(
    ui: &mut Ui,
    st: &mut UiState,
    shared_cfg: &Arc<Mutex<Option<Config>>>,
    pal: &Palette,
    dt: f32,
) -> bool {
    let mut should_exit_app = false;

    card(ui, "Windows & Tray", pal, |ui| {
        let auto = toggle_row(
            ui,
            st,
            "autostart",
            "Start with Windows",
            "Run silently on Windows boot and apply to new displays",
            st.autostart,
            true,
            pal,
            dt,
        );
        if auto != st.autostart && set_autostart_enabled(auto) {
            st.autostart = auto;
        }

        row_divider(ui, pal);

        st.cfg.show_tray_icon = toggle_row(
            ui,
            st,
            "tray_icon",
            "Show Tray Icon",
            "Keep the CenterTaskBarX icon visible in the notification area",
            st.cfg.show_tray_icon,
            true,
            pal,
            dt,
        );

        row_divider(ui, pal);

        st.cfg.pause = toggle_row(
            ui,
            st,
            "pause_svc",
            "Pause Centering Service",
            "Temporarily suspend centering and taskbar backdrop rules",
            st.cfg.pause,
            true,
            pal,
            dt,
        );
    });

    ui.add_space(10.0);

    card(ui, "Maintenance", pal, |ui| {
        let mut reset_triggered = false;
        ui.horizontal(|ui| {
            let gap = 10.0;
            ui.spacing_mut().item_spacing.x = gap;
            let half = ((ui.available_width() - gap) * 0.5).floor().max(120.0);
            if hold_confirm_button(
                ui,
                st,
                "hold_reset",
                "Hold to Reset Defaults",
                "Defaults Restored",
                half,
                false,
                pal,
                dt,
            ) {
                reset_triggered = true;
            }
            if hold_confirm_button(
                ui,
                st,
                "hold_exit",
                "Hold to Exit & Restore",
                "Exiting",
                half,
                true,
                pal,
                dt,
            ) {
                should_exit_app = true;
            }
        });

        if reset_triggered {
            let keep_theme = st.cfg.dark_mode;
            st.cfg = Config::default();
            st.cfg.dark_mode = keep_theme;
            let _ = st.cfg.save(&Config::resolve_config_path(std::env::args()));
            push_cfg(st, shared_cfg, WM_GUI_SAVE);
        }
        if should_exit_app {
            unsafe {
                let _ = PostMessageW(st.host_hwnd, WM_GUI_EXIT, WPARAM(0), LPARAM(0));
            }
        }
    });

    should_exit_app
}

#[allow(clippy::too_many_arguments)]
fn hold_confirm_button(
    ui: &mut Ui,
    st: &mut UiState,
    key: &'static str,
    idle_label: &str,
    done_label: &str,
    width: f32,
    destructive: bool,
    pal: &Palette,
    dt: f32,
) -> bool {
    let h = 36.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, h), Sense::click_and_drag());
    let hs = st.holds.entry(key).or_default();

    ease_approach(
        &mut hs.hover,
        if resp.hovered() { 1.0 } else { 0.0 },
        18.0,
        dt,
        &mut st.needs_repaint,
    );
    let pressing = resp.is_pointer_button_down_on();
    ease_approach(
        &mut hs.press,
        if pressing { 1.0 } else { 0.0 },
        24.0,
        dt,
        &mut st.needs_repaint,
    );

    let mut triggered = false;
    if pressing && hs.done_timer <= 0.0 {
        hs.hold = (hs.hold + dt / 0.65).min(1.0);
        st.needs_repaint = true;
        if hs.hold >= 1.0 {
            hs.hold = 0.0;
            hs.done_timer = 1.15;
            hs.pop_vel = 2.6;
            hs.check_draw = 0.0;
            triggered = true;
        }
    } else {
        ease_approach(&mut hs.hold, 0.0, 14.0, dt, &mut st.needs_repaint);
        if hs.done_timer > 0.0 {
            hs.done_timer = (hs.done_timer - dt).max(0.0);
            hs.check_draw = (hs.check_draw + dt * 5.2).min(1.0);
            st.needs_repaint = true;
        } else {
            hs.check_draw = 0.0;
        }
    }

    spring_step(
        &mut hs.pop,
        &mut hs.pop_vel,
        0.0,
        280.0,
        15.0,
        dt,
        &mut st.needs_repaint,
    );

    let scale_shift = (hs.hover * 0.5) - (hs.press * 1.4) + (hs.pop * 2.4);
    let r = rect.expand2(Vec2::new(scale_shift * 1.2, scale_shift * 0.45));
    let bg = if destructive {
        lerp_c(pal.track, pal.negative_soft, 0.55 + hs.hover * 0.45)
    } else {
        lerp_c(pal.track, pal.raised_hover, hs.hover)
    };

    paint_smooth_rect(ui.painter(), r, 8.0, bg);

    let pct = (hs.hold * 100.0).round() as i32;
    let dyn_label = if hs.done_timer > 0.0 {
        done_label.to_string()
    } else if pressing && hs.hold > 0.03 {
        format!("Hold  {pct}%")
    } else {
        idle_label.to_string()
    };
    let idle_col = if destructive {
        pal.negative
    } else {
        pal.text_primary
    };

    if hs.done_timer > 0.0 {
        let c = r.center();
        draw_animated_check_icon(
            ui.painter(),
            Pos2::new(c.x - 48.0, c.y),
            pal.positive,
            hs.check_draw,
        );
        ui.painter().text(
            Pos2::new(c.x + 8.0, c.y),
            Align2::CENTER_CENTER,
            dyn_label,
            semibold_font(12.0),
            pal.positive,
        );
    } else if hs.hold > 0.01 {
        let fill_col = if destructive {
            pal.negative
        } else {
            pal.accent
        };
        let fill = Rect::from_min_size(r.min, Vec2::new(r.width() * hs.hold, r.height()));
        let rest = Rect::from_min_max(Pos2::new(fill.max.x, r.min.y), r.max);
        let clipped_fill = ui.painter().with_clip_rect(fill);
        paint_smooth_rect(&clipped_fill, r, 8.0, fill_col);
        clipped_fill.text(
            r.center(),
            Align2::CENTER_CENTER,
            &dyn_label,
            semibold_font(12.0),
            Color32::WHITE,
        );
        let clipped_rest = ui.painter().with_clip_rect(rest);
        clipped_rest.text(
            r.center(),
            Align2::CENTER_CENTER,
            &dyn_label,
            semibold_font(12.0),
            idle_col,
        );
    } else {
        ui.painter().text(
            r.center(),
            Align2::CENTER_CENTER,
            dyn_label,
            semibold_font(12.0),
            idle_col,
        );
    }

    triggered
}

#[allow(clippy::too_many_arguments)]
fn origin_dropdown_row(
    ui: &mut Ui,
    st: &mut UiState,
    id: Id,
    key: &'static str,
    title: &str,
    desc: &str,
    items: &[&str],
    selected_idx: usize,
    pal: &Palette,
    dt: f32,
) -> usize {
    let chosen = selected_idx;
    let w = ui.available_width();
    let row_h = 34.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::hover());

    ui.painter().text(
        Pos2::new(row_rect.min.x, row_rect.min.y + 8.0),
        Align2::LEFT_CENTER,
        title,
        regular_font(13.0),
        pal.text_primary,
    );
    ui.painter().text(
        Pos2::new(row_rect.min.x, row_rect.min.y + 24.0),
        Align2::LEFT_CENTER,
        desc,
        regular_font(11.5),
        pal.text_muted,
    );

    let btn_w = 160.0;
    let btn_h = 30.0;
    let btn_rect = Rect::from_min_size(
        Pos2::new(row_rect.max.x - btn_w, row_rect.center().y - btn_h * 0.5),
        Vec2::new(btn_w, btn_h),
    );
    let resp = ui.interact(btn_rect, Id::new(key), Sense::click());
    let b = st.buttons.entry(key).or_default();
    ease_approach(
        &mut b.hover,
        if resp.hovered() { 1.0 } else { 0.0 },
        18.0,
        dt,
        &mut st.needs_repaint,
    );
    ease_approach(
        &mut b.press,
        if resp.is_pointer_button_down_on() {
            1.0
        } else {
            0.0
        },
        26.0,
        dt,
        &mut st.needs_repaint,
    );

    let scale_delta = (b.hover * 0.5) - (b.press * 1.4);
    let r = btn_rect.expand2(Vec2::new(scale_delta * 1.2, scale_delta * 0.5));
    let bg = lerp_c(pal.track, pal.raised_hover, b.hover);
    paint_smooth_rect(ui.painter(), r, 8.0, bg);

    let cur_label = items.get(selected_idx).copied().unwrap_or("");
    ui.painter().text(
        Pos2::new(r.min.x + 10.0, r.center().y),
        Align2::LEFT_CENTER,
        cur_label,
        semibold_font(12.0),
        pal.text_primary,
    );

    let menu_open = st
        .origin_menu
        .as_ref()
        .is_some_and(|m| m.id == id && !m.closing);
    ease_approach(
        &mut st.chevron_open,
        if menu_open { 1.0 } else { 0.0 },
        18.0,
        dt,
        &mut st.needs_repaint,
    );
    let cx = r.max.x - 13.0;
    let cy = r.center().y;
    let dy = 1.8 * (1.0 - 2.0 * st.chevron_open);
    let chev_col = lerp_c(
        pal.text_muted,
        pal.text_primary,
        st.chevron_open.max(b.hover),
    );
    ui.painter().line_segment(
        [Pos2::new(cx - 3.6, cy - dy), Pos2::new(cx, cy + dy)],
        Stroke::new(1.5_f32, chev_col),
    );
    ui.painter().line_segment(
        [Pos2::new(cx, cy + dy), Pos2::new(cx + 3.6, cy - dy)],
        Stroke::new(1.5_f32, chev_col),
    );

    if resp.clicked() {
        if let Some(existing) = st.origin_menu.as_mut() {
            if existing.id == id && !existing.closing {
                existing.closing = true;
                return chosen;
            }
        }
        st.origin_menu = Some(OriginMenuState {
            id,
            origin: r,
            open_anim: 0.0,
            closing: false,
            hover_y: 0.0,
            hover_init: false,
            items: items.iter().map(|s| s.to_string()).collect(),
            selected_idx,
        });
        st.needs_repaint = true;
    }

    chosen
}

fn render_origin_menu_overlay(
    ctx: &Context,
    st: &mut UiState,
    shared_cfg: &Arc<Mutex<Option<Config>>>,
    pal: &Palette,
    dt: f32,
) {
    let Some(mut ms) = st.origin_menu.take() else {
        return;
    };

    if ms.closing {
        ms.open_anim = (ms.open_anim - dt / 0.14).max(0.0);
        if ms.open_anim <= 0.0 {
            return;
        }
    } else if ms.open_anim < 1.0 {
        ms.open_anim = (ms.open_anim + dt / 0.16).min(1.0);
    }
    if ms.open_anim < 1.0 || ms.closing {
        st.needs_repaint = true;
    }

    let eased = 1.0 - (1.0 - ms.open_anim).powi(3);
    let scale = 0.92 + 0.08 * eased;
    let alpha = (255.0 * eased).round() as u8;
    let item_h = 28.0;
    let item_gap = 2.0;
    let full_h = ms.items.len() as f32 * (item_h + item_gap) + 8.0;
    let max_menu_h = 218.0;
    let menu_w = ms.origin.width().max(168.0);
    let menu_h = full_h.min(max_menu_h) * scale;

    let screen = ctx.screen_rect();
    let pos = Pos2::new(
        ms.origin.min.x.min(screen.max.x - menu_w - 8.0),
        (ms.origin.max.y + 4.0).min(screen.max.y - menu_h - 8.0),
    );
    let menu_rect = Rect::from_min_size(pos, Vec2::new(menu_w, menu_h));

    let bg_menu = Color32::from_rgba_unmultiplied(pal.card.r(), pal.card.g(), pal.card.b(), alpha);
    let border_menu = lerp_c(pal.page, pal.card_border, eased);

    let mut close_menu = false;
    egui::Area::new(Id::new("origin_menu_overlay"))
        .order(Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            let p = ui.painter();
            paint_smooth_rect(
                p,
                menu_rect.translate(Vec2::new(0.0, 2.0)),
                10.0,
                pal.shadow_subtle,
            );
            paint_smooth_rect(
                p,
                menu_rect,
                10.0,
                Color32::from_rgba_unmultiplied(
                    border_menu.r(),
                    border_menu.g(),
                    border_menu.b(),
                    alpha,
                ),
            );
            paint_smooth_rect(p, menu_rect.shrink(1.0), 9.0, bg_menu);

            ui.set_clip_rect(menu_rect);
            ui.allocate_ui_with_layout(
                Vec2::new(menu_w, menu_h),
                egui::Layout::top_down(Align::Min),
                |ui| {
                    ui.spacing_mut().item_spacing.y = item_gap;
                    egui::ScrollArea::vertical()
                        .max_height(menu_h)
                        .show(ui, |ui| {
                            ui.add_space(4.0);
                            let mut active_target_y: Option<f32> = None;
                            let mut row_rects = Vec::with_capacity(ms.items.len());
                            let mut hovered_idx = None;
                            let mut clicked_idx = None;

                            for idx in 0..ms.items.len() {
                                let (r, resp) = ui.allocate_exact_size(
                                    Vec2::new(menu_w - 8.0, item_h),
                                    Sense::click(),
                                );
                                let r = r.translate(Vec2::new(4.0, 0.0));
                                if resp.hovered() {
                                    hovered_idx = Some(idx);
                                    active_target_y = Some(r.min.y);
                                } else if active_target_y.is_none() && idx == ms.selected_idx {
                                    active_target_y = Some(r.min.y);
                                }
                                if resp.clicked() {
                                    clicked_idx = Some(idx);
                                }
                                row_rects.push(r);
                            }

                            if let Some(ty) = active_target_y {
                                if !ms.hover_init {
                                    ms.hover_y = ty;
                                    ms.hover_init = true;
                                } else {
                                    ease_approach(
                                        &mut ms.hover_y,
                                        ty,
                                        24.0,
                                        dt,
                                        &mut st.needs_repaint,
                                    );
                                }
                                let hl = Rect::from_min_size(
                                    Pos2::new(row_rects[0].min.x, ms.hover_y),
                                    row_rects[0].size(),
                                );
                                let vel_skew = ((ty - ms.hover_y) * 0.25).clamp(-3.5, 3.5);
                                let hl_col = if hovered_idx.is_some() {
                                    pal.accent
                                } else {
                                    pal.track
                                };
                                paint_tilted_smooth_rect(ui.painter(), hl, 6.0, vel_skew, hl_col);
                            }

                            for (idx, lbl) in ms.items.iter().enumerate() {
                                let r = row_rects[idx];
                                let is_hov = hovered_idx == Some(idx);
                                let is_sel = idx == ms.selected_idx;
                                let fg = if is_hov {
                                    Color32::WHITE
                                } else {
                                    pal.text_primary
                                };
                                if is_sel {
                                    draw_check_icon(
                                        ui.painter(),
                                        Pos2::new(r.min.x + 11.0, r.center().y),
                                        fg,
                                    );
                                }
                                ui.painter().text(
                                    Pos2::new(r.min.x + 22.0, r.center().y),
                                    Align2::LEFT_CENTER,
                                    lbl,
                                    if is_sel {
                                        semibold_font(12.0)
                                    } else {
                                        regular_font(12.0)
                                    },
                                    fg,
                                );
                            }

                            if let Some(idx) = clicked_idx {
                                ms.selected_idx = idx;
                                if ms.id == Id::new("easing_pick") {
                                    if let Some(name) = EASING_NAMES.get(idx) {
                                        st.cfg.animation_style = (*name).to_string();
                                        push_cfg(st, shared_cfg, WM_GUI_APPLY);
                                    }
                                }
                                close_menu = true;
                            }
                            ui.add_space(4.0);
                        });
                },
            );
        });

    let hovered_menu = ctx.input(|i| i.pointer.hover_pos().is_some_and(|p| menu_rect.contains(p)));
    let esc_pressed = ctx.input(|i| i.key_pressed(Key::Escape));
    if esc_pressed
        || (ctx.input(|i| i.pointer.primary_pressed()) && !hovered_menu && ms.open_anim > 0.25)
    {
        ms.closing = true;
    }

    if !close_menu {
        st.origin_menu = Some(ms);
    }
}

fn push_cfg(st: &UiState, shared_cfg: &Arc<Mutex<Option<Config>>>, msg: u32) {
    if let Ok(mut g) = shared_cfg.lock() {
        *g = Some(st.cfg.clone());
    }
    unsafe {
        let _ = PostMessageW(st.host_hwnd, msg, WPARAM(0), LPARAM(0));
    }
}
