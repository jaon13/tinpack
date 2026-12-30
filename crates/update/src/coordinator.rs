//! Update check, diff preview, background staging (with automatic full fallback), atomic apply, and rollback.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tinpack_core::actions::{CommitReceiptAction, DeployFileAction, RemoveFileAction};
use tinpack_core::archive::{
    extract_payload_to_staging, read_manifest_from_packed_exe, validate_safe_rel_path,
};
use tinpack_core::backup::{self, SnapshotEntryKind, SnapshotMeta, SnapshotRequest};
use tinpack_core::container::{ContainerKind, inspect_container};
use tinpack_core::diff::{
    ChangePreview, ChangeSummaryCounts, FileDiffEntry, FileDiffKind, preview_restore_diff,
};
use tinpack_core::engine::{InstallOptions, run_install};
use tinpack_core::journal::{Action, ActionJournal, ExecutionContext};
use tinpack_core::logging::{RunLogger, now_unix};
use tinpack_core::manifest::InstallScope;
use tinpack_core::receipt::{InstallReceipt, InstalledFileRecord, compute_file_plan};
use tinpack_core::win32;

use crate::delta::{
    apply_delta_to_staging, extract_full_to_staging, inspect_delta_manifest, sha256_bytes,
    sha256_file,
};
use crate::error::{Result, UpdateError};
use crate::feed::{DeltaFileOp, ReleaseFeed};
use crate::transport::{FeedSource, fetch_artifact_bytes, fetch_verified_feed};

/// Directory created inside `install_dir` to hold verified staged updates before atomic apply.
pub const STAGING_DIR_NAME: &str = ".tinpack-update-staging";
/// Metadata file describing the currently staged update.
pub const STAGED_META_FILENAME: &str = "staged-update.json";
/// Subdirectory inside [`STAGING_DIR_NAME`] holding verified payload files ready to swap in.
pub const STAGED_FILES_SUBDIR: &str = "files";

/// Result of checking a feed or offline `Setup.exe`, matching `SPEC.md §9.3`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CheckResult {
    pub update_available: bool,
    pub current_version: String,
    pub latest_version: String,
    pub channel: String,
    pub notes_ko: String,
    pub notes_en: String,
    pub size_bytes: u64,
    pub mode: String,
}

/// Metadata persisted in `.tinpack-update-staging/staged-update.json` after [`stage_update`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StagedUpdateMeta {
    pub app_id: String,
    pub from_version: String,
    pub to_version: String,
    pub channel: String,
    pub mode: String,
    pub archive_sha256: String,
    pub fell_back_to_full: bool,
    pub notes_ko: String,
    pub notes_en: String,
    pub staged_files: BTreeMap<String, String>,
    pub deleted_files: Vec<String>,
    pub staged_at_unix: u64,
}

/// Options controlling [`apply_update`].
#[derive(Debug, Clone, Default)]
pub struct ApplyOptions {
    pub source_override: Option<String>,
    pub pubkey_override: Option<String>,
    pub installer_exe: Option<PathBuf>,
    pub wait_pid: Option<u32>,
    pub close_apps: bool,
    pub relaunch: bool,
    pub no_backup: bool,
    pub allow_downgrade: bool,
    pub backup_dir_override: Option<PathBuf>,
}

/// Outcome returned by [`apply_update`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApplyOutcome {
    pub applied: bool,
    pub from_version: String,
    pub to_version: String,
    pub mode: String,
    pub backup_snapshot_id: Option<String>,
    pub files_updated: usize,
    pub files_removed: usize,
    pub relaunched: bool,
}

