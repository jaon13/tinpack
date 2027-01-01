//! `tinpack-updater.exe` — Language-agnostic CLI/JSON sidecar updater and backup utility.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, CommandFactory, Parser, Subcommand};
use serde::Serialize;
use tinpack_core::backup::{self, SnapshotEntryKind, SnapshotMeta, SnapshotRequest};
use tinpack_core::logging::RunLogger;
use tinpack_core::manifest::InstallScope;
use tinpack_core::receipt::InstallReceipt;
use tinpack_update::coordinator::{
    ApplyOptions, DiffTarget, STAGING_DIR_NAME, StagedUpdateMeta, apply_update, check_feed,
    check_installer_exe, diff_update, rollback_last, stage_update,
};
use tinpack_update::error::{Result, UpdateError};

#[derive(Debug, Parser)]
#[command(
    name = "tinpack-updater",
    about = "TinPack signed static-feed, delta patch, and snapshot backup CLI"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Check a signed feed or offline Setup.exe for available updates.
    Check {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long, conflicts_with = "installer")]
        source: Option<String>,
        #[arg(long, conflicts_with = "source")]
        installer: Option<PathBuf>,
        #[arg(long)]
        pubkey: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Preview file, config, and database differences before updating or restoring.
    Diff {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long, conflicts_with_all = ["installer", "snapshot"])]
        source: Option<String>,
        #[arg(long, conflicts_with_all = ["source", "snapshot"])]
        installer: Option<PathBuf>,
        #[arg(long, conflicts_with_all = ["source", "installer"])]
        snapshot: Option<String>,
        #[arg(long)]
        pubkey: Option<String>,
        #[arg(long)]
        backup_dir: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Download, verify, and stage an update (prefers delta, falls back to full).
    Stage {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long)]
        source: Option<String>,
        #[arg(long)]
        pubkey: Option<String>,
        #[arg(long)]
        json: bool,
    },
    /// Atomically apply a staged, feed-sourced, or offline Setup.exe update.
    Apply {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long, conflicts_with = "installer")]
        source: Option<String>,
        #[arg(long, conflicts_with = "source")]
        installer: Option<PathBuf>,
        #[arg(long)]
        pubkey: Option<String>,
        #[arg(long)]
        wait_pid: Option<u32>,
        /// Close processes locking target files via Restart Manager before swapping.
        #[arg(long)]
        now: bool,
        #[arg(long)]
        relaunch: bool,
        #[arg(long)]
        no_backup: bool,
        #[arg(long)]
        backup_dir: Option<PathBuf>,
        #[arg(long)]
        allow_downgrade: bool,
        #[arg(long)]
        json: bool,
    },
    /// Roll back to the most recent `.tpbak` snapshot.
    Rollback {
        #[arg(long)]
        dir: Option<PathBuf>,
        #[arg(long)]
        backup_dir: Option<PathBuf>,
        #[arg(long)]
        json: bool,
    },
    /// Manage `.tpbak` equipment backup snapshots.
    Backup {
        #[command(subcommand)]
        action: BackupCommands,
    },
}

#[derive(Debug, Subcommand)]
enum BackupCommands {
    /// Create a manual `.tpbak` snapshot of the current installation.
    Create {
        #[command(flatten)]
        common: BackupCommonArgs,
        #[arg(long, default_value = "")]
        tag: String,
        #[arg(long)]
        lock: bool,
    },
    /// List `.tpbak` snapshots in the backup store.
    List {
        #[command(flatten)]
        common: BackupCommonArgs,
    },
    /// Lock a snapshot so automatic pruning never removes it.
    Lock {
        id: String,
        #[command(flatten)]
        common: BackupCommonArgs,
    },
    /// Unlock a golden snapshot so automatic pruning may remove it.
    Unlock {
        id: String,
        #[command(flatten)]
        common: BackupCommonArgs,
    },
    /// Restore a snapshot by ID or direct `.tpbak` file path.
    Restore {
        id_or_file: String,
        #[command(flatten)]
        common: BackupCommonArgs,
    },
    /// Export a `.tpbak` snapshot to a directory or explicit path for offline transfer.
    Export {
        id: String,
        #[arg(long)]
        out: PathBuf,
        #[command(flatten)]
        common: BackupCommonArgs,
    },
    /// Import an external `.tpbak` archive into the backup store.
    Import {
        file: PathBuf,
        #[command(flatten)]
        common: BackupCommonArgs,
    },
}

#[derive(Debug, Args)]
struct BackupCommonArgs {
    #[arg(long)]
    dir: Option<PathBuf>,
    #[arg(long)]
    backup_dir: Option<PathBuf>,
    #[arg(long)]
    json: bool,
}

#[derive(Debug, Serialize)]
struct StageOutput {
    staged: bool,
    #[serde(flatten)]
    meta: StagedUpdateMeta,
}

