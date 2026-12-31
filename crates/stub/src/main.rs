//! `tinpack-stub.exe` — Self-extracting installer and standalone maintenance runtime.
#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use clap::Parser;
use tinpack_core::archive::read_ui_bundle_from_packed_exe;
use tinpack_core::container::{ContainerKind, inspect_container};
use tinpack_core::engine::{
    InstallOptions, run_backup, run_install, run_restore, run_uninstall_with_options,
};
use tinpack_core::exit_code;
use tinpack_core::logging::{RunLogger, default_log_path};
use tinpack_core::manifest::{InstallScope, TinPackManifest};
use tinpack_core::receipt::InstallReceipt;
use tinpack_core::win32;
use tinpack_core::{Result, TinPackError};
use tinpack_ui::{UiLaunchConfig, demo_installed_receipt, demo_manifest, launch_installer_ui};

#[derive(Debug, Parser)]
#[command(name = "tinpack-stub", about = "TinPack Setup & Maintenance Runtime")]
struct Cli {
    /// Run silently without interactive UI (also accepts `/S`).
    #[arg(long, short = 'q')]
    quiet: bool,
    /// Override installation target directory.
    #[arg(long)]
    dir: Option<PathBuf>,
    /// Override install scope (`per_user` or `per_machine`).
    #[arg(long)]
    scope: Option<String>,
    /// Comma-separated component IDs to install.
    #[arg(long)]
    components: Option<String>,
    /// Wizard answer key=value pair (repeatable).
    #[arg(long = "set")]
    set_values: Vec<String>,
    /// Path to a TOML or JSON answers file.
    #[arg(long)]
    answers: Option<PathBuf>,
    /// Show the execution plan without modifying disk.
    #[arg(long)]
    dry_run: bool,
    /// Compute and display unified file/config/DB diff preview.
    #[arg(long)]
    diff: bool,
    /// Modify installed components without enforcing upgrade version checks.
    #[arg(long)]
    modify: bool,
    /// Uninstall an existing installation.
    #[arg(long)]
    uninstall: bool,
    /// Verify and repair missing or corrupted files.
    #[arg(long)]
    repair: bool,
    /// Allow installing an older version over a newer version.
    #[arg(long)]
    allow_downgrade: bool,
    /// Attempt graceful shutdown of apps locking target files via Restart Manager.
    #[arg(long)]
    close_apps: bool,
    /// Create a manual `.tpbak` snapshot of an installed application.
    #[arg(long)]
    backup: bool,
    /// Override the snapshot backup directory.
    #[arg(long)]
    backup_dir: Option<PathBuf>,
    /// Tag label attached to a manual backup snapshot.
    #[arg(long, default_value = "manual")]
    backup_tag: String,
    /// Mark a manual backup snapshot as golden/locked (exempt from pruning).
    #[arg(long)]
    backup_lock: bool,
    /// Restore an installed application from a snapshot ID or `.tpbak` path.
    #[arg(long)]
    restore: Option<String>,
    /// Skip automatic pre-upgrade / pre-uninstall snapshot creation.
    #[arg(long)]
    no_auto_backup: bool,
    /// Internal helper: wait for `--wait-pid` to exit, then delete target executable.
    #[arg(long)]
    self_delete: Option<PathBuf>,
    /// PID to wait on when running `--self-delete`.
    #[arg(long, default_value_t = 0)]
    wait_pid: u32,
    /// Optional path to elevated state handoff JSON file.
    #[arg(long)]
    elevated_state: Option<PathBuf>,
    /// Custom log file path.
    #[arg(long)]
    log: Option<PathBuf>,
    /// Stream NDJSON progress events to stdout.
    #[arg(long)]
    json_progress: bool,
    /// Launch the Floating UI in interactive preview mode without touching disk.
    #[arg(long)]
    ui_demo: bool,
    /// Launch the Floating UI demo simulating an already-installed product.
    #[arg(long)]
    ui_demo_installed: bool,
    /// Force software WARP rendering fallback for the UI.
    #[arg(long)]
    force_warp: bool,
    /// Automatically close the UI after the given milliseconds (automated smoke test).
    #[arg(long)]
    smoke_exit_ms: Option<u64>,
    /// Override UI theme (`dark`, `light`, or `system`) in demo mode.
    #[arg(long)]
    theme: Option<String>,
    /// Override UI locale (`ko` or `en`) in demo mode.
    #[arg(long)]
    lang: Option<String>,
    /// Capture 6 curated UI screenshots into the given directory and exit.
    #[arg(long)]
    capture_dir: Option<PathBuf>,
}

