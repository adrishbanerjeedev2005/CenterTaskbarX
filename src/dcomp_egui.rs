use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::time::{Duration, Instant};

use egui::{
    Color32, Context, Event, FullOutput, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    TextureId, Vec2,
};
use windows::core::{s, Interface, PCWSTR};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer, ID3D11Device, ID3D11DeviceContext,
    ID3D11InputLayout, ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView,
    ID3D11SamplerState, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_INDEX_BUFFER, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_BIND_VERTEX_BUFFER, D3D11_BLEND_DESC,
    D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE, D3D11_BLEND_OP_ADD, D3D11_BUFFER_DESC,
    D3D11_COLOR_WRITE_ENABLE_ALL, D3D11_COMPARISON_ALWAYS, D3D11_CPU_ACCESS_WRITE,
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CULL_NONE, D3D11_FILL_SOLID,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_VERTEX_DATA,
    D3D11_MAPPED_SUBRESOURCE, D3D11_MAP_WRITE_DISCARD, D3D11_RASTERIZER_DESC,
    D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC, D3D11_SDK_VERSION, D3D11_SUBRESOURCE_DATA,
    D3D11_TEXTURE2D_DESC, D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC,
    D3D11_VIEWPORT,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::Dwm::DwmExtendFrameIntoClientArea;
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R32G32_FLOAT,
    DXGI_FORMAT_R32_UINT, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIDevice, IDXGIFactory2, IDXGISwapChain1, DXGI_PRESENT, DXGI_SCALING_STRETCH,
    DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_DISCARD,
    DXGI_USAGE_RENDER_TARGET_OUTPUT,
};
use windows::Win32::Graphics::Gdi::{
    CreateRoundRectRgn, DeleteObject, GetMonitorInfoW, GetStockObject, MonitorFromWindow,
    SetWindowRgn, BLACK_BRUSH, HBRUSH, MONITORINFO, MONITOR_DEFAULTTONEAREST,
    MONITOR_DEFAULTTOPRIMARY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, VK_CONTROL, VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect, GetCursorPos,
    GetWindow, GetWindowLongPtrW, GetWindowRect, IsIconic, IsWindowVisible, LoadCursorW,
    PeekMessageW, PostQuitMessage, RegisterClassW, SendMessageW, SetCursor, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, TranslateMessage, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW,
    GWLP_USERDATA, GW_HWNDNEXT, HTCAPTION, HTCLIENT, HTTRANSPARENT, ICON_BIG, ICON_SMALL,
    IDC_ARROW, MSG, PM_REMOVE, SC_KEYMENU, SIZE_MINIMIZED, SWP_NOACTIVATE, SWP_NOZORDER,
    SWP_SHOWWINDOW, SW_HIDE, SW_MINIMIZE, SW_SHOW, SW_SHOWNA, WM_CHAR, WM_CLOSE, WM_DESTROY,
    WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEHWHEEL,
    WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCCREATE, WM_NCHITTEST, WM_NCLBUTTONDOWN,
    WM_RBUTTONDOWN, WM_RBUTTONUP, WM_SETCURSOR, WM_SETICON, WM_SHOWWINDOW, WM_SIZE, WM_SYSCOMMAND,
    WM_WINDOWPOSCHANGED, WNDCLASSW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_NOREDIRECTIONBITMAP,
    WS_EX_TOOLWINDOW, WS_EX_TRANSPARENT, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};

use crate::win32::to_wide;

const HLSL_SRC: &str = r#"
cbuffer Constants : register(b0) {
    float2 screen_size;
    float2 _pad;
};