/// Source target inspected by [`diff_update`].
#[derive(Debug, Clone, Copy)]
pub enum DiffTarget<'a> {
    Feed {
        source_override: Option<&'a str>,
        pubkey_override: Option<&'a str>,
    },
    Staged,
    Installer(&'a Path),
    Snapshot(&'a str),
}

/// Check a signed static feed against the receipt in `install_dir`.
pub fn check_feed(
    install_dir: &Path,
    source_override: Option<&str>,
    pubkey_override: Option<&str>,
) -> Result<CheckResult> {
    let receipt = load_receipt(install_dir)?;
    let (source, pubkey) = resolve_feed_and_key(&receipt, source_override, pubkey_override)?;
    let feed = fetch_verified_feed(&source, &pubkey)?;
    verify_app_id(&receipt.app_id, &feed.app_id)?;

    let current_ver = parse_semver(&receipt.version)?;
    let latest_ver = parse_semver(&feed.latest_version)?;
    let update_available = latest_ver > current_ver;

    let (mode, size_bytes) = if !update_available {
        ("none".to_owned(), 0)
    } else if let Some(delta) = feed.find_delta_for(&receipt.version) {
        ("delta".to_owned(), delta.size)
    } else {
        ("full".to_owned(), feed.full.size)
    };

    Ok(CheckResult {
        update_available,
        current_version: receipt.version,
        latest_version: feed.latest_version,
        channel: feed.channel,
        notes_ko: feed.notes_ko,
        notes_en: feed.notes_en,
        size_bytes,
        mode,
    })
}

/// Inspect a packed `Setup.exe` PE overlay header/manifest without executing it.
pub fn check_installer_exe(install_dir: &Path, setup_exe: &Path) -> Result<CheckResult> {
    let receipt = load_receipt(install_dir)?;
    let ContainerKind::Packed { footer, .. } = inspect_container(setup_exe)? else {
        return Err(UpdateError::FeedError(format!(
            "executable does not contain a TinPack payload: {}",
            setup_exe.display()
        )));
    };
    let manifest = read_manifest_from_packed_exe(setup_exe, &footer)?;
    verify_app_id(&receipt.app_id, &manifest.app.id)?;

    let current_ver = parse_semver(&receipt.version)?;
    let target_ver = parse_semver(&manifest.app.version)?;
    let update_available = target_ver > current_ver;
    let size_bytes = fs::metadata(setup_exe)
        .map_err(|e| UpdateError::io(setup_exe, e))?
        .len();

    Ok(CheckResult {
        update_available,
        current_version: receipt.version,
        latest_version: manifest.app.version,
        channel: manifest.update.channel,
        notes_ko: manifest.app.description_ko,
        notes_en: manifest.app.description_en,
        size_bytes,
        mode: if update_available {
            "installer".to_owned()
        } else {
            "none".to_owned()
        },
    })
}

/// Produce a unified [`ChangePreview`] for a feed, staged directory, offline installer EXE, or snapshot.
pub fn diff_update(
    install_dir: &Path,
    target: DiffTarget<'_>,
    backup_dir_override: Option<&Path>,
) -> Result<ChangePreview> {
    let receipt = load_receipt(install_dir)?;
    match target {
        DiffTarget::Staged => {
            let meta = load_staged_meta(install_dir)?;
            verify_app_id(&receipt.app_id, &meta.app_id)?;
            Ok(preview_from_maps(
                "update_staged",
                &receipt,
                &meta.to_version,
                &meta.staged_files,
                &meta.deleted_files,
            ))
        }
        DiffTarget::Snapshot(id_or_path) => {
            let store_dir = resolve_backup_store_dir(&receipt, backup_dir_override);
            let tpbak = backup::find_snapshot_path(&store_dir, id_or_path)?;
            let manifest = backup::inspect_snapshot(&tpbak)?;
            Ok(preview_restore_diff(&manifest, Some(&receipt)))
        }
        DiffTarget::Installer(setup_exe) => {
            let ContainerKind::Packed { footer, .. } = inspect_container(setup_exe)? else {
                return Err(UpdateError::FeedError(format!(
                    "executable does not contain a TinPack payload: {}",
                    setup_exe.display()
                )));
            };
            let manifest = read_manifest_from_packed_exe(setup_exe, &footer)?;
            verify_app_id(&receipt.app_id, &manifest.app.id)?;
            let temp = create_temp_dir("diff-installer")?;
            let result = (|| {
                let extracted = extract_payload_to_staging(setup_exe, &footer, None, &temp)?;
                let ops = compute_file_plan(Some(&receipt), &extracted.files, install_dir, false)?;
                Ok(tinpack_core::diff::build_install_preview(
                    Some(&receipt.version),
                    &manifest.app.version,
                    &ops,
                    &[],
                    &[],
                ))
            })();
            cleanup_dir_best_effort(&temp);
            result
        }
        DiffTarget::Feed {
            source_override,
            pubkey_override,
        } => {
            let (source, pubkey) =
                resolve_feed_and_key(&receipt, source_override, pubkey_override)?;
            let feed = fetch_verified_feed(&source, &pubkey)?;
            verify_app_id(&receipt.app_id, &feed.app_id)?;
            if let Some(delta) = feed.find_delta_for(&receipt.version) {
                let bytes = fetch_artifact_bytes(&source, &delta.url)?;
                verify_artifact_sha256("delta archive", &bytes, &delta.sha256)?;
                let temp = create_temp_dir("diff-delta")?;
                let archive_path = temp.join("delta.tar.zst");
                let result = (|| {
                    fs::write(&archive_path, &bytes)
                        .map_err(|e| UpdateError::io(&archive_path, e))?;
                    let manifest = inspect_delta_manifest(&archive_path)?;
                    Ok(preview_from_delta_manifest(&receipt.version, &manifest))
                })();
                cleanup_dir_best_effort(&temp);
                result
            } else {
                let bytes = fetch_artifact_bytes(&source, &feed.full.url)?;
                verify_artifact_sha256("full archive", &bytes, &feed.full.sha256)?;
                let temp = create_temp_dir("diff-full")?;
                let archive_path = temp.join("full.tar.zst");
                let extract_dir = temp.join("extract");
                let result = (|| {
                    fs::write(&archive_path, &bytes)
                        .map_err(|e| UpdateError::io(&archive_path, e))?;
                    let hashes = extract_full_to_staging(&archive_path, &extract_dir)?;
                    let deleted = compute_full_deleted_files(&receipt, &hashes);
                    Ok(preview_from_maps(
                        "update_feed",
                        &receipt,
                        &feed.latest_version,
                        &hashes,
                        &deleted,
                    ))
                })();
                cleanup_dir_best_effort(&temp);
                result
            }
        }
    }
}

/// Download, verify, and stage an update into `<install_dir>/.tinpack-update-staging`.
///
/// Automatically prefers a matching `bsdiff+zstd` delta and falls back to the full archive
/// when no delta exists or when [`UpdateError::BaseHashMismatch`] occurs.
pub fn stage_update(
    install_dir: &Path,
    source_override: Option<&str>,
    pubkey_override: Option<&str>,
) -> Result<StagedUpdateMeta> {
    let receipt = load_receipt(install_dir)?;
    let (source, pubkey) = resolve_feed_and_key(&receipt, source_override, pubkey_override)?;
    let feed = fetch_verified_feed(&source, &pubkey)?;
    verify_app_id(&receipt.app_id, &feed.app_id)?;

    let current_ver = parse_semver(&receipt.version)?;
    let latest_ver = parse_semver(&feed.latest_version)?;
    if latest_ver < current_ver {
        return Err(UpdateError::DowngradeRefused {
            current: receipt.version,
            target: feed.latest_version,
        });
    }

    let staging_root = install_dir.join(STAGING_DIR_NAME);
    if staging_root.exists() {
        fs::remove_dir_all(&staging_root).map_err(|e| UpdateError::io(&staging_root, e))?;
    }
    let files_dir = staging_root.join(STAGED_FILES_SUBDIR);
    fs::create_dir_all(&files_dir).map_err(|e| UpdateError::io(&files_dir, e))?;

    let mut fell_back_to_full = false;
    let staged_result = if let Some(delta) = feed.find_delta_for(&receipt.version) {
        let delta_bytes = fetch_artifact_bytes(&source, &delta.url)?;
        verify_artifact_sha256("delta archive", &delta_bytes, &delta.sha256)?;
        let delta_path = staging_root.join("delta.tar.zst");
        fs::write(&delta_path, &delta_bytes).map_err(|e| UpdateError::io(&delta_path, e))?;
        let apply_res = apply_delta_to_staging(install_dir, &delta_path, &files_dir);
        cleanup_file_best_effort(&delta_path);

        match apply_res {
            Ok(delta_manifest) => {
                let (staged_files, deleted_files) = collect_delta_maps(&delta_manifest);
                verify_staged_files_on_disk(&files_dir, &staged_files)?;
                Some(StagedPayload {
                    mode: "delta".to_owned(),
                    archive_sha256: delta.sha256.clone(),
                    staged_files,
                    deleted_files,
                })
            }
            Err(UpdateError::BaseHashMismatch { .. }) => {
                fell_back_to_full = true;
                if files_dir.exists() {
                    fs::remove_dir_all(&files_dir).map_err(|e| UpdateError::io(&files_dir, e))?;
                }
                fs::create_dir_all(&files_dir).map_err(|e| UpdateError::io(&files_dir, e))?;
                None
            }
            Err(other) => return Err(other),
        }
    } else {
        None
    };

    let staged = match staged_result {
        Some(payload) => payload,
        None => stage_full_archive(&source, &feed, &staging_root, &files_dir, &receipt)?,
    };

    let meta = StagedUpdateMeta {
        app_id: feed.app_id,
        from_version: receipt.version,
        to_version: feed.latest_version,
        channel: feed.channel,
        mode: staged.mode,
        archive_sha256: staged.archive_sha256,
        fell_back_to_full,
        notes_ko: feed.notes_ko,
        notes_en: feed.notes_en,
        staged_files: staged.staged_files,
        deleted_files: staged.deleted_files,
        staged_at_unix: now_unix(),
    };

    let meta_path = staging_root.join(STAGED_META_FILENAME);
    let meta_bytes = serde_json::to_vec_pretty(&meta)?;
    fs::write(&meta_path, &meta_bytes).map_err(|e| UpdateError::io(&meta_path, e))?;
    Ok(meta)
}

/// Apply a staged, feed-sourced, or offline `Setup.exe` update atomically with rollback support.
pub fn apply_update(
    install_dir: &Path,
    opts: &ApplyOptions,
    logger: &RunLogger,
) -> Result<ApplyOutcome> {
    if let Some(pid) = opts.wait_pid {
        logger.info(&format!("waiting for process {pid} to exit"));
        wait_for_pid_exit(pid, 60_000);
    }

    if let Some(ref setup_exe) = opts.installer_exe {
        return apply_from_installer_exe(install_dir, setup_exe, opts, logger);
    }

    let meta_path = install_dir
        .join(STAGING_DIR_NAME)
        .join(STAGED_META_FILENAME);
    let meta = if opts.source_override.is_some() || !meta_path.is_file() {
        stage_update(
            install_dir,
            opts.source_override.as_deref(),
            opts.pubkey_override.as_deref(),
        )?
    } else {
        load_staged_meta(install_dir)?
    };

    let receipt = load_receipt(install_dir)?;
    verify_app_id(&receipt.app_id, &meta.app_id)?;

    let current_ver = parse_semver(&receipt.version)?;
    let target_ver = parse_semver(&meta.to_version)?;
    if target_ver < current_ver && !opts.allow_downgrade {
        return Err(UpdateError::DowngradeRefused {
            current: receipt.version,
            target: meta.to_version,
        });
    }

    let staging_root = install_dir.join(STAGING_DIR_NAME);
    let files_dir = staging_root.join(STAGED_FILES_SUBDIR);
    verify_staged_files_on_disk(&files_dir, &meta.staged_files)?;

    // Check Restart Manager locks on existing files that will be replaced or removed.
    let lock_targets = collect_lock_targets(install_dir, &meta);
    if !lock_targets.is_empty() {
        let lockers = win32::find_locking_processes(&lock_targets)?;
        if !lockers.is_empty() {
            if opts.close_apps {
                logger.info("closing processes locking target files via Restart Manager");
                win32::shutdown_locking_processes(&lock_targets)?;
            } else {
                let names: Vec<String> = lockers
                    .iter()
                    .map(|p| format!("{} (pid {})", p.app_name, p.pid))
                    .collect();
                return Err(UpdateError::ProcessLocked(names.join(", ")));
            }
        }
    }

    // Automatic pre-upgrade `.tpbak` snapshot unless explicitly disabled.
    let store_dir = resolve_backup_store_dir(&receipt, opts.backup_dir_override.as_deref());
    let backup_snapshot_id = if !opts.no_backup {
        let req = SnapshotRequest {
            install_dir: install_dir.to_path_buf(),
            store_dir: store_dir.clone(),
            tag: format!("pre-update-{}", receipt.version),
            locked: false,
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
        let snap = backup::create_snapshot(&req)?;
        logger.info(&format!(
            "created pre-update snapshot {} in {}",
            snap.id,
            store_dir.display()
        ));
        Some(snap.id)
    } else {
        None
    };

    let journal_backup = create_temp_dir("apply-rollback")?;
    let mut actions: Vec<Box<dyn Action>> = Vec::new();
    let mut files_updated = 0usize;
    let mut files_removed = 0usize;

    let mut old_records: BTreeMap<&str, &InstalledFileRecord> = BTreeMap::new();
    for rec in &receipt.files {
        old_records.insert(rec.rel_path.as_str(), rec);
    }

    for (rel_path, expected_sha) in &meta.staged_files {
        let safe_rel =
            validate_safe_rel_path(rel_path).map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
        let dest = install_dir.join(&safe_rel);
        let unchanged_on_disk =
            dest.is_file() && sha256_file(&dest).is_ok_and(|disk_sha| disk_sha == *expected_sha);
        if unchanged_on_disk {
            continue;
        }
        let staged_path = files_dir.join(safe_rel);
        actions.push(Box::new(DeployFileAction::new(
            rel_path.clone(),
            staged_path,
            "update",
        )));
        files_updated += 1;
    }

    let mut deleted_set = BTreeSet::new();
    for rel_path in &meta.deleted_files {
        let safe_rel =
            validate_safe_rel_path(rel_path).map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
        let dest = install_dir.join(&safe_rel);
        if !dest.exists() {
            deleted_set.insert(rel_path.as_str());
            continue;
        }
        if let Some(old_rec) = old_records.get(rel_path.as_str())
            && old_rec.preserve_if_modified
            && sha256_file(&dest).is_ok_and(|disk_sha| disk_sha != old_rec.sha256)
        {
            logger.info(&format!("preserving user-modified file {rel_path}"));
            continue;
        }
        actions.push(Box::new(RemoveFileAction::new(rel_path.clone())));
        deleted_set.insert(rel_path.as_str());
        files_removed += 1;
    }

    let new_receipt = build_updated_receipt(&receipt, &meta, &deleted_set, &store_dir);
    actions.push(Box::new(CommitReceiptAction::new(new_receipt)));

    let mut ctx = ExecutionContext {
        install_dir: install_dir.to_path_buf(),
        backup_dir: journal_backup.clone(),
        dry_run: false,
        logger,
    };
    let exec_res = ActionJournal::execute_plan(actions, &mut ctx);
    cleanup_dir_best_effort(&journal_backup);
    exec_res?;

    cleanup_dir_best_effort(&staging_root);

    let relaunched = if opts.relaunch {
        try_relaunch_app(install_dir, logger)
    } else {
        false
    };

    Ok(ApplyOutcome {
        applied: true,
        from_version: receipt.version,
        to_version: meta.to_version,
        mode: meta.mode,
        backup_snapshot_id,
        files_updated,
        files_removed,
        relaunched,
    })
}

/// Roll back `install_dir` to the most recent `.tpbak` snapshot in the backup store.
pub fn rollback_last(
    install_dir: &Path,
    backup_dir_override: Option<&Path>,
    logger: &RunLogger,
) -> Result<SnapshotMeta> {
    let receipt = load_receipt(install_dir)?;
    let store_dir = resolve_backup_store_dir(&receipt, backup_dir_override);
    let snapshots = backup::list_snapshots(&store_dir)?;
    let latest = snapshots
        .into_iter()
        .find(|s| s.app_id == receipt.app_id)
        .ok_or_else(|| UpdateError::NoBackupAvailable(store_dir.clone()))?;

    let tpbak_path = backup::find_snapshot_path(&store_dir, &latest.id)?;
    let manifest = backup::inspect_snapshot(&tpbak_path)?;
    let mut db_restore_map = BTreeMap::new();
    for entry in &manifest.files {
        if entry.kind == SnapshotEntryKind::Database {
            db_restore_map.insert(entry.rel_path.clone(), install_dir.join(&entry.rel_path));
        }
    }

    backup::restore_snapshot(
        &store_dir,
        &latest.id,
        install_dir,
        &db_restore_map,
        false,
        logger,
    )
    .map_err(UpdateError::from)
}

fn apply_from_installer_exe(
    install_dir: &Path,
    setup_exe: &Path,
    opts: &ApplyOptions,
    logger: &RunLogger,
) -> Result<ApplyOutcome> {
    let receipt = load_receipt(install_dir)?;
    let check = check_installer_exe(install_dir, setup_exe)?;
    let install_opts = InstallOptions {
        target_dir: Some(install_dir.to_path_buf()),
        scope: Some(receipt.scope),
        components: Some(receipt.selected_components.clone()),
        answers: receipt.wizard_answers.clone(),
        dry_run: false,
        diff: false,
        modify: false,
        repair: false,
        allow_downgrade: opts.allow_downgrade,
        close_apps: opts.close_apps,
        backup_dir: opts.backup_dir_override.clone(),
        no_auto_backup: opts.no_backup,
    };
    let result = run_install(setup_exe, &install_opts, logger)?;
    let relaunched = if opts.relaunch {
        try_relaunch_app(install_dir, logger)
    } else {
        false
    };
    Ok(ApplyOutcome {
        applied: true,
        from_version: receipt.version,
        to_version: result.version,
        mode: if check.mode == "none" {
            "installer".to_owned()
        } else {
            check.mode
        },
        backup_snapshot_id: result.backup_snapshot_id,
        files_updated: result.executed_count,
        files_removed: 0,
        relaunched,
    })
}

struct StagedPayload {
    mode: String,
    archive_sha256: String,
    staged_files: BTreeMap<String, String>,
    deleted_files: Vec<String>,
}

fn stage_full_archive(
    source: &FeedSource,
    feed: &ReleaseFeed,
    staging_root: &Path,
    files_dir: &Path,
    receipt: &InstallReceipt,
) -> Result<StagedPayload> {
    let full_bytes = fetch_artifact_bytes(source, &feed.full.url)?;
    verify_artifact_sha256("full archive", &full_bytes, &feed.full.sha256)?;
    let full_path = staging_root.join("full.tar.zst");
    fs::write(&full_path, &full_bytes).map_err(|e| UpdateError::io(&full_path, e))?;
    let staged_files = extract_full_to_staging(&full_path, files_dir)?;
    cleanup_file_best_effort(&full_path);
    verify_staged_files_on_disk(files_dir, &staged_files)?;
    let deleted_files = compute_full_deleted_files(receipt, &staged_files);
    Ok(StagedPayload {
        mode: "full".to_owned(),
        archive_sha256: feed.full.sha256.clone(),
        staged_files,
        deleted_files,
    })
}

fn collect_delta_maps(
    manifest: &crate::feed::DeltaManifest,
) -> (BTreeMap<String, String>, Vec<String>) {
    let mut staged = BTreeMap::new();
    let mut deleted = Vec::new();
    for op in &manifest.files {
        match op {
            DeltaFileOp::Added {
                rel_path,
                new_sha256,
                ..
            }
            | DeltaFileOp::Patched {
                rel_path,
                new_sha256,
                ..
            } => {
                staged.insert(rel_path.clone(), new_sha256.clone());
            }
            DeltaFileOp::Unchanged {
                rel_path, sha256, ..
            } => {
                staged.insert(rel_path.clone(), sha256.clone());
            }
            DeltaFileOp::Deleted { rel_path, .. } => {
                deleted.push(rel_path.clone());
            }
        }
    }
    (staged, deleted)
}

fn compute_full_deleted_files(
    receipt: &InstallReceipt,
    next_files: &BTreeMap<String, String>,
) -> Vec<String> {
    receipt
        .files
        .iter()
        .filter(|rec| {
            !is_protected_internal_file(rec) && !next_files.contains_key(rec.rel_path.as_str())
        })
        .map(|rec| rec.rel_path.clone())
        .collect()
}

fn is_protected_internal_file(rec: &InstalledFileRecord) -> bool {
    rec.component == "__internal"
        || rec.rel_path.eq_ignore_ascii_case("uninstall.exe")
        || rec.rel_path.eq_ignore_ascii_case("tinpack-updater.exe")
}

fn build_updated_receipt(
    old: &InstallReceipt,
    meta: &StagedUpdateMeta,
    deleted: &BTreeSet<&str>,
    store_dir: &Path,
) -> InstallReceipt {
    let mut old_map: BTreeMap<&str, &InstalledFileRecord> = BTreeMap::new();
    for rec in &old.files {
        old_map.insert(rec.rel_path.as_str(), rec);
    }

    let mut next_records = Vec::new();
    let mut recorded_keys = BTreeSet::new();

    for (rel_path, sha256) in &meta.staged_files {
        let (component, preserve) = match old_map.get(rel_path.as_str()) {
            Some(prev) => (prev.component.clone(), prev.preserve_if_modified),
            None => ("core".to_owned(), false),
        };
        next_records.push(InstalledFileRecord {
            rel_path: rel_path.clone(),
            component,
            sha256: sha256.clone(),
            preserve_if_modified: preserve,
        });
        recorded_keys.insert(rel_path.as_str());
    }

    // Preserve protected internal binaries and user-modified files skipped during deletion.
    for rec in &old.files {
        if !recorded_keys.contains(rec.rel_path.as_str())
            && !deleted.contains(rec.rel_path.as_str())
        {
            next_records.push(rec.clone());
        }
    }

    next_records.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));

    InstallReceipt::new(
        old.app_id.clone(),
        meta.to_version.clone(),
        old.scope,
        old.install_dir.clone(),
        old.selected_components.clone(),
        old.wizard_answers.clone(),
        next_records,
    )
    .with_backup_dir(Some(store_dir.to_string_lossy().into_owned()))
    .with_services(old.services.clone())
    .with_firewall_rules(old.firewall_rules.clone())
    .with_registry_entries(old.registry_entries.clone())
    .with_env_vars(old.env_vars.clone())
    .with_shortcuts(old.shortcuts.clone())
    .with_associations(old.associations.clone())
    .with_autostarts(old.autostarts.clone())
    .with_update_feed_url(old.update_feed_url.clone())
    .with_update_channel(old.update_channel.clone())
    .with_update_public_key_ed25519(old.update_public_key_ed25519.clone())
}