fn main() {
    let args: Vec<String> = std::env::args()
        .map(|a| {
            if a.eq_ignore_ascii_case("/S") {
                "--quiet".to_owned()
            } else {
                a
            }
        })
        .collect();
    if should_attach_parent_console(&args) {
        win32::attach_parent_console_if_needed();
    }
    let cli = Cli::parse_from(args);
    let code = run(cli);
    // Use process::exit so Windows receives full MSI exit codes (> 255 such as 1603/1638/3010).
    std::process::exit(code);
}

fn should_attach_parent_console(args: &[String]) -> bool {
    args.iter().skip(1).any(|arg| {
        matches!(
            arg.as_str(),
            "-h" | "--help"
                | "-V"
                | "--version"
                | "-q"
                | "--quiet"
                | "--dry-run"
                | "--diff"
                | "--backup"
                | "--restore"
                | "--uninstall"
                | "--repair"
                | "--modify"
                | "--json-progress"
        )
    })
}

fn run(cli: Cli) -> i32 {
    // 1. Self-delete helper mode (exits immediately without opening installer logs).
    if let Some(ref target) = cli.self_delete {
        return match win32::run_self_delete_wait(target, cli.wait_pid) {
            Ok(()) => exit_code::SUCCESS,
            Err(err) => {
                eprintln!("error: {err}");
                exit_code::FATAL_ERROR
            }
        };
    }

    let exe_path = match std::env::current_exe() {
        Ok(p) => p,
        Err(err) => {
            eprintln!("error: failed to locate current executable: {err}");
            return exit_code::FATAL_ERROR;
        }
    };

    // 1b. Interactive UI demo mode (zero disk writes unless `--capture-dir` is passed).
    if cli.ui_demo || cli.ui_demo_installed {
        let mut manifest = demo_manifest();
        if let Some(ref t) = cli.theme {
            manifest.branding.theme.clone_from(t);
        }
        if let Some(ref l) = cli.lang {
            manifest.i18n.default_locale.clone_from(l);
        }
        let existing_receipt = cli
            .ui_demo_installed
            .then(|| demo_installed_receipt(&manifest));
        let cfg = UiLaunchConfig {
            exe_path,
            manifest,
            existing_receipt,
            initial_dir: cli.dir,
            initial_scope: None,
            initial_backup_dir: cli.backup_dir,
            force_warp: cli.force_warp,
            demo_mode: true,
            smoke_exit_ms: cli.smoke_exit_ms,
            capture_dir: cli.capture_dir,
            brand_logo_bytes: None,
        };
        return match launch_installer_ui(cfg) {
            Ok(code) => code,
            Err(err) => {
                eprintln!("error: {err}");
                exit_code::FATAL_ERROR
            }
        };
    }

    let log_path = cli
        .log
        .clone()
        .or_else(|| Some(default_log_path("tinpack-stub")));
    let logger = match RunLogger::new(log_path.as_deref(), cli.json_progress) {
        Ok(l) => l,
        Err(err) => {
            eprintln!("warning: could not open log file ({err}); continuing without file log");
            RunLogger::silent()
        }
    };

    let install_target = cli.dir.clone().unwrap_or_else(|| {
        exe_path
            .parent()
            .map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    });

    // 2. Manual backup mode
    if cli.backup {
        return match run_backup(
            &install_target,
            cli.backup_dir.as_deref(),
            &cli.backup_tag,
            cli.backup_lock,
            &logger,
        ) {
            Ok(meta) => {
                if cli.json_progress {
                    match serde_json::to_string(&meta) {
                        Ok(json) => println!("{json}"),
                        Err(err) => {
                            eprintln!("error: {err}");
                            return exit_code::FATAL_ERROR;
                        }
                    }
                } else {
                    println!(
                        "backup: {} (v{}, tag={}, locked={})",
                        meta.id, meta.version, meta.tag, meta.locked
                    );
                }
                exit_code::SUCCESS
            }
            Err(err) => map_error_to_exit(&err, &logger),
        };
    }

    // 3. Snapshot restore mode
    if let Some(ref id_or_path) = cli.restore {
        return match run_restore(
            &install_target,
            cli.backup_dir.as_deref(),
            id_or_path,
            &logger,
        ) {
            Ok(meta) => {
                if cli.json_progress {
                    match serde_json::to_string(&meta) {
                        Ok(json) => println!("{json}"),
                        Err(err) => {
                            eprintln!("error: {err}");
                            return exit_code::FATAL_ERROR;
                        }
                    }
                } else {
                    println!("restored: {} (v{})", meta.id, meta.version);
                }
                exit_code::SUCCESS
            }
            Err(err) => map_error_to_exit(&err, &logger),
        };
    }

    let kind = match inspect_container(&exe_path) {
        Ok(k) => k,
        Err(err) => {
            logger.error(&err.to_string());
            eprintln!("error: {err}");
            return exit_code::FATAL_ERROR;
        }
    };

    // 3b. Interactive Design B GUI mode when no headless CLI flag was supplied.
    let headless = cli.quiet
        || cli.dry_run
        || cli.diff
        || cli.backup
        || cli.restore.is_some()
        || cli.json_progress
        || cli.uninstall
        || cli.repair
        || cli.modify
        || cli.elevated_state.is_some();
    if !headless {
        let parsed_scope = match cli.scope.as_deref() {
            Some("per_user") => Some(InstallScope::PerUser),
            Some("per_machine") => Some(InstallScope::PerMachine),
            _ => None,
        };
        let ui_cfg = match &kind {
            ContainerKind::Packed { footer, .. } => {
                let bundle = match read_ui_bundle_from_packed_exe(&exe_path, footer) {
                    Ok(b) => b,
                    Err(err) => return map_error_to_exit(&err, &logger),
                };
                let existing_receipt = InstallReceipt::load_optional(&install_target)
                    .ok()
                    .flatten();
                UiLaunchConfig {
                    exe_path: exe_path.clone(),
                    manifest: bundle.manifest,
                    existing_receipt,
                    initial_dir: cli.dir.clone(),
                    initial_scope: parsed_scope,
                    initial_backup_dir: cli.backup_dir.clone(),
                    force_warp: cli.force_warp,
                    demo_mode: false,
                    smoke_exit_ms: cli.smoke_exit_ms,
                    capture_dir: None,
                    brand_logo_bytes: bundle.logo_bytes,
                }
            }
            ContainerKind::Standalone => {
                let receipt = match InstallReceipt::load_optional(&install_target) {
                    Ok(Some(r)) => r,
                    Ok(None) => {
                        return map_error_to_exit(
                            &TinPackError::ReceiptNotFound(install_target),
                            &logger,
                        );
                    }
                    Err(err) => return map_error_to_exit(&err, &logger),
                };
                let manifest = manifest_from_receipt(&receipt);
                UiLaunchConfig {
                    exe_path: exe_path.clone(),
                    manifest,
                    existing_receipt: Some(receipt),
                    initial_dir: Some(install_target),
                    initial_scope: parsed_scope,
                    initial_backup_dir: cli.backup_dir.clone(),
                    force_warp: cli.force_warp,
                    demo_mode: false,
                    smoke_exit_ms: cli.smoke_exit_ms,
                    capture_dir: None,
                    brand_logo_bytes: None,
                }
            }
        };
        return match launch_installer_ui(ui_cfg) {
            Ok(code) => code,
            Err(err) => map_error_to_exit(&err, &logger),
        };
    }

    let outcome = match (kind, cli.uninstall) {
        (ContainerKind::Standalone, _) | (ContainerKind::Packed { .. }, true) => {
            run_uninstall_with_options(
                &install_target,
                cli.dry_run,
                cli.backup_dir.as_deref(),
                cli.no_auto_backup,
                &logger,
            )
        }
        (ContainerKind::Packed { .. }, false) => match build_options(&cli) {
            Ok(opts) => run_install(&exe_path, &opts, &logger),
            Err(err) => Err(err),
        },
    };

    match outcome {
        Ok(res) => {
            if cli.json_progress {
                if let Some(ref preview) = res.change_preview
                    && let Ok(json) = serde_json::to_string(preview)
                {
                    println!("{json}");
                }
            } else if cli.diff
                && let Some(ref preview) = res.change_preview
            {
                print!("{}", preview.format_text());
            } else if cli.dry_run {
                for step in &res.planned_steps {
                    println!("[dry-run] {step}");
                }
            } else {
                println!(
                    "success: {} v{} ({} step(s))",
                    res.install_dir.display(),
                    res.version,
                    res.executed_count
                );
            }
            res.exit_code
        }
        Err(ref err) => map_error_to_exit(err, &logger),
    }
}