#[derive(Debug, Serialize)]
struct ExportOutput {
    id: String,
    exported_path: String,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(command) = cli.command else {
        if let Err(err) = Cli::command().print_help() {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
        println!();
        return ExitCode::SUCCESS;
    };
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Commands) -> Result<()> {
    match command {
        Commands::Check {
            dir,
            source,
            installer,
            pubkey,
            json,
        } => cmd_check(
            &resolve_install_dir(dir),
            source.as_deref(),
            installer.as_deref(),
            pubkey.as_deref(),
            json,
        ),
        Commands::Diff {
            dir,
            source,
            installer,
            snapshot,
            pubkey,
            backup_dir,
            json,
        } => cmd_diff(
            &resolve_install_dir(dir),
            source.as_deref(),
            installer.as_deref(),
            snapshot.as_deref(),
            pubkey.as_deref(),
            backup_dir.as_deref(),
            json,
        ),
        Commands::Stage {
            dir,
            source,
            pubkey,
            json,
        } => cmd_stage(
            &resolve_install_dir(dir),
            source.as_deref(),
            pubkey.as_deref(),
            json,
        ),
        Commands::Apply {
            dir,
            source,
            installer,
            pubkey,
            wait_pid,
            now,
            relaunch,
            no_backup,
            backup_dir,
            allow_downgrade,
            json,
        } => {
            let opts = ApplyOptions {
                source_override: source,
                pubkey_override: pubkey,
                installer_exe: installer,
                wait_pid,
                close_apps: now,
                relaunch,
                no_backup,
                allow_downgrade,
                backup_dir_override: backup_dir,
            };
            cmd_apply(&resolve_install_dir(dir), &opts, json)
        }
        Commands::Rollback {
            dir,
            backup_dir,
            json,
        } => cmd_rollback(&resolve_install_dir(dir), backup_dir.as_deref(), json),
        Commands::Backup { action } => cmd_backup(action),
    }
}

fn cmd_check(
    install_dir: &Path,
    source: Option<&str>,
    installer: Option<&Path>,
    pubkey: Option<&str>,
    json: bool,
) -> Result<()> {
    let result = match installer {
        Some(exe) => check_installer_exe(install_dir, exe)?,
        None => check_feed(install_dir, source, pubkey)?,
    };

    if json {
        print_json(&result)?;
    } else if result.update_available {
        println!(
            "update available: {} -> {} (mode={}, size={} bytes, channel={})",
            result.current_version,
            result.latest_version,
            result.mode,
            result.size_bytes,
            result.channel
        );
        if !result.notes_ko.is_empty() {
            println!("notes (ko): {}", result.notes_ko);
        }
        if !result.notes_en.is_empty() {
            println!("notes (en): {}", result.notes_en);
        }
    } else {
        println!(
            "up to date: {} (latest {}, channel={})",
            result.current_version, result.latest_version, result.channel
        );
    }
    Ok(())
}

fn cmd_diff(
    install_dir: &Path,
    source: Option<&str>,
    installer: Option<&Path>,
    snapshot: Option<&str>,
    pubkey: Option<&str>,
    backup_dir: Option<&Path>,
    json: bool,
) -> Result<()> {
    let target = if let Some(exe) = installer {
        DiffTarget::Installer(exe)
    } else if let Some(snap_id) = snapshot {
        DiffTarget::Snapshot(snap_id)
    } else if source.is_some() || pubkey.is_some() {
        DiffTarget::Feed {
            source_override: source,
            pubkey_override: pubkey,
        }
    } else if install_dir
        .join(STAGING_DIR_NAME)
        .join(tinpack_update::STAGED_META_FILENAME)
        .is_file()
    {
        DiffTarget::Staged
    } else {
        DiffTarget::Feed {
            source_override: None,
            pubkey_override: None,
        }
    };

    let preview = diff_update(install_dir, target, backup_dir)?;
    if json {
        print_json(&preview)?;
    } else {
        print!("{}", preview.format_text());
    }
    Ok(())
}

fn cmd_stage(
    install_dir: &Path,
    source: Option<&str>,
    pubkey: Option<&str>,
    json: bool,
) -> Result<()> {
    let meta = stage_update(install_dir, source, pubkey)?;
    if json {
        print_json(&StageOutput { staged: true, meta })?;
    } else {
        let fallback_note = if meta.fell_back_to_full {
            " (fell back to full)"
        } else {
            ""
        };
        println!(
            "staged: {} -> {} via {}{fallback_note} ({} file(s), {} deleted)",
            meta.from_version,
            meta.to_version,
            meta.mode,
            meta.staged_files.len(),
            meta.deleted_files.len()
        );
    }
    Ok(())
}

fn cmd_apply(install_dir: &Path, opts: &ApplyOptions, json: bool) -> Result<()> {
    let logger = RunLogger::silent();
    let outcome = apply_update(install_dir, opts, &logger)?;
    if json {
        print_json(&outcome)?;
    } else {
        let snap_note = outcome
            .backup_snapshot_id
            .as_deref()
            .map_or("none".to_owned(), str::to_owned);
        println!(
            "applied: {} -> {} (mode={}, updated={}, removed={}, backup={}, relaunched={})",
            outcome.from_version,
            outcome.to_version,
            outcome.mode,
            outcome.files_updated,
            outcome.files_removed,
            snap_note,
            outcome.relaunched
        );
    }
    Ok(())
}

fn cmd_rollback(install_dir: &Path, backup_dir: Option<&Path>, json: bool) -> Result<()> {
    let logger = RunLogger::silent();
    let meta = rollback_last(install_dir, backup_dir, &logger)?;
    if json {
        print_json(&meta)?;
    } else {
        println!(
            "rolled back to snapshot {} (version {}, tag '{}')",
            meta.id, meta.version, meta.tag
        );
    }
    Ok(())
}

fn cmd_backup(action: BackupCommands) -> Result<()> {
    match action {
        BackupCommands::Create { common, tag, lock } => {
            let install_dir = resolve_install_dir(common.dir);
            let store_dir = resolve_backup_store_dir(&install_dir, common.backup_dir.as_deref())?;
            let req = SnapshotRequest {
                install_dir,
                store_dir,
                tag,
                locked: lock,
                include_paths: Vec::new(),
                exclude_globs: vec![
                    format!("{STAGING_DIR_NAME}/**"),
                    "*.tmp".to_owned(),
                    "logs/**".to_owned(),
                ],
                include_db: false,
                db_paths: Vec::new(),
                include_registry: false,
                include_service_config: false,
                compression_level: 3,
                max_snapshots: 5,
                registry_meta: None,
                service_meta: None,
            };
            let meta = backup::create_snapshot(&req)?;
            if common.json {
                print_json(&meta)?;
            } else {
                println!(
                    "created snapshot {} (v{}, locked={}, size={} bytes, sha256={})",
                    meta.id,
                    meta.version,
                    meta.locked,
                    meta.archive_size_bytes,
                    meta.archive_sha256
                );
            }
            Ok(())
        }
        BackupCommands::List { common } => {
            let install_dir = resolve_install_dir(common.dir);
            let store_dir = resolve_backup_store_dir(&install_dir, common.backup_dir.as_deref())?;
            let snapshots = backup::list_snapshots(&store_dir)?;
            if common.json {
                print_json(&snapshots)?;
            } else if snapshots.is_empty() {
                println!("no snapshots found in {}", store_dir.display());
            } else {
                for snap in snapshots {
                    print_snapshot_line(&snap);
                }
            }
            Ok(())
        }
        BackupCommands::Lock { id, common } => {
            let install_dir = resolve_install_dir(common.dir);
            let store_dir = resolve_backup_store_dir(&install_dir, common.backup_dir.as_deref())?;
            let meta = backup::lock_snapshot(&store_dir, &id)?;
            if common.json {
                print_json(&meta)?;
            } else {
                println!("locked snapshot {} (v{})", meta.id, meta.version);
            }
            Ok(())
        }
        BackupCommands::Unlock { id, common } => {
            let install_dir = resolve_install_dir(common.dir);
            let store_dir = resolve_backup_store_dir(&install_dir, common.backup_dir.as_deref())?;
            let meta = backup::unlock_snapshot(&store_dir, &id)?;
            if common.json {
                print_json(&meta)?;
            } else {
                println!("unlocked snapshot {} (v{})", meta.id, meta.version);
            }
            Ok(())
        }
        BackupCommands::Restore { id_or_file, common } => {
            let install_dir = resolve_install_dir(common.dir);
            let store_dir = resolve_backup_store_dir(&install_dir, common.backup_dir.as_deref())?;
            let tpbak_path = backup::find_snapshot_path(&store_dir, &id_or_file)?;
            let manifest = backup::inspect_snapshot(&tpbak_path)?;
            let mut db_restore_map = BTreeMap::new();
            for entry in &manifest.files {
                if entry.kind == SnapshotEntryKind::Database {
                    db_restore_map
                        .insert(entry.rel_path.clone(), install_dir.join(&entry.rel_path));
                }
            }
            let logger = RunLogger::silent();
            let meta = backup::restore_snapshot(
                &store_dir,
                &id_or_file,
                &install_dir,
                &db_restore_map,
                false,
                &logger,
            )?;
            if common.json {
                print_json(&meta)?;
            } else {
                println!("restored snapshot {} (v{})", meta.id, meta.version);
            }
            Ok(())
        }
        BackupCommands::Export { id, out, common } => {
            let install_dir = resolve_install_dir(common.dir);
            let store_dir = resolve_backup_store_dir(&install_dir, common.backup_dir.as_deref())?;
            let exported = backup::export_snapshot(&store_dir, &id, &out)?;
            if common.json {
                print_json(&ExportOutput {
                    id,
                    exported_path: exported.to_string_lossy().into_owned(),
                })?;
            } else {
                println!("exported snapshot {id} to {}", exported.display());
            }
            Ok(())
        }
        BackupCommands::Import { file, common } => {
            let install_dir = resolve_install_dir(common.dir);
            let store_dir = resolve_backup_store_dir(&install_dir, common.backup_dir.as_deref())?;
            let meta = backup::import_snapshot(&file, &store_dir)?;
            if common.json {
                print_json(&meta)?;
            } else {
                println!(
                    "imported snapshot {} (v{}, size={} bytes)",
                    meta.id, meta.version, meta.archive_size_bytes
                );
            }
            Ok(())
        }
    }
}

fn resolve_install_dir(explicit: Option<PathBuf>) -> PathBuf {
    if let Some(dir) = explicit {
        return dir;
    }
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."))
}

fn resolve_backup_store_dir(install_dir: &Path, override_dir: Option<&Path>) -> Result<PathBuf> {
    if let Some(dir) = override_dir {
        return Ok(dir.to_path_buf());
    }
    let receipt = InstallReceipt::load_optional(install_dir)?
        .ok_or_else(|| UpdateError::ReceiptNotFound(install_dir.to_path_buf()))?;
    if let Some(ref saved) = receipt.backup_dir
        && !saved.trim().is_empty()
    {
        return Ok(PathBuf::from(saved));
    }
    let base = match receipt.scope {
        InstallScope::PerMachine => {
            std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_owned())
        }
        InstallScope::PerUser => std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
    };
    Ok(PathBuf::from(base).join(&receipt.app_id).join("backups"))
}