fn preview_from_delta_manifest(
    from_version: &str,
    manifest: &crate::feed::DeltaManifest,
) -> ChangePreview {
    let mut summary = ChangeSummaryCounts::default();
    let mut files = Vec::new();
    for op in &manifest.files {
        match op {
            DeltaFileOp::Added {
                rel_path,
                new_sha256,
                ..
            } => {
                summary.files_added += 1;
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Added,
                    old_sha256: None,
                    new_sha256: Some(new_sha256.clone()),
                });
            }
            DeltaFileOp::Patched {
                rel_path,
                old_sha256,
                new_sha256,
                ..
            } => {
                summary.files_modified += 1;
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Modified,
                    old_sha256: Some(old_sha256.clone()),
                    new_sha256: Some(new_sha256.clone()),
                });
            }
            DeltaFileOp::Deleted {
                rel_path,
                old_sha256,
            } => {
                summary.files_removed += 1;
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Removed,
                    old_sha256: Some(old_sha256.clone()),
                    new_sha256: None,
                });
            }
            DeltaFileOp::Unchanged {
                rel_path, sha256, ..
            } => {
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Unchanged,
                    old_sha256: Some(sha256.clone()),
                    new_sha256: Some(sha256.clone()),
                });
            }
        }
    }
    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    ChangePreview {
        context: "update_delta".to_owned(),
        from_version: Some(from_version.to_owned()),
        to_version: manifest.to_version.clone(),
        summary,
        files,
        configs: Vec::new(),
        db: Vec::new(),
    }
}