fn map_error_to_exit(err: &TinPackError, logger: &RunLogger) -> i32 {
    match err {
        TinPackError::AlreadyRunning(name) => {
            let msg = format!("another instance is already running ({name})");
            logger.error(&msg);
            eprintln!("error: {msg}");
            exit_code::ANOTHER_INSTALL_IN_PROGRESS
        }
        TinPackError::HigherVersionInstalled { installed, target } => {
            let msg = format!(
                "higher version {installed} is already installed (package is {target}); pass --allow-downgrade to override"
            );
            logger.error(&msg);
            eprintln!("error: {msg}");
            exit_code::HIGHER_VERSION_INSTALLED
        }
        other => {
            logger.error(&other.to_string());
            eprintln!("error: {other}");
            exit_code::FATAL_ERROR
        }
    }
}

fn build_options(cli: &Cli) -> Result<InstallOptions> {
    let scope = match cli.scope.as_deref() {
        Some("per_user") => Some(InstallScope::PerUser),
        Some("per_machine") => Some(InstallScope::PerMachine),
        Some(other) => {
            return Err(TinPackError::InvalidArg(format!(
                "invalid --scope '{other}' (expected per_user or per_machine)"
            )));
        }
        None => None,
    };

    let components = cli.components.as_deref().map(|csv| {
        csv.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect()
    });

    let mut answers = BTreeMap::new();
    if let Some(ref state_path) = cli.elevated_state {
        load_answers_file(state_path, &mut answers)?;
    }
    if let Some(ref file_path) = cli.answers {
        load_answers_file(file_path, &mut answers)?;
    }
    for pair in &cli.set_values {
        let Some((k, v)) = pair.split_once('=') else {
            return Err(TinPackError::InvalidArg(format!(
                "invalid --set '{pair}' (expected KEY=VAL)"
            )));
        };
        answers.insert(k.trim().to_owned(), v.to_owned());
    }

    Ok(InstallOptions {
        target_dir: cli.dir.clone(),
        scope,
        components,
        answers,
        dry_run: cli.dry_run,
        diff: cli.diff,
        modify: cli.modify,
        repair: cli.repair,
        allow_downgrade: cli.allow_downgrade,
        close_apps: cli.close_apps,
        backup_dir: cli.backup_dir.clone(),
        no_auto_backup: cli.no_auto_backup,
    })
}