struct VSIn {
    float2 pos : POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

struct PSIn {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
    float4 col : COLOR0;
};

PSIn vs_main(VSIn input) {
    PSIn o;
    o.pos.x = (input.pos.x / screen_size.x) * 2.0 - 1.0;
    o.pos.y = 1.0 - (input.pos.y / screen_size.y) * 2.0;
    o.pos.z = 0.0;
    o.pos.w = 1.0;
    o.uv = input.uv;
    o.col = input.col;
    return o;
}

Texture2D tex0 : register(t0);
SamplerState samp0 : register(s0);

float4 ps_main(PSIn input) : SV_TARGET {
    float4 tex_col = tex0.Sample(samp0, input.uv);
    // egui vertex colors and font/image textures are already premultiplied sRGBA.
    return input.col * tex_col;
}
"#;

const SSAA_FACTOR: f32 = 2.0;

const COMPOSITE_HLSL_SRC: &str = r#"
cbuffer CompositeConstants : register(b0) {
    float2 win_size;
    float corner_radius;
    float border_width;
    float4 border_col;
    float4 glass_params; // x = win_alpha, y = rim_strength
};

struct CompVSOut {
    float4 pos : SV_POSITION;
    float2 uv  : TEXCOORD0;
};

CompVSOut vs_composite(uint id : SV_VertexID) {
    CompVSOut o;
    float2 uv = float2((id << 1) & 2, id & 2);
    o.pos = float4(uv * float2(2.0, -2.0) + float2(-1.0, 1.0), 0.0, 1.0);
    o.uv = uv;
    return o;
}

Texture2D tex0 : register(t0);
SamplerState samp0 : register(s0);

float sdRoundedBox(float2 p, float2 b, float r) {
    float2 q = abs(p) - b + r;
    return min(max(q.x, q.y), 0.0) + length(max(q, 0.0)) - r;
}

float4 ps_composite(CompVSOut input) : SV_TARGET {
    // 4-tap supersampled resolve from 2x SSAA offscreen texture (16x-32x effective AA)
    float2 d_uv = float2(0.25, 0.25) / win_size;
    float4 s0 = tex0.Sample(samp0, input.uv + float2(-d_uv.x, -d_uv.y));
    float4 s1 = tex0.Sample(samp0, input.uv + float2( d_uv.x, -d_uv.y));
    float4 s2 = tex0.Sample(samp0, input.uv + float2(-d_uv.x,  d_uv.y));
    float4 s3 = tex0.Sample(samp0, input.uv + float2( d_uv.x,  d_uv.y));
    float4 base = (s0 + s1 + s2 + s3) * 0.25;

    float2 half_size = win_size * 0.5;
    float2 p = input.pos.xy - half_size;
    float d = sdRoundedBox(p, half_size, corner_radius);

    float outer_alpha = smoothstep(-0.75, 0.75, -d);
    float inner_edge = smoothstep(-0.75, 0.75, -(d + border_width));
    float border_blend = saturate(1.0 - inner_edge) * border_col.a;

    // Subtle glass top specular rim fade
    float v_top = saturate(1.0 - input.uv.y * 2.1);
    float3 rgb = lerp(base.rgb, border_col.rgb, border_blend);
    rgb = saturate(rgb + glass_params.y * v_top * saturate(1.0 - inner_edge));

    float final_alpha = outer_alpha * glass_params.x;
    return float4(rgb * final_alpha, final_alpha);
}
"#;

#[repr(C)]
#[derive(Clone, Copy)]
struct GpuVertex {
    pos: [f32; 2],
    uv: [f32; 2],
    col: [u8; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ScreenConstants {
    screen_size: [f32; 2],
    _pad: [f32; 2],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct CompositeConstants {
    win_size: [f32; 2],
    corner_radius: f32,
    border_width: f32,
    border_col: [f32; 4],
    glass_params: [f32; 4],
}

struct WindowShared {
    events: Vec<Event>,
    pending_resize: Option<(u32, u32)>,
    should_quit: bool,
    scale: f32,
    last_pos: Pos2,
    corner_radius: f32,
    border_rgba: [f32; 4],
    glass_params: [f32; 4],
    backdrop_hwnd: HWND,
    bg_last_size: (i32, i32),
}

pub struct WindowActions {
    pub hwnd: HWND,
}

impl WindowActions {
    pub fn set_window_chrome(
        &self,
        corner_radius_logical: f32,
        border_col: Color32,
        win_alpha: f32,
        top_rim: f32,
    ) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut WindowShared;
            if !ptr.is_null() {
                (*ptr).corner_radius = corner_radius_logical.max(0.0);
                let a = border_col.a() as f32 / 255.0;
                // Undo premultiplied rgb for unmultiplied border blending inside SDF composite pass
                let inv_a = if a > 0.001 { 1.0 / a } else { 1.0 };
                (*ptr).border_rgba = [
                    (border_col.r() as f32 / 255.0 * inv_a).clamp(0.0, 1.0),
                    (border_col.g() as f32 / 255.0 * inv_a).clamp(0.0, 1.0),
                    (border_col.b() as f32 / 255.0 * inv_a).clamp(0.0, 1.0),
                    a,
                ];
                (*ptr).glass_params =
                    [win_alpha.clamp(0.5, 1.0), top_rim.clamp(0.0, 1.0), 0.0, 0.0];
            }
        }
    }
    pub fn start_drag(&self) {
        unsafe {
            let _ = ReleaseCapture();
            let _ = SendMessageW(
                self.hwnd,
                WM_NCLBUTTONDOWN,
                WPARAM(HTCAPTION as usize),
                LPARAM(0),
            );
            // Modal caption drag consumes WM_LBUTTONUP; release pointer state in egui cleanly.
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut WindowShared;
            if !ptr.is_null() {
                (*ptr).events.push(Event::PointerButton {
                    pos: (*ptr).last_pos,
                    button: PointerButton::Primary,
                    pressed: false,
                    modifiers: current_modifiers(),
                });
            }
        }
    }

    pub fn minimize(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_MINIMIZE);
        }
    }

    pub fn close(&self) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut WindowShared;
            if !ptr.is_null() {
                (*ptr).should_quit = true;
                if !(*ptr).backdrop_hwnd.is_invalid() {
                    let _ = ShowWindow((*ptr).backdrop_hwnd, SW_HIDE);
                }
            }
            PostQuitMessage(0);
        }
    }
}