fn preview_from_maps(
    context: &str,
    receipt: &InstallReceipt,
    to_version: &str,
    next_files: &BTreeMap<String, String>,
    deleted_files: &[String],
) -> ChangePreview {
    let mut old_map: BTreeMap<&str, &str> = BTreeMap::new();
    for rec in &receipt.files {
        old_map.insert(rec.rel_path.as_str(), rec.sha256.as_str());
    }
    let mut summary = ChangeSummaryCounts::default();
    let mut files = Vec::new();

    for (rel_path, new_hash) in next_files {
        match old_map.get(rel_path.as_str()) {
            None => {
                summary.files_added += 1;
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Added,
                    old_sha256: None,
                    new_sha256: Some(new_hash.clone()),
                });
            }
            Some(&old_hash) if old_hash == new_hash => {
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Unchanged,
                    old_sha256: Some(old_hash.to_owned()),
                    new_sha256: Some(new_hash.clone()),
                });
            }
            Some(&old_hash) => {
                summary.files_modified += 1;
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Modified,
                    old_sha256: Some(old_hash.to_owned()),
                    new_sha256: Some(new_hash.clone()),
                });
            }
        }
    }

    for rel_path in deleted_files {
        summary.files_removed += 1;
        files.push(FileDiffEntry {
            rel_path: rel_path.clone(),
            kind: FileDiffKind::Removed,
            old_sha256: old_map.get(rel_path.as_str()).map(|s| (*s).to_owned()),
            new_sha256: None,
        });
    }

    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    ChangePreview {
        context: context.to_owned(),
        from_version: Some(receipt.version.clone()),
        to_version: to_version.to_owned(),
        summary,
        files,
        configs: Vec::new(),
        db: Vec::new(),
    }
}

