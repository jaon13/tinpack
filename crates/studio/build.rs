//! Embeds the default `assets/tinpack.ico` into `tinpack-studio.exe` PE resources via SDK `rc.exe`.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

fn find_rc_exe() -> Option<PathBuf> {
    if let Ok(path_env) = env::var("PATH") {
        for dir in env::split_paths(&path_env) {
            let cand = dir.join("rc.exe");
            if cand.is_file() {
                return Some(cand);
            }
        }
    }
    for root in [
        r"C:\Program Files (x86)\Windows Kits\10\bin",
        r"C:\Program Files\Windows Kits\10\bin",
    ] {
        let root_path = Path::new(root);
        let Ok(entries) = fs::read_dir(root_path) else {
            continue;
        };
        let mut candidates: Vec<PathBuf> = entries
            .flatten()
            .map(|e| e.path().join("x64").join("rc.exe"))
            .filter(|p| p.is_file())
            .collect();
        candidates.sort();
        if let Some(best) = candidates.pop() {
            return Some(best);
        }
    }
    None
}

fn main() {
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".to_owned());
    let ico_path = Path::new(&manifest_dir)
        .join("..")
        .join("..")
        .join("assets")
        .join("tinpack.ico");
    println!("cargo:rerun-if-changed={}", ico_path.display());
    if !ico_path.is_file() {
        println!(
            "cargo:warning=Icon file '{}' not found; skipping PE icon embed.",
            ico_path.display()
        );
        return;
    }
    let Some(rc_exe) = find_rc_exe() else {
        println!("cargo:warning=Windows SDK rc.exe not found; skipping PE icon embed.");
        return;
    };
    let out_dir = env::var("OUT_DIR").unwrap_or_else(|_| ".".to_owned());
    let rc_file = Path::new(&out_dir).join("app_icon.rc");
    let res_file = Path::new(&out_dir).join("app_icon.res");
    let ico_escaped = ico_path.to_string_lossy().replace('\\', "/");
    if let Err(err) = fs::write(
        &rc_file,
        format!("LANGUAGE 0, 0\n1 ICON \"{ico_escaped}\"\n"),
    ) {
        println!(
            "cargo:warning=Failed writing '{}': {err}",
            rc_file.display()
        );
        return;
    }
    match Command::new(&rc_exe)
        .args(["/nologo", "/fo"])
        .arg(&res_file)
        .arg(&rc_file)
        .status()
    {
        Ok(status) if status.success() && res_file.is_file() => {
            println!("cargo:rustc-link-arg-bins={}", res_file.display());
        }
        Ok(status) => {
            println!("cargo:warning=rc.exe exited with {status}; skipping PE icon embed.");
        }
        Err(err) => {
            println!("cargo:warning=Failed running rc.exe: {err}; skipping PE icon embed.");
        }
    }
}