fn load_answers_file(path: &Path, out: &mut BTreeMap<String, String>) -> Result<()> {
    let text = fs::read_to_string(path).map_err(|e| TinPackError::io(path, e))?;
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext == "json" {
        let map: BTreeMap<String, serde_json::Value> = serde_json::from_str(&text)?;
        for (k, v) in map {
            out.insert(k, v.as_str().map_or_else(|| v.to_string(), str::to_owned));
        }
    } else {
        let map: BTreeMap<String, toml::Value> =
            toml::from_str(&text).map_err(|e| TinPackError::ManifestParse(e.to_string()))?;
        for (k, v) in map {
            out.insert(k, v.as_str().map_or_else(|| v.to_string(), str::to_owned));
        }
    }
    Ok(())
}

fn manifest_from_receipt(receipt: &InstallReceipt) -> TinPackManifest {
    let mut m = demo_manifest();
    m.app.id.clone_from(&receipt.app_id);
    m.app.name.clone_from(&receipt.app_id);
    m.app.version.clone_from(&receipt.version);
    m.install.default_scope = receipt.scope;
    m.backup.enabled = receipt.backup_dir.is_some();
    m.update.enabled = false;
    m.config_updates.clear();
    m.db_migrations.clear();
    m.services.clear();
    m.install.license_ko.clear();
    m.install.license_en.clear();
    m
}