fn verify_artifact_sha256(context: &str, bytes: &[u8], expected_hex: &str) -> Result<()> {
    let actual = sha256_bytes(bytes);
    if !actual.eq_ignore_ascii_case(expected_hex.trim()) {
        return Err(UpdateError::IntegrityMismatch {
            context: context.to_owned(),
            expected: expected_hex.trim().to_ascii_lowercase(),
            actual,
        });
    }
    Ok(())
}

fn verify_staged_files_on_disk(
    files_dir: &Path,
    staged_files: &BTreeMap<String, String>,
) -> Result<()> {
    for (rel_path, expected_sha) in staged_files {
        let safe_rel =
            validate_safe_rel_path(rel_path).map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
        let path = files_dir.join(safe_rel);
        if !path.is_file() {
            return Err(UpdateError::IntegrityMismatch {
                context: format!("staged file '{rel_path}' missing"),
                expected: expected_sha.clone(),
                actual: "<missing>".to_owned(),
            });
        }
        let actual = sha256_file(&path)?;
        if actual != *expected_sha {
            return Err(UpdateError::IntegrityMismatch {
                context: format!("staged file '{rel_path}'"),
                expected: expected_sha.clone(),
                actual,
            });
        }
    }
    Ok(())
}

fn collect_lock_targets(install_dir: &Path, meta: &StagedUpdateMeta) -> Vec<PathBuf> {
    let self_exe = std::env::current_exe().ok();
    let mut paths = Vec::new();
    for rel_path in meta.staged_files.keys().chain(meta.deleted_files.iter()) {
        let full = install_dir.join(rel_path);
        if !full.is_file() {
            continue;
        }
        if let Some(ref me) = self_exe
            && full == *me
        {
            continue;
        }
        paths.push(full);
    }
    paths
}

