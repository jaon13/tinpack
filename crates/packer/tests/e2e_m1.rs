//! Full end-to-end binary verification of `tinpack.exe` + `tinpack-stub.exe` for Milestone 1.
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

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

fn write_sample_project(
    dir: &Path,
    version: &str,
    app_bytes: &[u8],
    cfg_bytes: &[u8],
    include_obsolete: bool,
) {
    let core_dir = dir.join("dist").join("core");
    fs::create_dir_all(core_dir.join("config")).unwrap();
    fs::write(core_dir.join("app.txt"), app_bytes).unwrap();
    fs::write(core_dir.join("config").join("settings.json"), cfg_bytes).unwrap();
    if include_obsolete {
        fs::write(core_dir.join("obsolete.txt"), b"v1-only").unwrap();
    } else {
        fs::write(core_dir.join("new_feature.txt"), b"v2-new").unwrap();
    }
    let manifest = format!(
        r#"[app]
id = "com.example.e2e"
name = "E2E App"
version = "{version}"

[[components]]
id = "core"
source = "dist/core"
required = true

[[templates]]
source = "dist/core/config/settings.json"
target = "config/settings.json"
component = "core"
preserve_if_modified = true
"#
    );
    fs::write(dir.join("tinpack.toml"), manifest).unwrap();
}