pub fn run_liquid_window(
    title: &str,
    width: i32,
    height: i32,
    on_init: impl FnOnce(&Context),
    mut on_frame: impl FnMut(&Context, &WindowActions, f32) -> bool,
) -> windows::core::Result<()> {
    unsafe {
        let hinstance = GetModuleHandleW(PCWSTR::null())?;
        let class_name = to_wide("CenterTaskBarX_SettingsWindow");

        let shared = Box::new(WindowShared {
            events: Vec::new(),
            pending_resize: None,
            should_quit: false,
            scale: 1.0,
            last_pos: Pos2::ZERO,
            corner_radius: 16.0,
            border_rgba: [1.0, 1.0, 1.0, 0.08],
            glass_params: [0.95, 0.12, 0.0, 0.0],
            backdrop_hwnd: HWND::default(),
            bg_last_size: (0, 0),
        });
        let shared_ptr = Box::into_raw(shared);

        let bg_class_name = to_wide("CenterTaskBarX_GlassBackdrop");
        let bg_wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(backdrop_wnd_proc),
            hInstance: hinstance.into(),
            hbrBackground: HBRUSH(GetStockObject(BLACK_BRUSH).0),
            lpszClassName: PCWSTR(bg_class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&bg_wc);

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(liquid_wnd_proc),
            hInstance: hinstance.into(),
            hIcon: crate::tray::load_app_icon(false),
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
            ..Default::default()
        };
        RegisterClassW(&wc);

        let title_w = to_wide(title);
        let hwnd = CreateWindowExW(
            WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW,
            PCWSTR(class_name.as_ptr()),
            PCWSTR(title_w.as_ptr()),
            WS_POPUP | WS_MINIMIZEBOX | WS_SYSMENU,
            0,
            0,
            width,
            height,
            None,
            None,
            hinstance,
            Some(shared_ptr as *const c_void),
        )?;
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            WPARAM(ICON_BIG as usize),
            LPARAM(crate::tray::load_app_icon(false).0 as isize),
        );
        let _ = SendMessageW(
            hwnd,
            WM_SETICON,
            WPARAM(ICON_SMALL as usize),
            LPARAM(crate::tray::load_app_icon(true).0 as isize),
        );

        let dpi = GetDpiForWindow(hwnd).max(96) as f32;
        let scale = dpi / 96.0;
        (*shared_ptr).scale = scale;

        let scaled_w = (width as f32 * scale).round() as i32;
        let scaled_h = (height as f32 * scale).round() as i32;

        // Center cleanly inside primary monitor work area.
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTOPRIMARY);
        let mut mi = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        let (wx, wy) = if GetMonitorInfoW(mon, &mut mi).as_bool() {
            let work = mi.rcWork;
            (
                work.left + ((work.right - work.left) - scaled_w) / 2,
                work.top + ((work.bottom - work.top) - scaled_h) / 2,
            )
        } else {
            (120, 120)
        };

        let _ = SetWindowPos(
            hwnd,
            HWND::default(),
            wx,
            wy,
            scaled_w,
            scaled_h,
            SWP_NOZORDER,
        );

        // Create a companion non-activating glass blur backdrop window strictly inset 2px
        // inside our 16px analytical SDF boundary so frosted blur stays clipped cleanly.
        let inset = (2.0 * scale).round().max(2.0) as i32;
        let bg_w = (scaled_w - inset * 2).max(4);
        let bg_h = (scaled_h - inset * 2).max(4);
        let backdrop_hwnd = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
            PCWSTR(bg_class_name.as_ptr()),
            PCWSTR::null(),
            WS_POPUP,
            wx + inset,
            wy + inset,
            bg_w,
            bg_h,
            None,
            None,
            hinstance,
            None,
        )?;
        let full_glass = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = DwmExtendFrameIntoClientArea(backdrop_hwnd, &full_glass);
        crate::styler::enable_window_blur(backdrop_hwnd, 0x0000_0000);
        apply_backdrop_region(backdrop_hwnd, bg_w, bg_h, 16.0, scale);
        (*shared_ptr).backdrop_hwnd = backdrop_hwnd;
        (*shared_ptr).bg_last_size = (bg_w, bg_h);

        let render_scale = scale * SSAA_FACTOR;
        let mut renderer = D3D11DCompRenderer::new(hwnd, scaled_w as u32, scaled_h as u32)?;
        let ctx = Context::default();
        ctx.set_pixels_per_point(render_scale);
        ctx.tessellation_options_mut(|o| {
            o.feathering = false;
            o.bezier_tolerance = 0.015;
            o.round_text_to_pixels = true;
        });
        on_init(&ctx);
        let actions = WindowActions { hwnd };

        let _ = ShowWindow(backdrop_hwnd, SW_SHOWNA);
        let _ = ShowWindow(hwnd, SW_SHOW);
        sync_backdrop_hwnd(hwnd, shared_ptr);

        let start_time = Instant::now();
        let mut last_frame = Instant::now();
        let mut msg = MSG::default();
        let mut pointer_inside = false;

        loop {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == windows::Win32::UI::WindowsAndMessaging::WM_QUIT {
                    (*shared_ptr).should_quit = true;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            if (*shared_ptr).should_quit {
                break;
            }

            if IsIconic(hwnd).as_bool() {
                std::thread::sleep(Duration::from_millis(25));
                last_frame = Instant::now();
                continue;
            }

            if let Some((rw, rh)) = (*shared_ptr).pending_resize.take() {
                if rw > 0 && rh > 0 {
                    renderer.resize(rw, rh)?;
                }
            }

            // Detect pointer leaving window bounds cleanly so hover states never linger.
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            let mut pt = POINT::default();
            if GetCursorPos(&mut pt).is_ok() {
                let inside_now =
                    pt.x >= wr.left && pt.x < wr.right && pt.y >= wr.top && pt.y < wr.bottom;
                if pointer_inside && !inside_now {
                    (*shared_ptr).events.push(Event::PointerGone);
                }
                pointer_inside = inside_now;
            }

            let frame_start = Instant::now();
            let dt = (frame_start - last_frame).as_secs_f32().clamp(0.001, 0.05);
            last_frame = frame_start;

            let mut client_rect = RECT::default();
            let _ = GetClientRect(hwnd, &mut client_rect);
            let cw = (client_rect.right - client_rect.left).max(1) as f32;
            let ch = (client_rect.bottom - client_rect.top).max(1) as f32;

            let raw_input = RawInput {
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    Vec2::new(cw / scale, ch / scale),
                )),
                time: Some(start_time.elapsed().as_secs_f64()),
                modifiers: current_modifiers(),
                events: std::mem::take(&mut (*shared_ptr).events),
                ..Default::default()
            };

            let mut keep_running = true;
            let full_output: FullOutput = ctx.run(raw_input, |ctx| {
                keep_running = on_frame(ctx, &actions, dt);
            });

            if !keep_running || (*shared_ptr).should_quit {
                break;
            }

            let clipped_primitives = ctx.tessellate(full_output.shapes, render_scale);
            let corner_radius_px = (*shared_ptr).corner_radius * scale;
            let border_rgba = (*shared_ptr).border_rgba;
            let glass_params = (*shared_ptr).glass_params;
            renderer.render(
                cw,
                ch,
                scale,
                render_scale,
                corner_radius_px,
                border_rgba,
                glass_params,
                &full_output.textures_delta,
                &clipped_primitives,
            )?;

            let needs_repaint = full_output
                .viewport_output
                .values()
                .any(|v| v.repaint_delay <= Duration::from_millis(4));

            let elapsed = frame_start.elapsed();
            if !needs_repaint {
                std::thread::sleep(Duration::from_millis(10));
            } else if elapsed < Duration::from_millis(4) {
                std::thread::sleep(Duration::from_millis(4) - elapsed);
            }
        }

        if !(*shared_ptr).backdrop_hwnd.is_invalid() {
            let _ = DestroyWindow((*shared_ptr).backdrop_hwnd);
        }
        let _ = DestroyWindow(hwnd);
        let _ = Box::from_raw(shared_ptr);
        let _ = MonitorFromWindow(HWND::default(), MONITOR_DEFAULTTONEAREST);
        Ok(())
    }
}