fn load_receipt(install_dir: &Path) -> Result<InstallReceipt> {
    InstallReceipt::load_optional(install_dir)?
        .ok_or_else(|| UpdateError::ReceiptNotFound(install_dir.to_path_buf()))
}

fn load_staged_meta(install_dir: &Path) -> Result<StagedUpdateMeta> {
    let path = install_dir
        .join(STAGING_DIR_NAME)
        .join(STAGED_META_FILENAME);
    if !path.is_file() {
        return Err(UpdateError::StagedNotFound(path));
    }
    let bytes = fs::read(&path).map_err(|e| UpdateError::io(&path, e))?;
    Ok(serde_json::from_slice(&bytes)?)
}

fn resolve_feed_and_key(
    receipt: &InstallReceipt,
    source_override: Option<&str>,
    pubkey_override: Option<&str>,
) -> Result<(FeedSource, String)> {
    let raw_source = source_override
        .or(receipt.update_feed_url.as_deref())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            UpdateError::MissingConfig("no update feed URL in receipt or --source".to_owned())
        })?;
    let pubkey = pubkey_override
        .or(receipt.update_public_key_ed25519.as_deref())
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| {
            UpdateError::MissingConfig("no Ed25519 public key in receipt or override".to_owned())
        })?;
    let source = FeedSource::parse(raw_source)?;
    Ok((source, pubkey.trim().to_owned()))
}

fn resolve_backup_store_dir(receipt: &InstallReceipt, override_dir: Option<&Path>) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir.to_path_buf();
    }
    if let Some(ref saved) = receipt.backup_dir
        && !saved.trim().is_empty()
    {
        return PathBuf::from(saved);
    }
    let base = match receipt.scope {
        InstallScope::PerMachine => {
            std::env::var("ProgramData").unwrap_or_else(|_| "C:\\ProgramData".to_owned())
        }
        InstallScope::PerUser => std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
    };
    PathBuf::from(base).join(&receipt.app_id).join("backups")
}

fn verify_app_id(expected: &str, actual: &str) -> Result<()> {
    if expected != actual {
        return Err(UpdateError::AppIdMismatch {
            expected: expected.to_owned(),
            actual: actual.to_owned(),
        });
    }
    Ok(())
}

fn parse_semver(raw: &str) -> Result<semver::Version> {
    semver::Version::parse(raw).map_err(|e| UpdateError::InvalidVersion {
        raw: raw.to_owned(),
        reason: e.to_string(),
    })
}

fn try_relaunch_app(install_dir: &Path, logger: &RunLogger) -> bool {
    let Ok(Some(receipt)) = InstallReceipt::load_optional(install_dir) else {
        return false;
    };
    let candidate = receipt.files.iter().find(|r| {
        !is_protected_internal_file(r)
            && r.rel_path.to_ascii_lowercase().ends_with(".exe")
            && install_dir.join(&r.rel_path).is_file()
    });
    let Some(rec) = candidate else {
        logger.warn("relaunch requested but no app executable found in receipt");
        return false;
    };
    let exe_path = install_dir.join(&rec.rel_path);
    match win32::launch_de_elevated(&exe_path, &[]) {
        Ok(()) => true,
        Err(err) => {
            logger.warn(&format!("failed to relaunch {}: {err}", exe_path.display()));
            false
        }
    }
}

fn create_temp_dir(prefix: &str) -> Result<PathBuf> {
    let dir = std::env::temp_dir().join(format!(
        "tinpack-update-{prefix}-{}-{}",
        std::process::id(),
        now_unix()
    ));
    fs::create_dir_all(&dir).map_err(|e| UpdateError::io(&dir, e))?;
    Ok(dir)
}

fn cleanup_dir_best_effort(dir: &Path) {
    if dir.exists()
        && let Err(err) = fs::remove_dir_all(dir)
    {
        eprintln!(
            "tinpack-update warning: failed to remove temp dir {}: {err}",
            dir.display()
        );
    }
}

