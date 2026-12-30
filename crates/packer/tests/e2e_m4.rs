//! Full end-to-end binary verification of Milestone 4:
//! `tinpack keygen`, `tinpack build --updater`, `tinpack release`, and `tinpack-updater`.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tinpack_core::container::{ContainerKind, FLAG_HAS_UPDATER, inspect_container};
use tinpack_core::exit_code;
use tinpack_core::receipt::InstallReceipt;

fn workspace_bin(name: &str) -> PathBuf {
    let exe_name = if cfg!(windows) {
        format!("{name}.exe")
    } else {
        name.to_owned()
    };
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    manifest_dir
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("target")
        .join("debug")
        .join(exe_name)
}

fn ensure_companion_bins() -> (PathBuf, PathBuf, PathBuf) {
    let packer_bin = workspace_bin("tinpack");
    let stub_bin = workspace_bin("tinpack-stub");
    let updater_bin = workspace_bin("tinpack-updater");

    let mut missing = Vec::new();
    if !stub_bin.exists() {
        missing.push("tinpack-stub");
    }
    if !updater_bin.exists() {
        missing.push("tinpack-updater");
    }
    if !missing.is_empty() {
        let mut args = vec!["build"];
        for bin in missing {
            args.push("--bin");
            args.push(bin);
        }
        let status = Command::new("cargo").args(&args).status().unwrap();
        assert!(status.success(), "failed to build companion binaries");
    }
    (packer_bin, stub_bin, updater_bin)
}

fn write_update_project(
    proj_dir: &Path,
    version: &str,
    pubkey_b64: &str,
    feed_url: &str,
    payload_bytes: &[u8],
    include_obsolete: bool,
) -> PathBuf {
    let core_dir = proj_dir.join("dist").join("core");
    fs::create_dir_all(core_dir.join("sub")).unwrap();
    fs::write(core_dir.join("app.bin"), payload_bytes).unwrap();
    fs::write(core_dir.join("same.txt"), b"unchanged-content").unwrap();
    if include_obsolete {
        fs::write(core_dir.join("obsolete.txt"), b"remove-in-v1.1").unwrap();
    } else {
        fs::write(core_dir.join("sub").join("added.txt"), b"added-in-v1.1").unwrap();
    }

    let escaped_feed = feed_url.replace('\\', "\\\\");
    let manifest = format!(
        r#"[app]
id = "com.example.e2em4"
name = "E2E M4 App"
version = "{version}"
description_ko = "테스트 앱 {version}"
description_en = "Test App {version}"

[[components]]
id = "core"
source = "dist/core"
required = true

[update]
enabled = true
feed_url = "{escaped_feed}"
channel = "stable"
public_key_ed25519 = "{pubkey_b64}"
install_updater_sidecar = true
"#
    );
    let manifest_path = proj_dir.join("tinpack.toml");
    fs::write(&manifest_path, manifest).unwrap();
    manifest_path
}