unsafe fn apply_backdrop_region(bg_hwnd: HWND, w: i32, h: i32, corner_radius: f32, scale: f32) {
    let inset = (2.0 * scale).round().max(2.0);
    let r_dia = (((corner_radius * scale) - inset).max(2.0) * 2.0).round() as i32;
    let rgn = CreateRoundRectRgn(0, 0, w, h, r_dia, r_dia);
    if !rgn.is_invalid() && SetWindowRgn(bg_hwnd, rgn, true) == 0 {
        let _ = DeleteObject(rgn);
    }
}

unsafe fn sync_backdrop_hwnd(hwnd: HWND, ptr: *mut WindowShared) {
    if ptr.is_null() {
        return;
    }
    let bg = (*ptr).backdrop_hwnd;
    if bg.is_invalid() {
        return;
    }
    if IsIconic(hwnd).as_bool() || !IsWindowVisible(hwnd).as_bool() {
        let _ = ShowWindow(bg, SW_HIDE);
        return;
    }
    let mut rc = RECT::default();
    if GetWindowRect(hwnd, &mut rc).is_err() {
        return;
    }
    let s = (*ptr).scale.max(0.5);
    let inset = (2.0 * s).round().max(2.0) as i32;
    let bg_w = ((rc.right - rc.left) - inset * 2).max(4);
    let bg_h = ((rc.bottom - rc.top) - inset * 2).max(4);
    if (*ptr).bg_last_size != (bg_w, bg_h) {
        apply_backdrop_region(bg, bg_w, bg_h, (*ptr).corner_radius, s);
        (*ptr).bg_last_size = (bg_w, bg_h);
    }
    let want_x = rc.left + inset;
    let want_y = rc.top + inset;
    let mut bg_rc = RECT::default();
    let same_pos = GetWindowRect(bg, &mut bg_rc).is_ok()
        && bg_rc.left == want_x
        && bg_rc.top == want_y
        && (bg_rc.right - bg_rc.left) == bg_w
        && (bg_rc.bottom - bg_rc.top) == bg_h;
    let same_z = GetWindow(hwnd, GW_HWNDNEXT).is_ok_and(|next| next == bg);
    if same_pos && same_z && IsWindowVisible(bg).as_bool() {
        return;
    }
    let _ = SetWindowPos(
        bg,
        hwnd,
        want_x,
        want_y,
        bg_w,
        bg_h,
        SWP_NOACTIVATE | SWP_SHOWWINDOW,
    );
}

unsafe extern "system" fn backdrop_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCHITTEST => LRESULT(HTTRANSPARENT as isize),
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn current_modifiers() -> Modifiers {
    Modifiers {
        alt: GetKeyState(VK_MENU.0 as i32) < 0,
        ctrl: GetKeyState(VK_CONTROL.0 as i32) < 0,
        shift: GetKeyState(VK_SHIFT.0 as i32) < 0,
        mac_cmd: false,
        command: GetKeyState(VK_CONTROL.0 as i32) < 0,
    }
}

