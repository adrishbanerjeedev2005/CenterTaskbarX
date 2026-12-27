use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let rc_file = manifest_dir.join("assets").join("app.rc");
    if !rc_file.exists() {
        panic!("Missing resource script: {}", rc_file.display());
    }

    let rc_exe = find_rc_exe().expect("Could not locate Windows SDK rc.exe to embed app.ico");
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let out_res = out_dir.join("app.res");

    let status = Command::new(&rc_exe)
        .arg("/nologo")
        .arg("/fo")
        .arg(&out_res)
        .arg(&rc_file)
        .status()
        .expect("Failed to execute rc.exe");

    if !status.success() {
        panic!("rc.exe failed with status {status}");
    }

    println!("cargo:rustc-link-arg-bins={}", out_res.display());
}

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(path_env) = env::var("PATH") {
        for dir in env::split_paths(&path_env) {
            let cand = dir.join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }

    let arch_dir = match env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        _ => "x64",
    };

    if let (Ok(sdk_dir), Ok(sdk_ver)) = (env::var("WindowsSdkDir"), env::var("WindowsSDKVersion")) {
        let ver = sdk_ver.trim_end_matches('\\');
        let cand = Path::new(&sdk_dir)
            .join("bin")
            .join(ver)
            .join(arch_dir)
            .join("rc.exe");
        if cand.is_file() {
            return Some(cand);
        }
    }

    let pf86 =
        env::var("ProgramFiles(x86)").unwrap_or_else(|_| r"C:\Program Files (x86)".to_string());
    let mut candidates = Vec::new();
    for sdk_ver in ["11", "10"] {
        let bin_dir = Path::new(&pf86)
            .join("Windows Kits")
            .join(sdk_ver)
            .join("bin");
        let Ok(entries) = std::fs::read_dir(&bin_dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let cand = entry.path().join(arch_dir).join("rc.exe");
            if cand.is_file() {
                candidates.push(cand);
            }
        }
    }
    candidates.sort();
    candidates.pop()
}
