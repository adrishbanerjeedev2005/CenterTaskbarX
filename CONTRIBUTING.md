# Contributing to CenterTaskBarX

Thanks for your interest in contributing to **CenterTaskBarX**!

## Development Setup

1. Install the latest stable Rust toolchain for `x86_64-pc-windows-msvc` from [rustup.rs](https://rustup.rs/).
2. Ensure the Windows 10/11 SDK (`rc.exe`) is installed (Visual Studio Build Tools with *Desktop development with C++* includes it automatically).
3. Clone the repository and run the full check suite:

```powershell
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo build --release
```

## Coding Guidelines

- Keep `cargo fmt` clean and ensure `cargo clippy --all-targets -- -D warnings` produces zero warnings.
- Avoid introducing `.NET` or external runtime dependencies — CenterTaskBarX is designed to ship as a single standalone native binary.
- Never write runtime config files into the repository or executable directory during normal execution (`%APPDATA%\CenterTaskBarX\config.toml` is the default storage location).
- When modifying UI layout (`src/liquid_ui.rs`) or rendering (`src/dcomp_egui.rs`), verify both **Dark Mode** and **Light Mode** plus minimize/close/drag behavior on live Windows 10/11 desktops.

## Third-Party Assets Notice

- All Rust source files are dual/MIT licensed under [LICENSE](LICENSE).
- If submitting new visual assets or font changes, only include open-licensed (MIT/Apache-2.0/OFL) assets when adding new dependencies or font files.

## Submitting Pull Requests

1. Fork the repository and create a topic branch (`git checkout -b fix/my-improvement`).
2. Add or update unit tests where applicable (`cargo test`).
3. Describe the user-visible behavior change and test steps in your pull request description.