fn print_snapshot_line(snap: &SnapshotMeta) {
    let lock_flag = if snap.locked { " [LOCKED]" } else { "" };
    println!(
        "{}  v{}  tag='{}'{}  {} bytes  sha256={}",
        snap.id, snap.version, snap.tag, lock_flag, snap.archive_size_bytes, snap.archive_sha256
    );
}

fn print_json<T: Serialize>(value: &T) -> Result<()> {
    let text = serde_json::to_string_pretty(value)?;
    println!("{text}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_all_cli_subcommands() {
        let check = Cli::try_parse_from([
            "tinpack-updater",
            "check",
            "--dir",
            "C:\\App",
            "--source",
            "https://example.com/feed",
            "--json",
        ])
        .unwrap();
        assert!(matches!(
            check.command,
            Some(Commands::Check { json: true, .. })
        ));

        let check_inst = Cli::try_parse_from([
            "tinpack-updater",
            "check",
            "--installer",
            "Setup-1.1.0.exe",
            "--json",
        ])
        .unwrap();
        assert!(matches!(
            check_inst.command,
            Some(Commands::Check {
                installer: Some(_),
                ..
            })
        ));

        // --source and --installer are mutually exclusive.
        assert!(
            Cli::try_parse_from([
                "tinpack-updater",
                "check",
                "--source",
                "https://example.com",
                "--installer",
                "Setup.exe",
            ])
            .is_err()
        );

        let diff_snap =
            Cli::try_parse_from(["tinpack-updater", "diff", "--snapshot", "snap-1", "--json"])
                .unwrap();
        assert!(matches!(
            diff_snap.command,
            Some(Commands::Diff {
                snapshot: Some(_),
                ..
            })
        ));

        let apply = Cli::try_parse_from([
            "tinpack-updater",
            "apply",
            "--wait-pid",
            "1234",
            "--now",
            "--relaunch",
            "--no-backup",
            "--json",
        ])
        .unwrap();
        assert!(matches!(
            apply.command,
            Some(Commands::Apply {
                wait_pid: Some(1234),
                now: true,
                relaunch: true,
                no_backup: true,
                ..
            })
        ));

        let b_export = Cli::try_parse_from([
            "tinpack-updater",
            "backup",
            "export",
            "snap-1",
            "--out",
            "D:\\usb",
            "--json",
        ])
        .unwrap();
        assert!(matches!(
            b_export.command,
            Some(Commands::Backup {
                action: BackupCommands::Export { .. }
            })
        ));

        assert!(
            Cli::try_parse_from(["tinpack-updater"])
                .unwrap()
                .command
                .is_none()
        );
    }

    #[test]
    fn resolves_backup_dir_override_without_receipt() {
        let dir = PathBuf::from("nonexistent-install-dir");
        let custom = PathBuf::from("custom-backup-dir");
        let resolved = resolve_backup_store_dir(&dir, Some(&custom)).unwrap();
        assert_eq!(resolved, custom);
    }
}
