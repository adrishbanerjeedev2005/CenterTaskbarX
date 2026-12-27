<div align="center">
  <img src="assets/logo.png" alt="CenterTaskBarX logo — centered Windows 11-style taskbar utility for Windows 10" width="96" height="96" />
  <h1>CenterTaskBarX</h1>
  <p>
    <strong>Get a centered, blurred, Windows 11-style taskbar on Windows 10 &amp; 11.</strong><br/>
    A fast, standalone native Rust alternative to TaskbarX with multi-monitor auto-detection, smooth animations, and a DirectComposition Dark &amp; Light frosted-glass Settings UI.
  </p>

  <p>
    <a href="https://github.com/adrishbanerjeedev2005/CenterTaskbarX/actions/workflows/ci.yml"><img src="https://img.shields.io/github/actions/workflow/status/adrishbanerjeedev2005/CenterTaskbarX/ci.yml?branch=main&style=flat-square&label=CI" alt="CI Build Status" /></a>
    <a href="https://github.com/adrishbanerjeedev2005/CenterTaskbarX/releases/latest"><img src="https://img.shields.io/github/v/release/adrishbanerjeedev2005/CenterTaskbarX?style=flat-square&label=Release" alt="Latest Release" /></a>
    <a href="https://github.com/adrishbanerjeedev2005/CenterTaskbarX/releases"><img src="https://img.shields.io/github/downloads/adrishbanerjeedev2005/CenterTaskbarX/total?style=flat-square&label=Downloads" alt="Total Downloads" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg?style=flat-square" alt="MIT License" /></a>
    <img src="https://img.shields.io/badge/Platform-Windows%2010%20%2F%2011-0078D6?style=flat-square&logo=windows" alt="Windows 10 and Windows 11" />
    <img src="https://img.shields.io/badge/Built%20with-Rust-orange.svg?style=flat-square&logo=rust" alt="Built with Rust" />
  </p>
</div>

---

## Bring the Windows 11 Centered Taskbar Look to Windows 10

Want to **center your taskbar icons on Windows 10** and give your desktop a clean, modern **Windows 11 transparent, blur, or acrylic taskbar** — without installing `.NET`, Explorer patchers, or heavy background bloat?

**CenterTaskBarX** is a single standalone `.exe` written in **Rust**. Drop it anywhere and run it: no extra `.toml` files cluttering your desktop or folder, near-zero idle CPU usage via native Win32 event hooks, and instant live customization across every connected monitor.

<p align="center">
  <img src="assets/screenshots/dark.png" alt="CenterTaskBarX Dark Mode frosted glass settings UI for centering Windows 10 taskbar icons" width="32%" />
  <img src="assets/screenshots/light.png" alt="CenterTaskBarX Light Mode frosted glass UI for Windows 11 taskbar style on Windows 10" width="32%" />
  <img src="assets/screenshots/motion.png" alt="CenterTaskBarX Motion and Easing curve configurator" width="32%" />
</p>

---

## Key Features

