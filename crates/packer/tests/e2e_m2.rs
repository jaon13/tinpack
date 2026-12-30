//! Full end-to-end binary verification of TinPack Milestone 2 (zero admin required).
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use tinpack_core::backup::{list_snapshots, lock_snapshot, prune_snapshots};
use tinpack_core::exit_code;
use tinpack_core::receipt::InstallReceipt;
use tinpack_core::win32::{RegHive, RegValue, reg_delete_tree, reg_read};

const APP_ID_PREFIX: &str = "com.example.e2em2";

struct RegCleanupGuard {
    subkey: String,
    arp_subkey: String,
}

impl Drop for RegCleanupGuard {
    fn drop(&mut self) {
        let _res1 = reg_delete_tree(RegHive::Hkcu, &self.subkey);
        let _res2 = reg_delete_tree(RegHive::Hkcu, &self.arp_subkey);
    }
}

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

fn run_sqlite_py(db_path: &Path, script: &str) -> String {
    let output = Command::new("python")
        .args(["-c", script, db_path.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "python sqlite3 helper failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn write_m2_project(
    dir: &Path,
    app_id: &str,
    version: &str,
    app_bytes: &[u8],
    cfg_json: &str,
    migrations: &[(&str, &str)],
    reg_subkey: &str,
) {
    let core_dir = dir.join("dist").join("core");
    let tpl_dir = dir.join("templates");
    let cfg_dir = dir.join("config_src");
    let mig_dir = dir.join("migrations");
    fs::create_dir_all(&core_dir).unwrap();
    fs::create_dir_all(&tpl_dir).unwrap();
    fs::create_dir_all(&cfg_dir).unwrap();
    fs::create_dir_all(&mig_dir).unwrap();

    fs::write(core_dir.join("app.exe"), app_bytes).unwrap();
    fs::write(
        tpl_dir.join("welcome.txt.tmpl"),
        "Welcome to ${app_name} v${app_version} at ${install_dir}",
    )
    .unwrap();
    fs::write(cfg_dir.join("app.json"), cfg_json).unwrap();
    for (fname, sql) in migrations {
        fs::write(mig_dir.join(fname), sql).unwrap();
    }

    let hook_block = r#"
[[hooks]]
phase = "post_install"
program = "python"
args = ["-c", "import pathlib,sys; pathlib.Path(sys.argv[1]).write_text(sys.argv[2], encoding='utf-8')", "${install_dir}/hook-marker.txt", "installed-${app_version}"]
timeout_sec = 30
fail_on_nonzero = true
"#;

    let reg_escaped = reg_subkey.replace('\\', "\\\\");
    let manifest = format!(
        r#"[app]
id = "{app_id}"
name = "E2E M2 Suite"
version = "{version}"
publisher = "TinPack Tests"

[install]
scope = "per_user"
default_scope = "per_user"
min_os_build = 19041
required_space_mb = 1

[backup]
enabled = true
auto_before_upgrade = true
auto_before_uninstall = true
max_snapshots = 2
include_paths = ["config/**"]
include_db = true

[[components]]
id = "core"
source = "dist/core"
required = true

[[templates]]
source = "templates/welcome.txt.tmpl"
target = "welcome.txt"
component = "core"
preserve_if_modified = false

[[config_updates]]
id = "app_cfg"
path = "config/app.json"
format = "json"
strategy = "deep_merge"
source = "config_src/app.json"
component = "core"

[[db_migrations]]
id = "app_db"
engine = "sqlite"
db_path = "data/app.db"
migrations_dir = "migrations"
backup_before_migrate = true
component = "core"

[[shortcuts]]
location = "shortcuts"
name = "M2App"
target = "app.exe"
component = "core"

[[registry]]
hive = "HKCU"
path = "{reg_escaped}"
name = "Version"
value_type = "sz"
value = "${{app_version}}"
{hook_block}"#
    );
    fs::write(dir.join("tinpack.toml"), manifest).unwrap();
}

#[test]
fn milestone2_full_lifecycle_e2e() {
    let packer_bin = workspace_bin("tinpack");
    let stub_bin = workspace_bin("tinpack-stub");
    if !stub_bin.exists() {
        let status = Command::new("cargo")
            .args(["build", "--bin", "tinpack-stub"])
            .status()
            .unwrap();
        assert!(status.success());
    }

    let pid = std::process::id();
    let app_id = format!("{APP_ID_PREFIX}.{pid}");
    let reg_subkey = format!(r"Software\TinPackE2E_{pid}");
    let arp_subkey = format!(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\{app_id}");
    let _reg_guard = RegCleanupGuard {
        subkey: reg_subkey.clone(),
        arp_subkey: arp_subkey.clone(),
    };

    let tmp = tempfile::tempdir().unwrap();
    let v1_proj = tmp.path().join("v1");
    let v2_proj = tmp.path().join("v2");
    let out_dir = tmp.path().join("out");
    let install_dir = tmp.path().join("installed");
    let bak_dir = tmp.path().join("backups");
    fs::create_dir_all(&out_dir).unwrap();
    fs::create_dir_all(&bak_dir).unwrap();

    // 1. Pack v1.0.0
    write_m2_project(
        &v1_proj,
        &app_id,
        "1.0.0",
        b"app-bin-v1",
        r#"{"port": 8080, "mode": "prod"}"#,
        &[(
            "0001_init.sql",
            "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL);",
        )],
        &reg_subkey,
    );
    let setup_v1 = out_dir.join("Setup-1.0.0.exe");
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

    // 2. Silent install v1.0.0
    let inst_v1 = Command::new(&setup_v1)
        .args([
            "--quiet",
            "--dir",
            install_dir.to_str().unwrap(),
            "--scope",
            "per_user",
            "--backup-dir",
            bak_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        inst_v1.status.code(),
        Some(exit_code::SUCCESS),
        "v1 install failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&inst_v1.stdout),
        String::from_utf8_lossy(&inst_v1.stderr)
    );

    assert_eq!(
        fs::read(install_dir.join("app.exe")).unwrap(),
        b"app-bin-v1"
    );
    let welcome = fs::read_to_string(install_dir.join("welcome.txt")).unwrap();
    assert!(welcome.contains("E2E M2 Suite v1.0.0"), "welcome={welcome}");

    let cfg_v1: serde_json::Value =
        serde_json::from_slice(&fs::read(install_dir.join("config/app.json")).unwrap()).unwrap();
    assert_eq!(cfg_v1["port"], 8080);

    let db_path = install_dir.join("data/app.db");
    assert!(db_path.is_file());
    let tables = run_sqlite_py(
        &db_path,
        "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print(','.join(sorted(r[0] for r in c.execute(\"SELECT name FROM sqlite_master WHERE type='table'\"))))",
    );
    assert!(tables.contains("items"), "tables={tables}");
    assert!(tables.contains("_tinpack_migrations"), "tables={tables}");

    let hook_marker = fs::read_to_string(install_dir.join("hook-marker.txt")).unwrap();
    assert!(
        hook_marker.contains("installed-1.0.0"),
        "hook_marker={hook_marker}"
    );

    assert!(install_dir.join("shortcuts/M2App.lnk").is_file());

    let reg_ver = reg_read(RegHive::Hkcu, &reg_subkey, "Version").unwrap();
    assert_eq!(reg_ver, Some(RegValue::Sz("1.0.0".to_owned())));

    let receipt_v1 = InstallReceipt::load_optional(&install_dir)
        .unwrap()
        .unwrap();
    assert_eq!(receipt_v1.version, "1.0.0");
    assert_eq!(
        receipt_v1.backup_dir.as_deref(),
        Some(bak_dir.to_str().unwrap())
    );

    // 3. Simulate user customization (config port = 9999 + DB row)
    fs::write(
        install_dir.join("config/app.json"),
        r#"{"port": 9999, "mode": "prod"}"#,
    )
    .unwrap();
    let _inserted = run_sqlite_py(
        &db_path,
        "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute(\"INSERT INTO items (id, name) VALUES (1, 'user-item')\"); c.commit(); print('ok')",
    );

    // 4. Pack v2.0.0
    write_m2_project(
        &v2_proj,
        &app_id,
        "2.0.0",
        b"app-bin-v2",
        r#"{"port": 8080, "mode": "prod", "sensor": {"retries": 3}}"#,
        &[
            (
                "0001_init.sql",
                "CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT NOT NULL);",
            ),
            (
                "0002_add_note.sql",
                "ALTER TABLE items ADD COLUMN note TEXT DEFAULT '';",
            ),
        ],
        &reg_subkey,
    );
    let setup_v2 = out_dir.join("Setup-2.0.0.exe");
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

    // 5. Dry-run diff preview reports config merge and DB schema addition without mutating disk
    let diff_out = Command::new(&setup_v2)
        .args([
            "--quiet",
            "--dry-run",
            "--diff",
            "--dir",
            install_dir.to_str().unwrap(),
            "--scope",
            "per_user",
            "--backup-dir",
            bak_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(diff_out.status.code(), Some(exit_code::SUCCESS));
    let diff_text = String::from_utf8_lossy(&diff_out.stdout);
    assert!(
        diff_text.contains("sensor.retries"),
        "expected sensor.retries in diff:\n{diff_text}"
    );
    assert!(
        diff_text.contains("note") || diff_text.contains("0002_add_note.sql"),
        "expected note / 0002_add_note.sql in diff:\n{diff_text}"
    );
    // Confirm dry-run did not modify installed binary or DB
    assert_eq!(
        fs::read(install_dir.join("app.exe")).unwrap(),
        b"app-bin-v1"
    );

    // 6. Silent upgrade to v2.0.0
    let upg = Command::new(&setup_v2)
        .args([
            "--quiet",
            "--dir",
            install_dir.to_str().unwrap(),
            "--scope",
            "per_user",
            "--backup-dir",
            bak_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        upg.status.code(),
        Some(exit_code::SUCCESS),
        "v2 upgrade failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&upg.stdout),
        String::from_utf8_lossy(&upg.stderr)
    );
    assert_eq!(
        fs::read(install_dir.join("app.exe")).unwrap(),
        b"app-bin-v2"
    );

    let cfg_v2: serde_json::Value =
        serde_json::from_slice(&fs::read(install_dir.join("config/app.json")).unwrap()).unwrap();
    assert_eq!(cfg_v2["port"], 9999, "user port must be preserved");
    assert_eq!(
        cfg_v2["sensor"]["retries"], 3,
        "new default key must be added"
    );

    let cols_v2 = run_sqlite_py(
        &db_path,
        "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print(','.join(r[1] for r in c.execute('PRAGMA table_info(items)')))",
    );
    assert!(cols_v2.contains("note"), "cols_v2={cols_v2}");
    let row_v2 = run_sqlite_py(
        &db_path,
        "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print(c.execute('SELECT id,name FROM items').fetchall())",
    );
    assert!(row_v2.contains("user-item"), "row_v2={row_v2}");

    let snaps_after_upgrade = list_snapshots(&bak_dir).unwrap();
    assert_eq!(snaps_after_upgrade.len(), 1);
    let v1_snap_id = snaps_after_upgrade[0].id.clone();
    assert_eq!(snaps_after_upgrade[0].version, "1.0.0");

    // 7. Lock v1 snapshot, create 3 manual snapshots, verify golden snapshot survives pruning
    let locked_meta = lock_snapshot(&bak_dir, &v1_snap_id).unwrap();
    assert!(locked_meta.locked);

    for tag in ["m1", "m2", "m3"] {
        let bak_status = Command::new(&setup_v2)
            .args([
                "--backup",
                "--dir",
                install_dir.to_str().unwrap(),
                "--backup-dir",
                bak_dir.to_str().unwrap(),
                "--backup-tag",
                tag,
            ])
            .status()
            .unwrap();
        assert_eq!(bak_status.code(), Some(exit_code::SUCCESS));
    }

    let pruned = prune_snapshots(&bak_dir, 2).unwrap();
    assert_eq!(
        pruned.len(),
        2,
        "expected 2 oldest unlocked snapshots pruned"
    );
    let remaining = list_snapshots(&bak_dir).unwrap();
    assert_eq!(remaining.len(), 2);
    assert!(
        remaining.iter().any(|s| s.id == v1_snap_id && s.locked),
        "golden locked v1 snapshot must survive pruning: {remaining:?}"
    );

    // 8. Restore v1 snapshot -> verify binary, config, DB reverted AND pre-restore snapshot created
    let restore = Command::new(&setup_v2)
        .args([
            "--restore",
            &v1_snap_id,
            "--dir",
            install_dir.to_str().unwrap(),
            "--backup-dir",
            bak_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        restore.status.code(),
        Some(exit_code::SUCCESS),
        "restore failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&restore.stdout),
        String::from_utf8_lossy(&restore.stderr)
    );

    assert_eq!(
        fs::read(install_dir.join("app.exe")).unwrap(),
        b"app-bin-v1"
    );
    let cfg_restored: serde_json::Value =
        serde_json::from_slice(&fs::read(install_dir.join("config/app.json")).unwrap()).unwrap();
    assert_eq!(cfg_restored["port"], 9999);
    assert!(
        cfg_restored.get("sensor").is_none(),
        "config schema must revert to v1: {cfg_restored}"
    );
    let cols_restored = run_sqlite_py(
        &db_path,
        "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print(','.join(r[1] for r in c.execute('PRAGMA table_info(items)')))",
    );
    assert!(
        !cols_restored.contains("note"),
        "DB schema must revert to v1: {cols_restored}"
    );
    let row_restored = run_sqlite_py(
        &db_path,
        "import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); print(c.execute('SELECT id,name FROM items').fetchall())",
    );
    assert!(
        row_restored.contains("user-item"),
        "row_restored={row_restored}"
    );

    let snaps_after_restore = list_snapshots(&bak_dir).unwrap();
    assert!(
        snaps_after_restore.iter().any(|s| s.tag == "pre-restore"),
        "expected pre-restore safety snapshot: {snaps_after_restore:?}"
    );

    // 9. Uninstall removes installed files & HKCU registry value
    let uninst = Command::new(&setup_v2)
        .args([
            "--quiet",
            "--uninstall",
            "--no-auto-backup",
            "--dir",
            install_dir.to_str().unwrap(),
        ])
        .output()
        .unwrap();
    assert_eq!(
        uninst.status.code(),
        Some(exit_code::SUCCESS),
        "uninstall failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&uninst.stdout),
        String::from_utf8_lossy(&uninst.stderr)
    );
    assert!(!install_dir.join("app.exe").exists());
    assert!(!install_dir.join("install-receipt.json").exists());
    assert!(!install_dir.join("shortcuts/M2App.lnk").exists());
    assert_eq!(
        reg_read(RegHive::Hkcu, &reg_subkey, "Version").unwrap(),
        None
    );
    assert_eq!(
        reg_read(RegHive::Hkcu, &arp_subkey, "DisplayName").unwrap(),
        None
    );
}