fn cleanup_file_best_effort(path: &Path) {
    if path.exists()
        && let Err(err) = fs::remove_file(path)
    {
        eprintln!(
            "tinpack-update warning: failed to remove temp file {}: {err}",
            path.display()
        );
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn wait_for_pid_exit(pid: u32, timeout_ms: u32) {
    use windows_sys::Win32::Foundation::CloseHandle;
    use windows_sys::Win32::System::Threading::{
        OpenProcess, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    // SAFETY: `OpenProcess` returns either null or a valid process handle with synchronize rights.
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        return;
    }
    // SAFETY: `handle` is valid and owned by this scope; closed unconditionally immediately after wait.
    unsafe {
        WaitForSingleObject(handle, timeout_ms);
        CloseHandle(handle);
    }
}

#[cfg(not(windows))]
fn wait_for_pid_exit(_pid: u32, _timeout_ms: u32) {}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{sign_bytes, write_keypair_files};
    use crate::delta::{create_delta_archive, create_full_archive};
    use crate::feed::{
        DeltaArtifact, FEED_FILENAME, FEED_SCHEMA_VERSION, FEED_SIG_FILENAME, ReleaseArtifact,
    };
    use tinpack_core::archive::{ArchiveFileSpec, build_payload_archive};
    use tinpack_core::container::pack_single_exe;
    use tinpack_core::manifest::TinPackManifest;

    struct FeedFixture {
        _tmp: tempfile::TempDir,
        install_dir: PathBuf,
        feed_dir: PathBuf,
        backup_dir: PathBuf,
        pubkey_b64: String,
    }

    fn setup_v1_to_v2_feed(corrupt_base_file: bool) -> FeedFixture {
        let tmp = tempfile::tempdir().unwrap();
        let install_dir = tmp.path().join("install");
        let v1_dir = tmp.path().join("v1");
        let v2_dir = tmp.path().join("v2");
        let feed_dir = tmp.path().join("feed");
        let backup_dir = tmp.path().join("backups");
        let keys_dir = tmp.path().join("keys");

        fs::create_dir_all(&install_dir).unwrap();
        fs::create_dir_all(&v1_dir).unwrap();
        fs::create_dir_all(&v2_dir).unwrap();
        fs::create_dir_all(feed_dir.join("2.0.0")).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();

        let (pair, _, _) = write_keypair_files(&keys_dir).unwrap();

        // v1 payload
        let v1_app = vec![0x11u8; 2048];
        fs::write(v1_dir.join("app.bin"), &v1_app).unwrap();
        fs::write(v1_dir.join("keep.txt"), b"keep-me").unwrap();
        fs::write(v1_dir.join("drop.txt"), b"obsolete").unwrap();

        // Install v1 on disk
        if corrupt_base_file {
            fs::write(install_dir.join("app.bin"), b"locally-modified").unwrap();
        } else {
            fs::write(install_dir.join("app.bin"), &v1_app).unwrap();
        }
        fs::write(install_dir.join("keep.txt"), b"keep-me").unwrap();
        fs::write(install_dir.join("drop.txt"), b"obsolete").unwrap();

        let receipt = InstallReceipt::new(
            "com.example.upd".to_owned(),
            "1.0.0".to_owned(),
            InstallScope::PerUser,
            install_dir.to_string_lossy().into_owned(),
            vec!["core".to_owned()],
            BTreeMap::new(),
            vec![
                InstalledFileRecord {
                    rel_path: "app.bin".to_owned(),
                    component: "core".to_owned(),
                    sha256: sha256_bytes(&v1_app),
                    preserve_if_modified: false,
                },
                InstalledFileRecord {
                    rel_path: "keep.txt".to_owned(),
                    component: "core".to_owned(),
                    sha256: sha256_bytes(b"keep-me"),
                    preserve_if_modified: false,
                },
                InstalledFileRecord {
                    rel_path: "drop.txt".to_owned(),
                    component: "core".to_owned(),
                    sha256: sha256_bytes(b"obsolete"),
                    preserve_if_modified: false,
                },
            ],
        )
        .with_backup_dir(Some(backup_dir.to_string_lossy().into_owned()))
        .with_update_feed_url(Some(feed_dir.to_string_lossy().into_owned()))
        .with_update_channel(Some("stable".to_owned()))
        .with_update_public_key_ed25519(Some(pair.public_b64.clone()));
        receipt.save_atomic(&install_dir).unwrap();

        // v2 payload
        let mut v2_app = v1_app.clone();
        v2_app[100..150].fill(0x99);
        fs::write(v2_dir.join("app.bin"), &v2_app).unwrap();
        fs::write(v2_dir.join("keep.txt"), b"keep-me").unwrap();
        fs::write(v2_dir.join("new.txt"), b"brand-new").unwrap();

        let full_rel = "2.0.0/app-2.0.0-full.tar.zst";
        let delta_rel = "2.0.0/delta-1.0.0-to-2.0.0.tar.zst";
        let full_path = feed_dir.join(full_rel);
        let delta_path = feed_dir.join(delta_rel);

        create_full_archive(&v2_dir, &full_path, 3).unwrap();
        create_delta_archive(&v1_dir, &v2_dir, "1.0.0", "2.0.0", &delta_path, 3).unwrap();

        let feed = ReleaseFeed {
            schema_version: FEED_SCHEMA_VERSION,
            app_id: "com.example.upd".to_owned(),
            channel: "stable".to_owned(),
            latest_version: "2.0.0".to_owned(),
            published_at_utc: "2027-01-10T06:00:00Z".to_owned(),
            min_supported_version: "1.0.0".to_owned(),
            notes_ko: "v2 업데이트".to_owned(),
            notes_en: "v2 update".to_owned(),
            full: ReleaseArtifact {
                url: full_rel.to_owned(),
                sha256: sha256_file(&full_path).unwrap(),
                size: fs::metadata(&full_path).unwrap().len(),
            },
            deltas: vec![DeltaArtifact {
                from_version: "1.0.0".to_owned(),
                algo: "bsdiff+zstd".to_owned(),
                url: delta_rel.to_owned(),
                sha256: sha256_file(&delta_path).unwrap(),
                size: fs::metadata(&delta_path).unwrap().len(),
            }],
        };
        let feed_bytes = serde_json::to_vec_pretty(&feed).unwrap();
        let sig = sign_bytes(&pair.secret_b64, &feed_bytes).unwrap();
        fs::write(feed_dir.join(FEED_FILENAME), &feed_bytes).unwrap();
        fs::write(feed_dir.join(FEED_SIG_FILENAME), &sig).unwrap();

        FeedFixture {
            _tmp: tmp,
            install_dir,
            feed_dir,
            backup_dir,
            pubkey_b64: pair.public_b64,
        }
    }

    #[test]
    fn check_diff_stage_apply_and_rollback_via_delta() {
        let fx = setup_v1_to_v2_feed(false);
        let check = check_feed(&fx.install_dir, None, None).unwrap();
        assert!(check.update_available);
        assert_eq!(check.current_version, "1.0.0");
        assert_eq!(check.latest_version, "2.0.0");
        assert_eq!(check.mode, "delta");

        let diff = diff_update(
            &fx.install_dir,
            DiffTarget::Feed {
                source_override: None,
                pubkey_override: None,
            },
            None,
        )
        .unwrap();
        assert_eq!(diff.summary.files_added, 1);
        assert_eq!(diff.summary.files_modified, 1);
        assert_eq!(diff.summary.files_removed, 1);

        let staged = stage_update(&fx.install_dir, None, None).unwrap();
        assert_eq!(staged.mode, "delta");
        assert!(!staged.fell_back_to_full);

        let logger = RunLogger::silent();
        let outcome = apply_update(&fx.install_dir, &ApplyOptions::default(), &logger).unwrap();
        assert!(outcome.applied);
        assert_eq!(outcome.from_version, "1.0.0");
        assert_eq!(outcome.to_version, "2.0.0");
        assert!(outcome.backup_snapshot_id.is_some());
        assert_eq!(
            fs::read(fx.install_dir.join("new.txt")).unwrap(),
            b"brand-new"
        );
        assert!(!fx.install_dir.join("drop.txt").exists());
        assert!(!fx.install_dir.join(STAGING_DIR_NAME).exists());

        let updated_receipt = InstallReceipt::load_optional(&fx.install_dir)
            .unwrap()
            .unwrap();
        assert_eq!(updated_receipt.version, "2.0.0");
        assert_eq!(
            updated_receipt.update_public_key_ed25519.as_deref(),
            Some(fx.pubkey_b64.as_str())
        );

        // Roll back to v1 snapshot
        let rolled = rollback_last(&fx.install_dir, Some(&fx.backup_dir), &logger).unwrap();
        assert_eq!(rolled.version, "1.0.0");
        assert_eq!(
            fs::read(fx.install_dir.join("drop.txt")).unwrap(),
            b"obsolete"
        );
        let restored_receipt = InstallReceipt::load_optional(&fx.install_dir)
            .unwrap()
            .unwrap();
        assert_eq!(restored_receipt.version, "1.0.0");
    }

    #[test]
    fn stage_update_falls_back_to_full_on_base_hash_mismatch() {
        let fx = setup_v1_to_v2_feed(true);
        let staged = stage_update(
            &fx.install_dir,
            Some(&fx.feed_dir.to_string_lossy()),
            Some(&fx.pubkey_b64),
        )
        .unwrap();
        assert_eq!(staged.mode, "full");
        assert!(staged.fell_back_to_full);
        assert!(staged.staged_files.contains_key("app.bin"));
        assert!(staged.staged_files.contains_key("new.txt"));
        assert!(staged.deleted_files.contains(&"drop.txt".to_owned()));
    }

    #[test]
    fn check_installer_exe_reads_pe_overlay_without_executing() {
        let tmp = tempfile::tempdir().unwrap();
        let install_dir = tmp.path().join("install");
        fs::create_dir_all(&install_dir).unwrap();

        let receipt = InstallReceipt::new(
            "com.example.pecheck".to_owned(),
            "1.0.0".to_owned(),
            InstallScope::PerUser,
            install_dir.to_string_lossy().into_owned(),
            vec!["core".to_owned()],
            BTreeMap::new(),
            Vec::new(),
        );
        receipt.save_atomic(&install_dir).unwrap();

        let manifest = TinPackManifest::from_toml_str(
            r#"
[app]
id = "com.example.pecheck"
name = "PeCheckApp"
version = "1.3.0"
description_ko = "테스트 업데이트"
description_en = "Test update"

[update]
enabled = true
channel = "beta"

[[components]]
id = "core"
source = "dist/core"
"#,
        )
        .unwrap();

        let app_file = tmp.path().join("app.exe");
        fs::write(&app_file, b"binary-data").unwrap();
        let payload_path = tmp.path().join("payload.tar.zst");
        build_payload_archive(
            &manifest,
            &[ArchiveFileSpec {
                rel_path: "app.exe".to_owned(),
                disk_path: app_file,
                component: "core".to_owned(),
                preserve_if_modified: false,
            }],
            None,
            &payload_path,
            3,
        )
        .unwrap();

        // Synthetic PE32+ stub header so inspect_container succeeds without running anything.
        let mut pe = vec![0u8; 512];
        pe[0..2].copy_from_slice(b"MZ");
        pe[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        pe[0x80..0x84].copy_from_slice(b"PE\0\0");
        pe[0x80 + 20..0x80 + 22].copy_from_slice(&240u16.to_le_bytes());
        let opt = 0x80 + 24;
        pe[opt..opt + 2].copy_from_slice(&0x020Bu16.to_le_bytes());
        pe[opt + 108..opt + 112].copy_from_slice(&16u32.to_le_bytes());
        let stub_path = tmp.path().join("stub.exe");
        fs::write(&stub_path, &pe).unwrap();

        let setup_exe = tmp.path().join("Setup-1.3.0.exe");
        pack_single_exe(&stub_path, &payload_path, &setup_exe, 0).unwrap();

        let check = check_installer_exe(&install_dir, &setup_exe).unwrap();
        assert!(check.update_available);
        assert_eq!(check.current_version, "1.0.0");
        assert_eq!(check.latest_version, "1.3.0");
        assert_eq!(check.channel, "beta");
        assert_eq!(check.mode, "installer");
        assert_eq!(check.notes_ko, "테스트 업데이트");
        assert_eq!(check.notes_en, "Test update");
    }
}