- **Windows 11 Centered Taskbar on Windows 10:** Smoothly centers pinned and active app icons across primary and secondary monitors using UI Automation / MSAA layout measurement.
- **Sticky Start Button:** Optionally keeps the Windows Start button docked right beside your centered taskbar icons, plus a **Center Between Start & Tray** layout mode.
- **Custom Taskbar Backdrops (`Default`, `Clear`, `Blur`, `Acrylic`):** Apply transparent, frosted blur, or tinted acrylic styling via `SetWindowCompositionAttribute`, with custom RGBA tint swatches, opacity slider, and automatic reset when a window is maximized.
- **True Multi-Monitor & Hot-Plug Support:** Automatically detects secondary displays, DPI changes, and newly plugged monitors (`WM_DISPLAYCHANGE`, `WM_DEVICECHANGE`, `WM_DPICHANGED`) and restores Windows defaults cleanly on exit.
- **37 Smooth Easing Curves + Battery Saver:** Pick `cubiceaseinout`, `expoeaseout`, `backeaseout`, `bounceeaseout`, `elasticeaseout`, `linear`, and more — running smoothly while icons move and dropping to low-overhead idle checks (with an automatic on-battery profile) when still.
- **Fullscreen Auto-Pause & Tray Overlap Protection:** Pauses automatically during fullscreen games/videos and snaps icons back cleanly before touching the notification area.
- **100% Standalone Single Binary:** No `.NET` runtime required and **no files created beside `CenterTaskBarX.exe`**. Saved preferences are neatly stored in `%APPDATA%\CenterTaskBarX\config.toml`.
- **Native Hardware-Accelerated GUI:** Custom Direct3D 11 + DirectComposition frosted-glass Settings app with `2x` SSAA + MSAA anti-aliased rounded corners, Light/Dark themes, live easing graph, system tray menu, and **Start with Windows** toggle.

---

## Quick Start (Standalone `.exe`)