fn run_json(bin: &Path, args: &[&str]) -> serde_json::Value {
    let output = Command::new(bin).args(args).output().unwrap();
    assert!(
        output.status.success(),
        "command {:?} {:?} failed (code {:?})\nstdout: {}\nstderr: {}",
        bin,
        args,
        output.status.code(),
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn milestone4_delta_update_fallback_offline_and_rollback_e2e() {
    let (packer_bin, stub_bin, updater_bin) = ensure_companion_bins();

    let tmp = tempfile::tempdir().unwrap();
    let keys_dir = tmp.path().join("keys");
    let v1_proj = tmp.path().join("v1");
    let v11_proj = tmp.path().join("v1_1");
    let v1_out = tmp.path().join("out-v1");
    let feed_dir = tmp.path().join("feed-v1_1");
    let install_dir = tmp.path().join("installed");
    let backup_dir = tmp.path().join("backups");
    fs::create_dir_all(&v1_out).unwrap();

    // 1. Generate Ed25519 key pair via `tinpack keygen`
    let keygen = Command::new(&packer_bin)
        .args(["keygen", "--out", keys_dir.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        keygen.status.success(),
        "keygen failed: {}",
        String::from_utf8_lossy(&keygen.stderr)
    );
    let key_path = keys_dir.join("release.key");
    let pub_path = keys_dir.join("release.pub");
    assert!(key_path.is_file());
    assert!(pub_path.is_file());
    let pubkey_b64 = fs::read_to_string(&pub_path).unwrap().trim().to_owned();

    let mut v1_bin = vec![0x33u8; 4096];
    v1_bin[128..160].fill(0xAA);
    let mut v11_bin = v1_bin.clone();
    v11_bin[128..160].fill(0xBB);
    v11_bin.extend_from_slice(b"-v1.1.0");

    let feed_str = feed_dir.to_str().unwrap();
    let v1_manifest = write_update_project(&v1_proj, "1.0.0", &pubkey_b64, feed_str, &v1_bin, true);
    let v11_manifest =
        write_update_project(&v11_proj, "1.1.0", &pubkey_b64, feed_str, &v11_bin, false);

    // Build v1.0.0 Setup EXE with bundled updater sidecar
    let setup_v1 = v1_out.join("Setup-1.0.0.exe");
    let build_v1 = Command::new(&packer_bin)
        .args([
            "build",
            "--manifest",
            v1_manifest.to_str().unwrap(),
            "--stub",
            stub_bin.to_str().unwrap(),
            "--updater",
            updater_bin.to_str().unwrap(),
            "--out",
            setup_v1.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert!(
        build_v1.status.success(),
        "build v1 failed: {}",
        String::from_utf8_lossy(&build_v1.stderr)
    );
    match inspect_container(&setup_v1).unwrap() {
        ContainerKind::Packed { footer, .. } => {
            assert_ne!(footer.flags & FLAG_HAS_UPDATER, 0);
        }
        ContainerKind::Standalone => panic!("expected packed container"),
    }

    // Build signed v1.1.0 release with delta from v1.0.0
    let release_v11 = Command::new(&packer_bin)
        .args([
            "release",
            "--manifest",
            v11_manifest.to_str().unwrap(),
            "--stub",
            stub_bin.to_str().unwrap(),
            "--prev-dir",
            v1_proj.join("dist").join("core").to_str().unwrap(),
            "--prev-version",
            "1.0.0",
            "--sign-key",
            key_path.to_str().unwrap(),
            "--out",
            feed_str,
            "--notes-ko",
            "델타 업데이트 테스트",
            "--notes-en",
            "Delta update test",
        ])
        .output()
        .unwrap();
    assert!(
        release_v11.status.success(),
        "release v1.1 failed: {}",
        String::from_utf8_lossy(&release_v11.stderr)
    );
    let setup_v11 = feed_dir.join("Setup-1.1.0.exe");
    assert!(setup_v11.is_file());
    assert!(feed_dir.join("releases.json").is_file());
    assert!(feed_dir.join("releases.json.sig").is_file());
    assert!(
        feed_dir
            .join("1.1.0")
            .join("delta-1.0.0-to-1.1.0.tar.zst")
            .is_file()
    );

    // 2. Silent install v1.0.0
    let inst_v1 = Command::new(&setup_v1)
        .args([
            "/S",
            "--dir",
            install_dir.to_str().unwrap(),
            "--backup-dir",
            backup_dir.to_str().unwrap(),
            "--no-auto-backup",
        ])
        .status()
        .unwrap();
    assert_eq!(inst_v1.code(), Some(exit_code::SUCCESS));
    assert_eq!(fs::read(install_dir.join("app.bin")).unwrap(), v1_bin);
    assert!(install_dir.join("tinpack-updater.exe").is_file());
    assert!(install_dir.join("obsolete.txt").is_file());

    // 3. Check feed -> update_available: true, mode: "delta", latest_version: "1.1.0"
    let check_json = run_json(
        &updater_bin,
        &[
            "check",
            "--dir",
            install_dir.to_str().unwrap(),
            "--source",
            feed_str,
            "--json",
        ],
    );
    assert_eq!(check_json["update_available"], true);
    assert_eq!(check_json["mode"], "delta");
    assert_eq!(check_json["current_version"], "1.0.0");
    assert_eq!(check_json["latest_version"], "1.1.0");

    // 4. Tamper releases.json -> check MUST fail non-zero
    let feed_json_path = feed_dir.join("releases.json");
    let orig_feed_bytes = fs::read(&feed_json_path).unwrap();
    let mut tampered = orig_feed_bytes.clone();
    tampered.push(b' ');
    fs::write(&feed_json_path, &tampered).unwrap();
    let bad_check = Command::new(&updater_bin)
        .args([
            "check",
            "--dir",
            install_dir.to_str().unwrap(),
            "--source",
            feed_str,
            "--json",
        ])
        .output()
        .unwrap();
    assert!(
        !bad_check.status.success(),
        "tampered feed must fail signature verification"
    );

    // 5. Restore releases.json -> diff returns valid ChangePreview
    fs::write(&feed_json_path, &orig_feed_bytes).unwrap();
    let diff_json = run_json(
        &updater_bin,
        &[
            "diff",
            "--dir",
            install_dir.to_str().unwrap(),
            "--source",
            feed_str,
            "--json",
        ],
    );
    assert_eq!(diff_json["to_version"], "1.1.0");
    assert_eq!(diff_json["summary"]["files_added"], 1);
    assert_eq!(diff_json["summary"]["files_modified"], 1);
    assert_eq!(diff_json["summary"]["files_removed"], 1);

    // 6. Stage + apply --now upgrades v1.0.0 -> v1.1.0 via delta
    let stage_json = run_json(
        &updater_bin,
        &[
            "stage",
            "--dir",
            install_dir.to_str().unwrap(),
            "--source",
            feed_str,
            "--json",
        ],
    );
    assert_eq!(stage_json["staged"], true);
    assert_eq!(stage_json["mode"], "delta");
    assert_eq!(stage_json["fell_back_to_full"], false);

    let apply_json = run_json(
        &updater_bin,
        &[
            "apply",
            "--dir",
            install_dir.to_str().unwrap(),
            "--backup-dir",
            backup_dir.to_str().unwrap(),
            "--now",
            "--json",
        ],
    );
    assert_eq!(apply_json["applied"], true);
    assert_eq!(apply_json["from_version"], "1.0.0");
    assert_eq!(apply_json["to_version"], "1.1.0");
    assert_eq!(apply_json["mode"], "delta");
    assert_eq!(fs::read(install_dir.join("app.bin")).unwrap(), v11_bin);
    assert_eq!(
        fs::read(install_dir.join("sub").join("added.txt")).unwrap(),
        b"added-in-v1.1"
    );
    assert!(!install_dir.join("obsolete.txt").exists());
    let receipt_v11 = InstallReceipt::load_optional(&install_dir)
        .unwrap()
        .unwrap();
    assert_eq!(receipt_v11.version, "1.1.0");

    // 7. Rollback restores v1.0.0 cleanly via backup list + rollback
    let list_json = run_json(
        &updater_bin,
        &[
            "backup",
            "list",
            "--dir",
            install_dir.to_str().unwrap(),
            "--backup-dir",
            backup_dir.to_str().unwrap(),
            "--json",
        ],
    );
    let snaps = list_json.as_array().unwrap();
    assert!(!snaps.is_empty());

    let rollback_json = run_json(
        &updater_bin,
        &[
            "rollback",
            "--dir",
            install_dir.to_str().unwrap(),
            "--backup-dir",
            backup_dir.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(rollback_json["version"], "1.0.0");
    assert_eq!(fs::read(install_dir.join("app.bin")).unwrap(), v1_bin);
    assert!(install_dir.join("obsolete.txt").is_file());
    let receipt_rb = InstallReceipt::load_optional(&install_dir)
        .unwrap()
        .unwrap();
    assert_eq!(receipt_rb.version, "1.0.0");

    // 8. Check offline installer EXE without executing it
    let inst_check = run_json(
        &updater_bin,
        &[
            "check",
            "--dir",
            install_dir.to_str().unwrap(),
            "--installer",
            setup_v11.to_str().unwrap(),
            "--json",
        ],
    );
    assert_eq!(inst_check["update_available"], true);
    assert_eq!(inst_check["mode"], "installer");
    assert_eq!(inst_check["latest_version"], "1.1.0");

    // 9. Corrupt base file -> stage automatically falls back to "full"
    fs::write(install_dir.join("app.bin"), b"corrupted-base").unwrap();
    let fallback_stage = run_json(
        &updater_bin,
        &[
            "stage",
            "--dir",
            install_dir.to_str().unwrap(),
            "--source",
            feed_str,
            "--json",
        ],
    );
    assert_eq!(fallback_stage["staged"], true);
    assert_eq!(fallback_stage["mode"], "full");
    assert_eq!(fallback_stage["fell_back_to_full"], true);

    let fallback_apply = run_json(
        &updater_bin,
        &[
            "apply",
            "--dir",
            install_dir.to_str().unwrap(),
            "--backup-dir",
            backup_dir.to_str().unwrap(),
            "--now",
            "--json",
        ],
    );
    assert_eq!(fallback_apply["applied"], true);
    assert_eq!(fallback_apply["to_version"], "1.1.0");
    assert_eq!(fs::read(install_dir.join("app.bin")).unwrap(), v11_bin);
}