unsafe extern "system" fn liquid_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam.0 as *const CREATESTRUCTW);
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }

    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowShared;

    match msg {
        WM_NCCALCSIZE if wparam.0 == 1 => LRESULT(0),
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as i32 == HTCLIENT as i32 {
                if let Ok(cur) = LoadCursorW(None, IDC_ARROW) {
                    SetCursor(cur);
                }
                return LRESULT(1);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_NCHITTEST => LRESULT(HTCLIENT as isize),
        WM_SYSCOMMAND if (wparam.0 & 0xFFF0) == SC_KEYMENU as usize => LRESULT(0),
        WM_SIZE if wparam.0 != SIZE_MINIMIZED as usize => {
            if !ptr.is_null() {
                let w = (lparam.0 & 0xFFFF) as u32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                (*ptr).pending_resize = Some((w, h));
                sync_backdrop_hwnd(hwnd, ptr);
            }
            LRESULT(0)
        }
        WM_SIZE | WM_SHOWWINDOW | WM_WINDOWPOSCHANGED => {
            sync_backdrop_hwnd(hwnd, ptr);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_CLOSE | WM_DESTROY => {
            if !ptr.is_null() {
                (*ptr).should_quit = true;
                if !(*ptr).backdrop_hwnd.is_invalid() {
                    let _ = ShowWindow((*ptr).backdrop_hwnd, SW_HIDE);
                }
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK | WM_RBUTTONDOWN
        | WM_RBUTTONUP | WM_MOUSEWHEEL | WM_MOUSEHWHEEL | WM_CHAR | WM_KEYDOWN | WM_KEYUP => {
            if !ptr.is_null() {
                let s = (*ptr).scale.max(0.5);
                let px = (lparam.0 & 0xFFFF) as i16 as f32 / s;
                let py = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32 / s;
                let pos = Pos2::new(px, py);
                if matches!(
                    msg,
                    WM_MOUSEMOVE | WM_LBUTTONDOWN | WM_LBUTTONUP | WM_LBUTTONDBLCLK
                ) {
                    (*ptr).last_pos = pos;
                }
                let mods = current_modifiers();
                match msg {
                    WM_MOUSEMOVE => (*ptr).events.push(Event::PointerMoved(pos)),
                    WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => (*ptr).events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: mods,
                    }),
                    WM_LBUTTONUP => (*ptr).events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: mods,
                    }),
                    WM_RBUTTONDOWN => (*ptr).events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed: true,
                        modifiers: mods,
                    }),
                    WM_RBUTTONUP => (*ptr).events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed: false,
                        modifiers: mods,
                    }),
                    WM_MOUSEWHEEL => {
                        let delta = ((wparam.0 >> 16) as i16 as f32) / 120.0 * 42.0;
                        (*ptr).events.push(Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: Vec2::new(0.0, delta),
                            modifiers: mods,
                        });
                    }
                    WM_MOUSEHWHEEL => {
                        let delta = ((wparam.0 >> 16) as i16 as f32) / 120.0 * 42.0;
                        (*ptr).events.push(Event::MouseWheel {
                            unit: egui::MouseWheelUnit::Point,
                            delta: Vec2::new(delta, 0.0),
                            modifiers: mods,
                        });
                    }
                    WM_CHAR => {
                        if let Some(ch) = char::from_u32(wparam.0 as u32) {
                            if !ch.is_control() {
                                (*ptr).events.push(Event::Text(ch.to_string()));
                            }
                        }
                    }
                    WM_KEYDOWN | WM_KEYUP => {
                        if let Some(key) = vk_to_egui_key(wparam.0 as u32) {
                            (*ptr).events.push(Event::Key {
                                key,
                                physical_key: Some(key),
                                pressed: msg == WM_KEYDOWN,
                                repeat: false,
                                modifiers: mods,
                            });
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn vk_to_egui_key(vk: u32) -> Option<Key> {
    match vk {
        0x08 => Some(Key::Backspace),
        0x09 => Some(Key::Tab),
        0x0D => Some(Key::Enter),
        0x1B => Some(Key::Escape),
        0x20 => Some(Key::Space),
        0x25 => Some(Key::ArrowLeft),
        0x26 => Some(Key::ArrowUp),
        0x27 => Some(Key::ArrowRight),
        0x28 => Some(Key::ArrowDown),
        0x2E => Some(Key::Delete),
        _ => None,
    }
}

struct D3D11DCompRenderer {
    device: ID3D11Device,
    ctx: ID3D11DeviceContext,
    swap_chain: IDXGISwapChain1,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    msaa_count: u32,
    rtv: Option<ID3D11RenderTargetView>,
    msaa_tex: Option<ID3D11Texture2D>,
    msaa_rtv: Option<ID3D11RenderTargetView>,
    offscreen_tex: Option<ID3D11Texture2D>,
    offscreen_rtv: Option<ID3D11RenderTargetView>,
    offscreen_srv: Option<ID3D11ShaderResourceView>,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    vs_comp: ID3D11VertexShader,
    ps_comp: ID3D11PixelShader,
    layout: ID3D11InputLayout,
    cb: ID3D11Buffer,
    cb_comp: ID3D11Buffer,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    raster_full: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    textures: HashMap<TextureId, (ID3D11Texture2D, ID3D11ShaderResourceView)>,
}

impl D3D11DCompRenderer {
    unsafe fn new(hwnd: HWND, width: u32, height: u32) -> windows::core::Result<Self> {
        let mut device: Option<ID3D11Device> = None;
        let mut ctx: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&[D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut ctx),
        )?;
        let device = device.unwrap();
        let ctx = ctx.unwrap();

        let dxgi_device: IDXGIDevice = device.cast()?;
        let adapter = dxgi_device.GetAdapter()?;
        let factory: IDXGIFactory2 = adapter.GetParent()?;

        let sc_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width.max(1),
            Height: height.max(1),
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swap_chain = factory.CreateSwapChainForComposition(&device, &sc_desc, None)?;

        let dcomp_device: IDCompositionDevice = DCompositionCreateDevice(&dxgi_device)?;
        let dcomp_target = dcomp_device.CreateTargetForHwnd(hwnd, true)?;
        let dcomp_visual = dcomp_device.CreateVisual()?;
        dcomp_visual.SetContent(&swap_chain)?;
        dcomp_target.SetRoot(&dcomp_visual)?;
        dcomp_device.Commit()?;

        let mut vs_blob = None;
        D3DCompile(
            HLSL_SRC.as_ptr() as *const _,
            HLSL_SRC.len(),
            None,
            None,
            None,
            s!("vs_main"),
            s!("vs_4_0"),
            0,
            0,
            &mut vs_blob,
            None,
        )?;
        let vs_blob = vs_blob.unwrap();
        let vs_bytes = std::slice::from_raw_parts(
            vs_blob.GetBufferPointer() as *const u8,
            vs_blob.GetBufferSize(),
        );
        let mut vs = None;
        device.CreateVertexShader(vs_bytes, None, Some(&mut vs))?;
        let vs = vs.unwrap();

        let mut ps_blob = None;
        D3DCompile(
            HLSL_SRC.as_ptr() as *const _,
            HLSL_SRC.len(),
            None,
            None,
            None,
            s!("ps_main"),
            s!("ps_4_0"),
            0,
            0,
            &mut ps_blob,
            None,
        )?;
        let ps_blob = ps_blob.unwrap();
        let ps_bytes = std::slice::from_raw_parts(
            ps_blob.GetBufferPointer() as *const u8,
            ps_blob.GetBufferSize(),
        );
        let mut ps = None;
        device.CreatePixelShader(ps_bytes, None, Some(&mut ps))?;
        let ps = ps.unwrap();

        let elems = [
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("POSITION"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 0,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("TEXCOORD"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R32G32_FLOAT,
                InputSlot: 0,
                AlignedByteOffset: 8,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
            D3D11_INPUT_ELEMENT_DESC {
                SemanticName: s!("COLOR"),
                SemanticIndex: 0,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                InputSlot: 0,
                AlignedByteOffset: 16,
                InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
                InstanceDataStepRate: 0,
            },
        ];
        let mut layout = None;
        device.CreateInputLayout(&elems, vs_bytes, Some(&mut layout))?;
        let layout = layout.unwrap();

        let cb_desc = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<ScreenConstants>() as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut cb = None;
        device.CreateBuffer(&cb_desc, None, Some(&mut cb))?;
        let cb = cb.unwrap();

        let blend_desc = D3D11_BLEND_DESC {
            AlphaToCoverageEnable: false.into(),
            IndependentBlendEnable: false.into(),
            RenderTarget: [
                D3D11_RENDER_TARGET_BLEND_DESC {
                    BlendEnable: true.into(),
                    SrcBlend: D3D11_BLEND_ONE,
                    DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
                    BlendOp: D3D11_BLEND_OP_ADD,
                    SrcBlendAlpha: D3D11_BLEND_ONE,
                    DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
                    BlendOpAlpha: D3D11_BLEND_OP_ADD,
                    RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                },
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
                Default::default(),
            ],
        };
        let mut blend = None;
        device.CreateBlendState(&blend_desc, Some(&mut blend))?;
        let blend = blend.unwrap();

        let rast_desc = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            ScissorEnable: true.into(),
            DepthClipEnable: true.into(),
            MultisampleEnable: true.into(),
            ..Default::default()
        };
        let mut raster = None;
        device.CreateRasterizerState(&rast_desc, Some(&mut raster))?;
        let raster = raster.unwrap();

        let samp_desc = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_ALWAYS,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        let mut sampler = None;
        device.CreateSamplerState(&samp_desc, Some(&mut sampler))?;
        let sampler = sampler.unwrap();

        let mut vs_comp_blob = None;
        D3DCompile(
            COMPOSITE_HLSL_SRC.as_ptr() as *const _,
            COMPOSITE_HLSL_SRC.len(),
            None,
            None,
            None,
            s!("vs_composite"),
            s!("vs_4_0"),
            0,
            0,
            &mut vs_comp_blob,
            None,
        )?;
        let vs_comp_blob = vs_comp_blob.unwrap();
        let vs_comp_bytes = std::slice::from_raw_parts(
            vs_comp_blob.GetBufferPointer() as *const u8,
            vs_comp_blob.GetBufferSize(),
        );
        let mut vs_comp = None;
        device.CreateVertexShader(vs_comp_bytes, None, Some(&mut vs_comp))?;
        let vs_comp = vs_comp.unwrap();

        let mut ps_comp_blob = None;
        D3DCompile(
            COMPOSITE_HLSL_SRC.as_ptr() as *const _,
            COMPOSITE_HLSL_SRC.len(),
            None,
            None,
            None,
            s!("ps_composite"),
            s!("ps_4_0"),
            0,
            0,
            &mut ps_comp_blob,
            None,
        )?;
        let ps_comp_blob = ps_comp_blob.unwrap();
        let ps_comp_bytes = std::slice::from_raw_parts(
            ps_comp_blob.GetBufferPointer() as *const u8,
            ps_comp_blob.GetBufferSize(),
        );
        let mut ps_comp = None;
        device.CreatePixelShader(ps_comp_bytes, None, Some(&mut ps_comp))?;
        let ps_comp = ps_comp.unwrap();

        let cb_comp_desc = D3D11_BUFFER_DESC {
            ByteWidth: size_of::<CompositeConstants>() as u32,
            Usage: D3D11_USAGE_DYNAMIC,
            BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
            CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
            ..Default::default()
        };
        let mut cb_comp = None;
        device.CreateBuffer(&cb_comp_desc, None, Some(&mut cb_comp))?;
        let cb_comp = cb_comp.unwrap();

        let rast_full_desc = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            ScissorEnable: false.into(),
            DepthClipEnable: true.into(),
            ..Default::default()
        };
        let mut raster_full = None;
        device.CreateRasterizerState(&rast_full_desc, Some(&mut raster_full))?;
        let raster_full = raster_full.unwrap();

        let mut msaa_count = 1u32;
        for &c in &[8u32, 4, 2] {
            if let Ok(q) = device.CheckMultisampleQualityLevels(DXGI_FORMAT_B8G8R8A8_UNORM, c) {
                if q > 0 {
                    msaa_count = c;
                    break;
                }
            }
        }

        let mut this = Self {
            device,
            ctx,
            swap_chain,
            dcomp_device,
            _dcomp_target: dcomp_target,
            _dcomp_visual: dcomp_visual,
            msaa_count,
            rtv: None,
            msaa_tex: None,
            msaa_rtv: None,
            offscreen_tex: None,
            offscreen_rtv: None,
            offscreen_srv: None,
            vs,
            ps,
            vs_comp,
            ps_comp,
            layout,
            cb,
            cb_comp,
            blend,
            raster,
            raster_full,
            sampler,
            textures: HashMap::new(),
        };
        this.create_targets(width, height)?;
        Ok(this)
    }

    unsafe fn create_targets(&mut self, width: u32, height: u32) -> windows::core::Result<()> {
        let back_buffer: ID3D11Texture2D = self.swap_chain.GetBuffer(0)?;
        let mut rtv = None;
        self.device
            .CreateRenderTargetView(&back_buffer, None, Some(&mut rtv))?;
        self.rtv = rtv;

        let ss_w = ((width.max(1) as f32) * SSAA_FACTOR).round() as u32;
        let ss_h = ((height.max(1) as f32) * SSAA_FACTOR).round() as u32;

        if self.msaa_count > 1 {
            let msaa_desc = D3D11_TEXTURE2D_DESC {
                Width: ss_w,
                Height: ss_h,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: self.msaa_count,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let mut m_tex = None;
            self.device
                .CreateTexture2D(&msaa_desc, None, Some(&mut m_tex))?;
            let m_tex = m_tex.unwrap();
            let mut m_rtv = None;
            self.device
                .CreateRenderTargetView(&m_tex, None, Some(&mut m_rtv))?;
            self.msaa_tex = Some(m_tex);
            self.msaa_rtv = m_rtv;
        }

        let tex_desc = D3D11_TEXTURE2D_DESC {
            Width: ss_w,
            Height: ss_h,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            ..Default::default()
        };
        let mut off_tex = None;
        self.device
            .CreateTexture2D(&tex_desc, None, Some(&mut off_tex))?;
        let off_tex = off_tex.unwrap();

        let mut off_rtv = None;
        self.device
            .CreateRenderTargetView(&off_tex, None, Some(&mut off_rtv))?;
        let mut off_srv = None;
        self.device
            .CreateShaderResourceView(&off_tex, None, Some(&mut off_srv))?;

        self.offscreen_tex = Some(off_tex);
        self.offscreen_rtv = off_rtv;
        self.offscreen_srv = off_srv;
        Ok(())
    }

    unsafe fn resize(&mut self, width: u32, height: u32) -> windows::core::Result<()> {
        self.rtv = None;
        self.msaa_rtv = None;
        self.msaa_tex = None;
        self.offscreen_rtv = None;
        self.offscreen_srv = None;
        self.offscreen_tex = None;
        self.swap_chain.ResizeBuffers(
            2,
            width.max(1),
            height.max(1),
            DXGI_FORMAT_B8G8R8A8_UNORM,
            DXGI_SWAP_CHAIN_FLAG(0),
        )?;
        self.create_targets(width, height)?;
        self.dcomp_device.Commit()?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render(
        &mut self,
        width_px: f32,
        height_px: f32,
        scale: f32,
        render_scale: f32,
        corner_radius_px: f32,
        border_col: [f32; 4],
        glass_params: [f32; 4],
        delta: &egui::TexturesDelta,
        primitives: &[egui::ClippedPrimitive],
    ) -> windows::core::Result<()> {
        for (id, image_delta) in &delta.set {
            self.update_texture(*id, image_delta)?;
        }

        let Some(rtv) = self.rtv.as_ref() else {
            return Ok(());
        };
        let Some(off_tex) = self.offscreen_tex.as_ref() else {
            return Ok(());
        };
        let Some(off_rtv) = self.offscreen_rtv.as_ref() else {
            return Ok(());
        };
        let Some(off_srv) = self.offscreen_srv.as_ref() else {
            return Ok(());
        };

        // Pass 1: Render UI at 2x SSAA + MSAA into offscreen target
        let active_rtv = self.msaa_rtv.as_ref().unwrap_or(off_rtv);
        self.ctx.PSSetShaderResources(0, Some(&[None]));
        self.ctx
            .OMSetRenderTargets(Some(&[Some(active_rtv.clone())]), None);
        self.ctx
            .ClearRenderTargetView(active_rtv, &[0.0, 0.0, 0.0, 0.0]);

        let vp_ss = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: width_px * SSAA_FACTOR,
            Height: height_px * SSAA_FACTOR,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        self.ctx.RSSetViewports(Some(&[vp_ss]));

        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx
            .Map(&self.cb, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))?;
        let cdata = ScreenConstants {
            screen_size: [width_px / scale, height_px / scale],
            _pad: [0.0, 0.0],
        };
        std::ptr::copy_nonoverlapping(&cdata, mapped.pData as *mut ScreenConstants, 1);
        self.ctx.Unmap(&self.cb, 0);

        self.ctx.IASetInputLayout(&self.layout);
        self.ctx
            .IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.ctx.VSSetShader(&self.vs, None);
        self.ctx
            .VSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
        self.ctx.PSSetShader(&self.ps, None);
        self.ctx
            .PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
        self.ctx.OMSetBlendState(&self.blend, None, 0xFFFF_FFFF);
        self.ctx.RSSetState(&self.raster);

        for prim in primitives {
            let egui::epaint::Primitive::Mesh(mesh) = &prim.primitive else {
                continue;
            };
            if mesh.vertices.is_empty() || mesh.indices.is_empty() {
                continue;
            }
            let Some((_, srv)) = self.textures.get(&mesh.texture_id) else {
                continue;
            };

            let verts: Vec<GpuVertex> = mesh
                .vertices
                .iter()
                .map(|v| {
                    let c: Color32 = v.color;
                    GpuVertex {
                        pos: [v.pos.x, v.pos.y],
                        uv: [v.uv.x, v.uv.y],
                        col: [c.r(), c.g(), c.b(), c.a()],
                    }
                })
                .collect();

            let vb_desc = D3D11_BUFFER_DESC {
                ByteWidth: (verts.len() * size_of::<GpuVertex>()) as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_VERTEX_BUFFER.0 as u32,
                ..Default::default()
            };
            let vb_data = D3D11_SUBRESOURCE_DATA {
                pSysMem: verts.as_ptr() as *const _,
                ..Default::default()
            };
            let mut vb = None;
            self.device
                .CreateBuffer(&vb_desc, Some(&vb_data), Some(&mut vb))?;
            let vb = vb.unwrap();

            let ib_desc = D3D11_BUFFER_DESC {
                ByteWidth: (mesh.indices.len() * size_of::<u32>()) as u32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_INDEX_BUFFER.0 as u32,
                ..Default::default()
            };
            let ib_data = D3D11_SUBRESOURCE_DATA {
                pSysMem: mesh.indices.as_ptr() as *const _,
                ..Default::default()
            };
            let mut ib = None;
            self.device
                .CreateBuffer(&ib_desc, Some(&ib_data), Some(&mut ib))?;
            let ib = ib.unwrap();

            let scissor = RECT {
                left: (prim.clip_rect.min.x * render_scale).round() as i32,
                top: (prim.clip_rect.min.y * render_scale).round() as i32,
                right: (prim.clip_rect.max.x * render_scale).round() as i32,
                bottom: (prim.clip_rect.max.y * render_scale).round() as i32,
            };
            self.ctx.RSSetScissorRects(Some(&[scissor]));
            self.ctx.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
            self.ctx.IASetVertexBuffers(
                0,
                1,
                Some(&Some(vb)),
                Some(&(size_of::<GpuVertex>() as u32)),
                Some(&0),
            );
            self.ctx.IASetIndexBuffer(&ib, DXGI_FORMAT_R32_UINT, 0);
            self.ctx.DrawIndexed(mesh.indices.len() as u32, 0, 0);
        }

        if let Some(m_tex) = self.msaa_tex.as_ref() {
            self.ctx.OMSetRenderTargets(None, None);
            self.ctx
                .ResolveSubresource(off_tex, 0, m_tex, 0, DXGI_FORMAT_B8G8R8A8_UNORM);
        }

        // Pass 2: 4-tap SSAA resolve + SDF rounded-corner window mask + glass specular rim onto 1x swapchain
        let vp_1x = D3D11_VIEWPORT {
            TopLeftX: 0.0,
            TopLeftY: 0.0,
            Width: width_px,
            Height: height_px,
            MinDepth: 0.0,
            MaxDepth: 1.0,
        };
        self.ctx.RSSetViewports(Some(&[vp_1x]));
        self.ctx
            .OMSetRenderTargets(Some(&[Some(rtv.clone())]), None);
        self.ctx.ClearRenderTargetView(rtv, &[0.0, 0.0, 0.0, 0.0]);

        let mut comp_mapped = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx.Map(
            &self.cb_comp,
            0,
            D3D11_MAP_WRITE_DISCARD,
            0,
            Some(&mut comp_mapped),
        )?;
        let comp_data = CompositeConstants {
            win_size: [width_px, height_px],
            corner_radius: corner_radius_px,
            border_width: scale.max(1.0),
            border_col,
            glass_params,
        };
        std::ptr::copy_nonoverlapping(&comp_data, comp_mapped.pData as *mut CompositeConstants, 1);
        self.ctx.Unmap(&self.cb_comp, 0);

        self.ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
        self.ctx.RSSetState(&self.raster_full);
        self.ctx.IASetInputLayout(None);
        self.ctx
            .IASetPrimitiveTopology(D3D11_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        self.ctx.VSSetShader(&self.vs_comp, None);
        self.ctx.PSSetShader(&self.ps_comp, None);
        self.ctx
            .PSSetConstantBuffers(0, Some(&[Some(self.cb_comp.clone())]));
        self.ctx
            .PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
        self.ctx
            .PSSetShaderResources(0, Some(&[Some(off_srv.clone())]));
        self.ctx.Draw(3, 0);
        self.ctx.PSSetShaderResources(0, Some(&[None]));

        let _ = self.swap_chain.Present(1, DXGI_PRESENT(0));
        self.dcomp_device.Commit()?;

        for id in &delta.free {
            self.textures.remove(id);
        }

        Ok(())
    }

    unsafe fn update_texture(
        &mut self,
        id: TextureId,
        delta: &egui::epaint::ImageDelta,
    ) -> windows::core::Result<()> {
        let pixels: Vec<u8> = match &delta.image {
            egui::ImageData::Color(img) => img
                .pixels
                .iter()
                .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
                .collect(),
            egui::ImageData::Font(img) => img
                .srgba_pixels(None)
                .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
                .collect(),
        };

        let [w, h] = delta.image.size();
        if let Some(pos) = delta.pos {
            if let Some((tex, _)) = self.textures.get(&id) {
                let box_region = windows::Win32::Graphics::Direct3D11::D3D11_BOX {
                    left: pos[0] as u32,
                    top: pos[1] as u32,
                    front: 0,
                    right: (pos[0] + w) as u32,
                    bottom: (pos[1] + h) as u32,
                    back: 1,
                };
                self.ctx.UpdateSubresource(
                    tex,
                    0,
                    Some(&box_region),
                    pixels.as_ptr() as *const _,
                    (w * 4) as u32,
                    0,
                );
                return Ok(());
            }
        }

        let desc = D3D11_TEXTURE2D_DESC {
            Width: w as u32,
            Height: h as u32,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let init = D3D11_SUBRESOURCE_DATA {
            pSysMem: pixels.as_ptr() as *const _,
            SysMemPitch: (w * 4) as u32,
            ..Default::default()
        };
        let mut tex = None;
        self.device
            .CreateTexture2D(&desc, Some(&init), Some(&mut tex))?;
        let tex = tex.unwrap();

        let mut srv = None;
        self.device
            .CreateShaderResourceView(&tex, None, Some(&mut srv))?;
        let srv = srv.unwrap();

        self.textures.insert(id, (tex, srv));
        Ok(())
    }
}