1. Download the latest release (`CenterTaskBarX.exe` or `.rar` archive) from [**Releases**](https://github.com/adrishbanerjeedev2005/CenterTaskbarX/releases/latest) and extract it if archived.
2. Double-click `CenterTaskBarX.exe` — your taskbar icons center immediately and the frosted-glass Settings window opens.
3. Adjust **Backdrop & Style**, **Centering & Layout**, or **Motion**, then click **Save Config** to persist settings to `%APPDATA%\CenterTaskBarX\config.toml`.
4. Enable **Start with Windows** under the **System** tab to launch silently on boot across all displays.

> [!TIP]
> Closing the Settings window (`×`) keeps centering & backdrop styling running quietly in the System Tray. Double-click the tray icon anytime to reopen Settings, right-click for quick actions, or run `CenterTaskBarX.exe -stop` to exit and restore the default Windows taskbar.

---

## CLI Options (TaskbarX-Compatible)

Run `CenterTaskBarX.exe --help` or pass TaskbarX-compatible flags directly in shortcuts or scripts:

| Flag | Description | Example |
| :--- | :--- | :--- |
| `-tbs=<0..6>` | Primary style (`0` Default, `1` Clear/Transparent, `2` Blur, `3` Acrylic, `4` Gradient, `5` Opaque, `6` FloatingPill) | `-tbs=3` |
| `-stbs=<0..6>` | Secondary monitor taskbar style | `-stbs=2` |
| `-tbsom=<0..6>` | Backdrop style used when a window is maximized (`-dtbsowm=1`) | `-tbsom=0` |
| `-color=R;G;B;A` | Custom backdrop tint color (`0..255`) | `-color=24;48;84;210` |
| `-as=<easing>` | Animation easing curve name | `-as=expoeaseout` |
| `-asp=<ms>` | Animation duration in milliseconds | `-asp=300` |
| `-cib=<0\|1>` | Center icons between Start button and System Tray | `-cib=1` |
| `-stsb=<0\|1>` | Sticky Start button docked beside centered icons | `-stsb=1` |
| `-cfsa=<0\|1>` | Pause centering while fullscreen apps/games are active | `-cfsa=1` |
| `-sti=<0\|1>` | Show or hide System Tray icon | `-sti=0` |
| `-config=<path>` | Override config path (default: `%APPDATA%\CenterTaskBarX\config.toml`) | `-config=custom.toml` |
| `-silent` | Launch tray background service without opening Settings UI | `-silent` |
| `-stop` | Stop the running instance and restore default taskbar state | `-stop` |
| `-showstartmenu` | Toggle the Windows Start menu | `-showstartmenu` |

---

## Building from Source

### Prerequisites

- **Windows 10** or **Windows 11** (`x86_64`)
- [Rust toolchain](https://rustup.rs/) (`stable`, MSVC target)
- Windows 10/11 SDK (`rc.exe` is detected automatically by [`build.rs`](build.rs) to embed the `.exe` icon)

### Build & Test

```powershell
# Run formatting, lints, and unit tests
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Build optimized standalone binary
cargo build --release
.\target\release\CenterTaskBarX.exe
```

---

## Project Structure

```text
CenterTaskBarX/
├── .github/
│   ├── ISSUE_TEMPLATE/          # Structured bug report & feature request forms
│   ├── workflows/               # CI check & tagged Release builder workflows
│   └── SEO_AND_ANALYTICS.md     # GitHub Topics, search SEO & Traffic insights guide
├── assets/
│   ├── app.ico                  # Multi-resolution Windows .exe / tray icon (16..256px)
│   ├── app.rc                   # Win32 icon resource script
│   ├── logo.png                 # High-resolution README badge/hero logo
│   ├── fonts/                   # UI typography assets used by the GUI
│   └── screenshots/             # Dark, Light, and Motion Settings screenshots
├── src/
│   ├── centerer.rs              # Multi-monitor animated icon centering engine
│   ├── config.rs                # AppData config persistence & TaskbarX CLI parser
│   ├── dcomp_egui.rs            # Direct3D 11 + DirectComposition SSAA/MSAA glass host
│   ├── easings.rs               # 37 easing functions + unit tests
│   ├── liquid_ui.rs             # Frosted-glass Settings UI & spring animations
│   ├── main.rs                  # Event hooks (SetWinEventHook), tray host & IPC loop
│   ├── msaa.rs                  # MSAA / IAccessible taskbar icon span measurement
│   ├── styler.rs                # SetWindowCompositionAttribute backdrop & region styler
│   ├── tray.rs                  # System tray icon, context menu & shared HICON loader
│   └── win32.rs                 # DPI awareness, Start menu, autostart & taskbar discovery
├── build.rs                     # Auto-locates Windows SDK rc.exe to embed assets/app.ico
├── Cargo.toml
├── CONTRIBUTING.md
├── LICENSE
└── SECURITY.md
```

---

## Frequently Asked Questions (FAQ)

<details>
<summary><strong>Does CenterTaskBarX make my Windows 10 taskbar look like Windows 11?</strong></summary>

Yes. CenterTaskBarX centers your Windows 10 taskbar icons smoothly across every monitor, optionally moves the Start button beside the centered icons (**Sticky Start**), and lets you apply **Clear**, **Blur**, or **Acrylic** backdrop styles.

</details>

<details>
<summary><strong>Why is no config file created next to CenterTaskBarX.exe?</strong></summary>

CenterTaskBarX runs as a clean **standalone executable**. When you save settings, they are stored in Windows' per-user app data directory at `%APPDATA%\CenterTaskBarX\config.toml`, keeping your Desktop or Downloads folder clutter-free. (You can still pass `-config=path\to\config.toml` if you want a portable custom file.)

</details>

<details>
<summary><strong>Does it work on dual-monitor or ultrawide setups?</strong></summary>

Yes. CenterTaskBarX discovers both primary and secondary taskbars automatically (`Shell_TrayWnd` and `Shell_SecondaryTrayWnd`) and reacts immediately when you connect or disconnect displays or change DPI scaling.

</details>

<details>
<summary><strong>How do I restore my original Windows taskbar?</strong></summary>

Right-click the tray icon and choose **Exit (Restore Taskbar)**, hold **Hold to Exit & Restore** inside the **System** tab, or run `CenterTaskBarX.exe -stop`. CenterTaskBarX automatically restores icon positions and default taskbar backdrops on exit.

</details>

---

## License & Notice

- Source code is licensed under the **MIT License** — see [LICENSE](LICENSE).
- Typography binaries in [`assets/fonts/`](assets/fonts) (`SF Pro`) are property of their respective copyright holder and are used for UI rendering. See [CONTRIBUTING.md](CONTRIBUTING.md) before redistributing third-party font files.