#[test]
fn milestone1_full_lifecycle_e2e() {
    let packer_bin = workspace_bin("tinpack");
    let stub_bin = workspace_bin("tinpack-stub");
    if !stub_bin.exists() {
        let status = Command::new("cargo")
            .args(["build", "--bin", "tinpack-stub"])
            .status()
            .unwrap();
        assert!(status.success());
    }

    let tmp = tempfile::tempdir().unwrap();
    let v1_proj = tmp.path().join("v1");
    let v2_proj = tmp.path().join("v2");
    let out_dir = tmp.path().join("out");
    let install_dir = tmp.path().join("installed");
    let init_dir = tmp.path().join("init-test");
    fs::create_dir_all(&out_dir).unwrap();

    // 1. init / validate / schema
    let init_ok = Command::new(&packer_bin)
        .args([
            "init",
            "--dir",
            init_dir.to_str().unwrap(),
            "--name",
            "SampleApp",
        ])
        .status()
        .unwrap();
    assert!(init_ok.success());
    let val_ok = Command::new(&packer_bin)
        .args([
            "validate",
            "--manifest",
            init_dir.join("tinpack.toml").to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(val_ok.success());
    let schema_out = Command::new(&packer_bin).args(["schema"]).output().unwrap();
    assert!(schema_out.status.success());
    assert!(String::from_utf8_lossy(&schema_out.stdout).contains("TinPackManifest"));

    // 2. Build v1.0.0 and v2.0.0 Setup EXEs
    write_sample_project(&v1_proj, "1.0.0", b"app-v1", br#"{"port":8080}"#, true);
    write_sample_project(
        &v2_proj,
        "2.0.0",
        b"app-v2",
        br#"{"port":8080,"retry":3}"#,
        false,
    );

    let setup_v1 = out_dir.join("Setup-1.0.0.exe");
    let setup_v2 = out_dir.join("Setup-2.0.0.exe");
    assert!(
        Command::new(&packer_bin)
            .args([
                "build",
                "--manifest",
                v1_proj.join("tinpack.toml").to_str().unwrap(),
                "--stub",
                stub_bin.to_str().unwrap(),
                "--out",
                setup_v1.to_str().unwrap(),
            ])
            .status()
            .unwrap()
            .success()
    );
    assert!(
        Command::new(&packer_bin)
            .args([
                "build",
                "--manifest",
                v2_proj.join("tinpack.toml").to_str().unwrap(),
                "--stub",
                stub_bin.to_str().unwrap(),
                "--out",
                setup_v2.to_str().unwrap(),
            ])
            .status()
            .unwrap()
            .success()
    );

    // 3. Inspect v1.0.0 without executing it
    let inspect = Command::new(&packer_bin)
        .args(["inspect", setup_v1.to_str().unwrap(), "--json"])
        .output()
        .unwrap();
    assert!(inspect.status.success());
    let inspect_json: serde_json::Value = serde_json::from_slice(&inspect.stdout).unwrap();
    assert_eq!(inspect_json["app_id"], "com.example.e2e");
    assert_eq!(inspect_json["version"], "1.0.0");

    // 4. Dry-run creates zero files
    let dry = Command::new(&setup_v1)
        .args(["/S", "--dry-run", "--dir", install_dir.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(dry.code(), Some(exit_code::SUCCESS));
    assert!(!install_dir.exists());

    // 5. Silent install v1.0.0
    let inst_v1 = Command::new(&setup_v1)
        .args(["/S", "--dir", install_dir.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(inst_v1.code(), Some(exit_code::SUCCESS));
    assert_eq!(fs::read(install_dir.join("app.txt")).unwrap(), b"app-v1");
    assert!(install_dir.join("obsolete.txt").exists());
    assert!(install_dir.join("uninstall.exe").exists());
    let receipt_v1 = InstallReceipt::load_optional(&install_dir)
        .unwrap()
        .unwrap();
    assert_eq!(receipt_v1.version, "1.0.0");

    // 6. Corrupt app.txt and verify --repair restores it
    fs::write(install_dir.join("app.txt"), b"CORRUPTED").unwrap();
    let repair = Command::new(&setup_v1)
        .args([
            "--quiet",
            "--repair",
            "--dir",
            install_dir.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(repair.code(), Some(exit_code::SUCCESS));
    assert_eq!(fs::read(install_dir.join("app.txt")).unwrap(), b"app-v1");

    // 7. User modifies config, then upgrade to v2.0.0
    let user_cfg = br#"{"port":9999,"custom":true}"#;
    fs::write(install_dir.join("config").join("settings.json"), user_cfg).unwrap();
    let upg = Command::new(&setup_v2)
        .args(["--quiet", "--dir", install_dir.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(upg.code(), Some(exit_code::SUCCESS));
    assert_eq!(fs::read(install_dir.join("app.txt")).unwrap(), b"app-v2");
    assert!(install_dir.join("new_feature.txt").exists());
    assert!(!install_dir.join("obsolete.txt").exists());
    assert_eq!(
        fs::read(install_dir.join("config").join("settings.json")).unwrap(),
        user_cfg
    );
    assert_eq!(
        fs::read(install_dir.join("config").join("settings.json.new")).unwrap(),
        br#"{"port":8080,"retry":3}"#
    );
    let receipt_v2 = InstallReceipt::load_optional(&install_dir)
        .unwrap()
        .unwrap();
    assert_eq!(receipt_v2.version, "2.0.0");

    // 8. Downgrade attempt returns MSI exit code 1638
    let down = Command::new(&setup_v1)
        .args(["--quiet", "--dir", install_dir.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(down.code(), Some(exit_code::HIGHER_VERSION_INSTALLED));

    // 9. Uninstall removes installed files & receipt while preserving user-modified config
    let uninst = Command::new(&setup_v2)
        .args([
            "--quiet",
            "--uninstall",
            "--dir",
            install_dir.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert_eq!(uninst.code(), Some(exit_code::SUCCESS));
    assert!(!install_dir.join("app.txt").exists());
    assert!(!install_dir.join("new_feature.txt").exists());
    assert!(!install_dir.join("install-receipt.json").exists());
    assert_eq!(
        fs::read(install_dir.join("config").join("settings.json")).unwrap(),
        user_cfg
    );
}

#[test]
fn standalone_uninstall_exe_self_deletes_and_clears_arp() {
    let temp = tempfile::TempDir::new().unwrap();
    let app_id = "com.example.e2e.selfdel";
    let payload_dir = temp.path().join("payload");
    fs::create_dir_all(&payload_dir).unwrap();
    fs::write(payload_dir.join("app.txt"), b"hello-selfdel").unwrap();

    let manifest_path = temp.path().join("tinpack.toml");
    let manifest_toml = format!(
        r#"
[app]
id = "{app_id}"
name = "SelfDelApp"
version = "1.0.0"
publisher = "TinPackTest"

[install]
scope = "per_user"
default_scope = "per_user"

[[components]]
id = "core"
name_en = "Core"
source = "payload"
required = true
default_selected = true
"#
    );
    fs::write(&manifest_path, manifest_toml).unwrap();

    let tinpack_exe = workspace_bin("tinpack");
    let stub_exe = workspace_bin("tinpack-stub");
    let setup_exe = temp.path().join("Setup.exe");
    let build = Command::new(tinpack_exe)
        .args([
            "build",
            "--manifest",
            manifest_path.to_str().unwrap(),
            "--stub",
            stub_exe.to_str().unwrap(),
            "--out",
            setup_exe.to_str().unwrap(),
        ])
        .status()
        .unwrap();
    assert!(build.success());

    let install_dir = temp.path().join("installed");
    let inst = Command::new(&setup_exe)
        .args(["/S", "--dir", install_dir.to_str().unwrap()])
        .status()
        .unwrap();
    assert_eq!(inst.code(), Some(exit_code::SUCCESS));

    let uninstall_exe = install_dir.join("uninstall.exe");
    assert!(uninstall_exe.exists());

    let arp_subkey = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{app_id}");
    assert!(
        tinpack_core::win32::reg_read(
            tinpack_core::win32::RegHive::Hkcu,
            &arp_subkey,
            "DisplayName"
        )
        .unwrap()
        .is_some(),
        "ARP entry should exist after install"
    );

    let uninst = Command::new(&uninstall_exe)
        .args(["--uninstall", "--quiet"])
        .status()
        .unwrap();
    assert_eq!(uninst.code(), Some(exit_code::SUCCESS));

    assert!(
        tinpack_core::win32::reg_read(
            tinpack_core::win32::RegHive::Hkcu,
            &arp_subkey,
            "DisplayName"
        )
        .unwrap()
        .is_none(),
        "ARP entry should be deleted after uninstall"
    );

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    while (uninstall_exe.exists() || install_dir.exists()) && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    assert!(
        !uninstall_exe.exists(),
        "standalone uninstall.exe should self-delete"
    );
    assert!(
        !install_dir.exists(),
        "empty install_dir should be pruned after self-delete"
    );
}
