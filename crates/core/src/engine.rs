//! High-level install, upgrade, repair, backup, restore, and uninstall orchestration.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use crate::actions::{
    CommitReceiptAction, DeployFileAction, RemoveFileAction, RemoveReceiptAction,
    WriteNewSidecarAction,
};
use crate::actions_ext::{
    ArpRegistrationAction, AssociationAction, AutostartAction, EnvVarAction, FirewallAction,
    HookAction, PrerequisiteAction, RegistryAction, RenderTemplateAction, ServiceAction,
    ShortcutAction, StopServiceAction, resolve_hive,
};
use crate::archive::{extract_payload_to_staging, read_manifest_from_packed_exe};
use crate::backup::{self, SnapshotEntryKind, SnapshotMeta, SnapshotRequest};
use crate::config_merge::{ApplyConfigUpdateAction, ConfigMergePreview, preview_config_update};
use crate::container::{ContainerKind, inspect_container};
use crate::db_migrate::{ApplyDbMigrationAction, DbMigrationPreview, preview_db_migration};
use crate::diff::{ChangePreview, build_install_preview};
use crate::error::{Result, TinPackError};
use crate::exit_codes::exit_code;
use crate::journal::{Action, ActionJournal, ActionOutcome, ExecutionContext};
use crate::logging::{RunLogger, now_unix};
use crate::manifest::{
    AssociationDef, ConfigUpdateDef, DbMigrationDef, InstallScope, InterpolationContext,
    TinPackManifest, interpolate,
};
use crate::receipt::{
    FilePlanOp, InstallReceipt, InstalledFileRecord, RecordedAutostart, RecordedEnvVar,
    RecordedRegistryEntry, compute_file_plan, sha256_file,
};
use crate::win32::{self, RegHive, RegValue, ServiceConfig, ServiceState, SingleInstanceGuard};

const AUTO_BACKUP_BUFFER_BYTES: u64 = 16 * 1024 * 1024;
const USER_ENV_SUBKEY: &str = "Environment";
const MACHINE_ENV_SUBKEY: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Environment";

/// Options controlling an install, upgrade, modify, or repair execution.
#[derive(Debug, Clone, Default)]
pub struct InstallOptions {
    pub target_dir: Option<PathBuf>,
    pub scope: Option<InstallScope>,
    pub components: Option<Vec<String>>,
    pub answers: BTreeMap<String, String>,
    pub dry_run: bool,
    pub diff: bool,
    pub modify: bool,
    pub repair: bool,
    pub allow_downgrade: bool,
    pub close_apps: bool,
    pub backup_dir: Option<PathBuf>,
    pub no_auto_backup: bool,
}

/// Result summary returned after running an install, upgrade, repair, or uninstall.
#[derive(Debug, Clone)]
pub struct EngineResult {
    pub exit_code: i32,
    pub install_dir: PathBuf,
    pub version: String,
    pub planned_steps: Vec<String>,
    pub executed_count: usize,
    pub change_preview: Option<ChangePreview>,
    pub backup_snapshot_id: Option<String>,
}

/// Execute install, smart upgrade, modify, or repair from a packed TinPack EXE.
pub fn run_install(
    exe_path: &Path,
    options: &InstallOptions,
    logger: &RunLogger,
) -> Result<EngineResult> {
    let ContainerKind::Packed { footer, .. } = inspect_container(exe_path)? else {
        return Err(TinPackError::InvalidFooter(
            "executable does not contain a TinPack payload".to_owned(),
        ));
    };

    let manifest = read_manifest_from_packed_exe(exe_path, &footer)?;

    // Single-instance guard (skip during dry-run so inspection/diff never collides).
    let _instance_guard = if !options.dry_run && !manifest.install.single_instance_mutex.is_empty()
    {
        match SingleInstanceGuard::try_acquire(&manifest.install.single_instance_mutex)? {
            Some(guard) => Some(guard),
            None => {
                return Err(TinPackError::AlreadyRunning(
                    manifest.install.single_instance_mutex.clone(),
                ));
            }
        }
    } else {
        None
    };

    // Minimum Windows OS build check.
    let current_build = win32::get_windows_build_number();
    if manifest.install.min_os_build > 0
        && current_build > 0
        && current_build < manifest.install.min_os_build
    {
        return Err(TinPackError::UnsupportedOs {
            min_build: manifest.install.min_os_build,
            current_build,
        });
    }

    let scope = options.scope.unwrap_or(manifest.install.default_scope);
    let install_dir = resolve_install_dir(&manifest, scope, options.target_dir.as_deref());
    let old_receipt = InstallReceipt::load_optional(&install_dir)?;

    // Enforce downgrade protection before extracting payload.
    if let Some(ref existing) = old_receipt
        && !options.allow_downgrade
        && !options.repair
        && !options.modify
    {
        let installed_ver = semver::Version::parse(&existing.version)
            .map_err(|e| TinPackError::InvalidVersion(existing.version.clone(), e.to_string()))?;
        let target_ver = semver::Version::parse(&manifest.app.version).map_err(|e| {
            TinPackError::InvalidVersion(manifest.app.version.clone(), e.to_string())
        })?;
        if installed_ver > target_ver {
            return Err(TinPackError::HigherVersionInstalled {
                installed: existing.version.clone(),
                target: manifest.app.version.clone(),
            });
        }
    }

    let interp_ctx = build_interpolation_context(&manifest, &install_dir, &options.answers);
    let resolved_backup_dir = if manifest.backup.enabled || options.backup_dir.is_some() {
        Some(resolve_backup_store_dir(
            &manifest,
            &interp_ctx,
            options.backup_dir.as_deref(),
        ))
    } else {
        None
    };

    let auto_backup_active = old_receipt.is_some()
        && manifest.backup.enabled
        && manifest.backup.auto_before_upgrade
        && !options.no_auto_backup
        && !options.dry_run
        && resolved_backup_dir.is_some();

    // Disk space preflight check.
    let mut required_bytes = manifest
        .install
        .required_space_mb
        .saturating_mul(1024 * 1024);
    if auto_backup_active {
        required_bytes = required_bytes.saturating_add(AUTO_BACKUP_BUFFER_BYTES);
    }
    if required_bytes > 0 {
        let available_bytes = win32::get_disk_free_bytes(&install_dir)?;
        if available_bytes < required_bytes {
            return Err(TinPackError::DiskSpace {
                required_bytes,
                available_bytes,
            });
        }
    }

    let session_root = create_session_dir(&manifest.app.id)?;
    let staging_dir = session_root.join("staging");
    let rollback_dir = session_root.join("backup");
    fs::create_dir_all(&rollback_dir).map_err(|e| TinPackError::io(&rollback_dir, e))?;

    let result = (|| {
        logger.info(&format!(
            "extracting verified payload for {} v{}",
            manifest.app.name, manifest.app.version
        ));
        let extracted = extract_payload_to_staging(
            exe_path,
            &footer,
            options.components.as_deref(),
            &staging_dir,
        )?;

        let selected_components: Vec<String> = compute_effective_components(&manifest, options);
        let selected_set: BTreeSet<&str> = selected_components.iter().map(String::as_str).collect();

        let file_ops = compute_file_plan(
            old_receipt.as_ref(),
            &extracted.files,
            &install_dir,
            options.repair,
        )?;

        // Check Restart Manager locks on existing tracked files that will be replaced or removed.
        let lock_targets = collect_lock_check_paths(&install_dir, &file_ops);
        if !lock_targets.is_empty() {
            let lockers = win32::find_locking_processes(&lock_targets)?;
            if !lockers.is_empty() {
                if options.dry_run {
                    let names: Vec<String> = lockers
                        .iter()
                        .map(|p| format!("{} (pid {})", p.app_name, p.pid))
                        .collect();
                    logger.warn(&format!("files currently locked by: {}", names.join(", ")));
                } else if options.close_apps {
                    logger.info("closing processes locking target files via Restart Manager");
                    win32::shutdown_locking_processes(&lock_targets)?;
                } else {
                    let names: Vec<String> = lockers
                        .iter()
                        .map(|p| format!("{} (pid {})", p.app_name, p.pid))
                        .collect();
                    return Err(TinPackError::ProcessLocked(names.join(", ")));
                }
            }
        }

        // Resolve active config updates and stage DB migration directories from auxiliary assets.
        let active_config_defs =
            collect_active_config_updates(&manifest, &selected_set, &interp_ctx);
        let active_db_defs = collect_active_db_migrations(&manifest, &selected_set, &interp_ctx);

        let mut config_update_rel_targets: BTreeSet<String> = BTreeSet::new();
        for (def, target_path) in &active_config_defs {
            if let Ok(rel) = target_path.strip_prefix(&install_dir) {
                config_update_rel_targets.insert(rel_key_str(rel));
            } else {
                config_update_rel_targets.insert(def.path.replace('\\', "/"));
            }
        }

        let staged_db_dirs =
            stage_db_migration_dirs(&active_db_defs, &extracted.aux_files, &session_root)?;

        // Compute diff preview when requested or on dry-run.
        let change_preview = if options.dry_run || options.diff {
            let config_previews =
                build_config_previews(&active_config_defs, &extracted.aux_files, logger)?;
            let db_previews = build_db_previews(&active_db_defs, &staged_db_dirs, logger)?;
            Some(build_install_preview(
                old_receipt.as_ref().map(|r| r.version.as_str()),
                &manifest.app.version,
                &file_ops,
                &config_previews,
                &db_previews,
            ))
        } else {
            None
        };

        // Short-circuit cleanly on dry-run with zero disk mutations in install_dir / backup_dir.
        if options.dry_run {
            let planned_steps = build_dry_run_step_summary(
                &manifest,
                &file_ops,
                &active_config_defs,
                &active_db_defs,
                &selected_set,
                old_receipt.is_some(),
            );
            return Ok(EngineResult {
                exit_code: exit_code::SUCCESS,
                install_dir: install_dir.clone(),
                version: manifest.app.version.clone(),
                planned_steps,
                executed_count: 0,
                change_preview,
                backup_snapshot_id: None,
            });
        }

        // Auto-backup before upgrade when enabled and prior installation receipt exists.
        let backup_snapshot_id =
            if auto_backup_active && let Some(ref store_dir) = resolved_backup_dir {
                let db_paths: Vec<PathBuf> = active_db_defs
                    .iter()
                    .filter(|d| d.engine.eq_ignore_ascii_case("sqlite") && !d.db_path.is_empty())
                    .map(|d| resolve_target_path(&install_dir, &d.db_path))
                    .collect();
                let include_paths: Vec<String> = manifest
                    .backup
                    .include_paths
                    .iter()
                    .map(|p| interpolate(p, &interp_ctx))
                    .collect();
                let req = SnapshotRequest {
                    install_dir: install_dir.clone(),
                    store_dir: store_dir.clone(),
                    tag: format!(
                        "pre-upgrade-{}",
                        old_receipt
                            .as_ref()
                            .map_or("unknown", |r| r.version.as_str())
                    ),
                    locked: false,
                    include_paths,
                    exclude_globs: manifest.backup.exclude_globs.clone(),
                    include_db: manifest.backup.include_db,
                    db_paths,
                    include_registry: manifest.backup.include_registry,
                    include_service_config: manifest.backup.include_service_config,
                    compression_level: manifest.backup.compression_level,
                    max_snapshots: manifest.backup.max_snapshots,
                    registry_meta: None,
                    service_meta: None,
                };
                let meta = backup::create_snapshot(&req)?;
                logger.info(&format!(
                    "created auto pre-upgrade snapshot {} in {}",
                    meta.id,
                    store_dir.display()
                ));
                Some(meta.id)
            } else {
                None
            };

        // Build full transactional action plan in strict Milestone 2 execution order.
        let mut actions: Vec<Box<dyn Action>> = Vec::new();

        // 1. pre_install hooks
        for hook in &manifest.hooks {
            if hook.phase.eq_ignore_ascii_case("pre_install") {
                let program = PathBuf::from(interpolate(&hook.program, &interp_ctx));
                let args: Vec<String> = hook
                    .args
                    .iter()
                    .map(|a| interpolate(a, &interp_ctx))
                    .collect();
                actions.push(Box::new(HookAction::new(
                    hook.phase.clone(),
                    program,
                    args,
                    hook.timeout_sec,
                    hook.fail_on_nonzero,
                    hook.expected_exit_codes.clone(),
                )));
            }
        }

        // 2. [[prerequisites]]
        for prereq in &manifest.prerequisites {
            let mut resolved = prereq.clone();
            if let Some(ref mut check_fv) = resolved.check_file_version {
                check_fv.path = interpolate(&check_fv.path, &interp_ctx);
            }
            if let Some(ref mut check_cmd) = resolved.check_cmd {
                check_cmd.program = interpolate(&check_cmd.program, &interp_ctx);
                check_cmd.args = check_cmd
                    .args
                    .iter()
                    .map(|a| interpolate(a, &interp_ctx))
                    .collect();
            }
            resolved.args = resolved
                .args
                .iter()
                .map(|a| interpolate(a, &interp_ctx))
                .collect();
            let bundled = if resolved.bundled_file.trim().is_empty() {
                None
            } else {
                resolve_aux_file(&extracted.aux_files, "prereqs", &resolved.bundled_file)
            };
            actions.push(Box::new(PrerequisiteAction::new(resolved, bundled)));
        }

        // 3. Stop existing services before replacing files
        for svc in &manifest.services {
            if !component_active(&svc.component, &selected_set) {
                continue;
            }
            let svc_name = interpolate(&svc.name, &interp_ctx);
            if matches!(
                win32::query_service_state(&svc_name),
                Ok(ServiceState::Running | ServiceState::Pending)
            ) {
                actions.push(Box::new(StopServiceAction::new(
                    svc_name,
                    svc.stop_timeout_sec,
                )));
            }
        }

        // 4. Deploy / update / repair / preserve-sidecar / remove component files
        let mut staged_lookup: BTreeMap<&str, &Path> = BTreeMap::new();
        for sf in &extracted.files {
            staged_lookup.insert(sf.rel_path.as_str(), sf.staged_path.as_path());
        }

        for op in file_ops {
            match op {
                FilePlanOp::Create { staged } => {
                    if config_update_rel_targets.contains(&staged.rel_path) {
                        continue;
                    }
                    if let Some(src) = staged_lookup.get(staged.rel_path.as_str()) {
                        actions.push(Box::new(DeployFileAction::new(
                            staged.rel_path,
                            (*src).to_path_buf(),
                            "install",
                        )));
                    }
                }
                FilePlanOp::Update { staged } => {
                    if config_update_rel_targets.contains(&staged.rel_path) {
                        continue;
                    }
                    if let Some(src) = staged_lookup.get(staged.rel_path.as_str()) {
                        actions.push(Box::new(DeployFileAction::new(
                            staged.rel_path,
                            (*src).to_path_buf(),
                            "update",
                        )));
                    }
                }
                FilePlanOp::Repair { staged } => {
                    if config_update_rel_targets.contains(&staged.rel_path) {
                        continue;
                    }
                    if let Some(src) = staged_lookup.get(staged.rel_path.as_str()) {
                        actions.push(Box::new(DeployFileAction::new(
                            staged.rel_path,
                            (*src).to_path_buf(),
                            "repair",
                        )));
                    }
                }
                FilePlanOp::PreserveModifiedWriteNew { staged } => {
                    if config_update_rel_targets.contains(&staged.rel_path) {
                        continue;
                    }
                    if let Some(src) = staged_lookup.get(staged.rel_path.as_str()) {
                        actions.push(Box::new(WriteNewSidecarAction::new(
                            staged.rel_path,
                            (*src).to_path_buf(),
                        )));
                    }
                }
                FilePlanOp::Remove { rel_path } => {
                    if config_update_rel_targets.contains(&rel_path) {
                        continue;
                    }
                    actions.push(Box::new(RemoveFileAction::new(rel_path)));
                }
                FilePlanOp::SkipUnchanged => {}
            }
        }

        let mut receipt_files: Vec<InstalledFileRecord> = extracted
            .files
            .iter()
            .filter(|sf| !config_update_rel_targets.contains(&sf.rel_path))
            .map(|sf| InstalledFileRecord {
                rel_path: sf.rel_path.clone(),
                component: sf.component.clone(),
                sha256: sf.sha256.clone(),
                preserve_if_modified: sf.preserve_if_modified,
            })
            .collect();
        let tracked_rels: BTreeSet<String> =
            receipt_files.iter().map(|r| r.rel_path.clone()).collect();

        let uninstall_src = match extracted.uninstall_stub_path {
            Some(path) => path,
            None => {
                // Unsigned installers omit the duplicate embedded stub; slice `0..payload_offset`
                // directly from the running Setup.exe so `uninstall.exe` stays self-contained.
                let dest = staging_dir.join("uninstall.exe");
                extract_bare_stub_from_self(exe_path, footer.payload_offset, &dest)?;
                dest
            }
        };
        let uninstall_hash = sha256_file(&uninstall_src)?;
        actions.push(Box::new(DeployFileAction::new(
            "uninstall.exe",
            uninstall_src,
            "install",
        )));
        receipt_files.push(InstalledFileRecord {
            rel_path: "uninstall.exe".to_owned(),
            component: "__internal".to_owned(),
            sha256: uninstall_hash,
            preserve_if_modified: false,
        });

        // 5. [[templates]]
        for tmpl in &manifest.templates {
            if !component_active(&tmpl.component, &selected_set) {
                continue;
            }
            let target_rel = interpolate(&tmpl.target, &interp_ctx).replace('\\', "/");
            let Some(src_path) = resolve_aux_file(&extracted.aux_files, "templates", &tmpl.source)
            else {
                logger.warn(&format!(
                    "template source '{}' not found in auxiliary payload; skipping",
                    tmpl.source
                ));
                continue;
            };
            // Track standalone templates (not already in payload files) so uninstall cleans them up.
            if !tracked_rels.contains(&target_rel)
                && !config_update_rel_targets.contains(&target_rel)
            {
                let raw =
                    fs::read_to_string(&src_path).map_err(|e| TinPackError::io(&src_path, e))?;
                let rendered = interpolate(&raw, &interp_ctx);
                let hash = sha256_bytes(rendered.as_bytes());
                receipt_files.push(InstalledFileRecord {
                    rel_path: target_rel.clone(),
                    component: tmpl.component.clone(),
                    sha256: hash,
                    preserve_if_modified: tmpl.preserve_if_modified,
                });
            }
            actions.push(Box::new(RenderTemplateAction::new(
                src_path,
                target_rel,
                tmpl.preserve_if_modified,
                interp_ctx.clone(),
            )));
        }

        // 6. [[config_updates]]
        for (def, _target_path) in &active_config_defs {
            let Some(src_path) =
                resolve_aux_file(&extracted.aux_files, "config_updates", &def.source)
            else {
                return Err(TinPackError::ConfigMerge(format!(
                    "config update source '{}' missing from payload archive",
                    def.source
                )));
            };
            actions.push(Box::new(ApplyConfigUpdateAction::new(
                def.clone(),
                src_path,
            )));
        }

        // 7. [[db_migrations]]
        for def in &active_db_defs {
            let mig_dir = staged_db_dirs
                .get(&def.id)
                .cloned()
                .unwrap_or_else(|| session_root.join("db_migrations").join(&def.id));
            let db_path = if def.db_path.is_empty() {
                PathBuf::new()
            } else {
                resolve_target_path(&install_dir, &def.db_path)
            };
            actions.push(Box::new(ApplyDbMigrationAction::new(
                def.clone(),
                db_path,
                mig_dir,
            )));
        }

        // 8. System integrations: registry, env, shortcuts, associations, autostart, ARP, firewall, services
        let mut recorded_registry = Vec::new();
        for reg in &manifest.registry {
            let hive = resolve_hive(&reg.hive, scope);
            let path = interpolate(&reg.path, &interp_ctx);
            let name = interpolate(&reg.name, &interp_ctx);
            let raw_val = interpolate(&reg.value, &interp_ctx);
            let reg_val = parse_reg_value(&reg.value_type, &raw_val)?;
            let prev = win32::reg_read(hive, &path, &name)?.map(|v| format_reg_value_summary(&v));
            recorded_registry.push(RecordedRegistryEntry {
                hive: hive_to_str(hive).to_owned(),
                path: path.clone(),
                name: name.clone(),
                prev,
            });
            actions.push(Box::new(RegistryAction::new(hive, path, name, reg_val)));
        }

        let mut recorded_env = Vec::new();
        for env_def in &manifest.env {
            let hive = resolve_hive(&env_def.scope, scope);
            let subkey = env_subkey_for_hive(hive);
            let name = interpolate(&env_def.name, &interp_ctx);
            let value = interpolate(&env_def.value, &interp_ctx);
            recorded_env.push(RecordedEnvVar {
                scope: hive_to_str(hive).to_owned(),
                name: name.clone(),
                added_entry: value.clone(),
            });
            actions.push(Box::new(EnvVarAction::new(
                hive,
                subkey.to_owned(),
                name,
                env_def.mode.clone(),
                value,
            )));
        }

        let mut recorded_shortcuts = Vec::new();
        for sc in &manifest.shortcuts {
            if !component_active(&sc.component, &selected_set) {
                continue;
            }
            let lnk_path = resolve_shortcut_path(sc, scope, &interp_ctx);
            let target = resolve_target_path(&install_dir, &interpolate(&sc.target, &interp_ctx));
            let working_dir = if sc.working_dir.trim().is_empty() {
                target
                    .parent()
                    .map_or_else(|| install_dir.clone(), Path::to_path_buf)
            } else {
                resolve_target_path(&install_dir, &interpolate(&sc.working_dir, &interp_ctx))
            };
            let icon = if sc.icon.trim().is_empty() {
                None
            } else {
                Some(resolve_target_path(
                    &install_dir,
                    &interpolate(&sc.icon, &interp_ctx),
                ))
            };
            recorded_shortcuts.push(lnk_path.to_string_lossy().into_owned());
            actions.push(Box::new(ShortcutAction::new(
                lnk_path,
                target,
                String::new(),
                working_dir,
                icon,
                manifest.app.name.clone(),
            )));
        }

        let mut recorded_associations = Vec::new();
        for assoc in &manifest.associations {
            if !component_active(&assoc.component, &selected_set) {
                continue;
            }
            let hive = resolve_hive("auto", scope);
            let mut resolved = assoc.clone();
            resolved.pattern = interpolate(&assoc.pattern, &interp_ctx);
            resolved.prog_id = interpolate(&assoc.prog_id, &interp_ctx);
            resolved.description = interpolate(&assoc.description, &interp_ctx);
            resolved.open_command = interpolate(&assoc.open_command, &interp_ctx);
            recorded_associations.push(format!(
                "{}|{}|{}|{}",
                hive_to_str(hive),
                resolved.kind,
                resolved.pattern,
                resolved.prog_id
            ));
            actions.push(Box::new(AssociationAction::new(resolved, hive)));
        }

        let mut recorded_autostarts = Vec::new();
        for auto_def in &manifest.autostart {
            if !component_active(&auto_def.component, &selected_set) {
                continue;
            }
            let hive = resolve_hive(&auto_def.scope, scope);
            let mut resolved = auto_def.clone();
            resolved.name = interpolate(&auto_def.name, &interp_ctx);
            resolved.target = interpolate(&auto_def.target, &interp_ctx);
            resolved.args = auto_def
                .args
                .iter()
                .map(|a| interpolate(a, &interp_ctx))
                .collect();
            let cmd_line = build_command_line(&resolved.target, &resolved.args);
            recorded_autostarts.push(RecordedAutostart {
                id: resolved.id.clone(),
                scope: hive_to_str(hive).to_owned(),
                name: resolved.name.clone(),
            });
            actions.push(Box::new(AutostartAction::new(resolved, hive, cmd_line)));
        }

        // ARP (Add/Remove Programs) registration matching active scope (HKCU for per_user).
        let arp_hive = match scope {
            InstallScope::PerMachine => RegHive::Hklm,
            InstallScope::PerUser => RegHive::Hkcu,
        };
        let arp_icon = resolve_arp_display_icon(&manifest, &install_dir, &interp_ctx);
        actions.push(Box::new(ArpRegistrationAction::new(
            arp_hive,
            manifest.app.id.clone(),
            manifest.app.name.clone(),
            manifest.app.version.clone(),
            manifest.app.publisher.clone(),
            install_dir.clone(),
            install_dir.join("uninstall.exe"),
            arp_icon,
            manifest.app.homepage.clone(),
            manifest.app.support_url.clone(),
        )));

        let mut recorded_firewall = Vec::new();
        for fw in &manifest.firewall {
            if !component_active(&fw.component, &selected_set) {
                continue;
            }
            let name = interpolate(&fw.name, &interp_ctx);
            let program = if fw.program.trim().is_empty() {
                String::new()
            } else {
                interpolate(&fw.program, &interp_ctx)
            };
            recorded_firewall.push(name.clone());
            let port = interpolate(&fw.port, &interp_ctx);
            actions.push(Box::new(FirewallAction::new(
                fw.id.clone(),
                name,
                fw.direction.clone(),
                fw.protocol.clone(),
                port,
                program,
                fw.profiles.clone(),
            )));
        }

        let mut recorded_services = Vec::new();
        for svc in &manifest.services {
            if !component_active(&svc.component, &selected_set) {
                continue;
            }
            let name = interpolate(&svc.name, &interp_ctx);
            let display_name = if svc.display_name.trim().is_empty() {
                name.clone()
            } else {
                interpolate(&svc.display_name, &interp_ctx)
            };
            let binary_path = interpolate(&svc.binary, &interp_ctx);
            let args: Vec<String> = svc
                .args
                .iter()
                .map(|a| interpolate(a, &interp_ctx))
                .collect();
            recorded_services.push(name.clone());
            actions.push(Box::new(ServiceAction::new(
                ServiceConfig {
                    name,
                    display_name,
                    binary_path,
                    args,
                    start_type: svc.start_type.clone(),
                    stop_timeout_sec: svc.stop_timeout_sec,
                    restart_on_failure: svc.restart_on_failure,
                },
                true,
            )));
        }

        // 9. post_install hooks (and post_upgrade hooks on upgrade)
        for hook in &manifest.hooks {
            let is_post_install = hook.phase.eq_ignore_ascii_case("post_install");
            let is_post_upgrade =
                old_receipt.is_some() && hook.phase.eq_ignore_ascii_case("post_upgrade");
            if is_post_install || is_post_upgrade {
                let program = PathBuf::from(interpolate(&hook.program, &interp_ctx));
                let args: Vec<String> = hook
                    .args
                    .iter()
                    .map(|a| interpolate(a, &interp_ctx))
                    .collect();
                actions.push(Box::new(HookAction::new(
                    hook.phase.clone(),
                    program,
                    args,
                    hook.timeout_sec,
                    hook.fail_on_nonzero,
                    hook.expected_exit_codes.clone(),
                )));
            }
        }

        // 10. Commit enriched install-receipt.json
        let (update_feed_url, update_channel, update_public_key_ed25519) =
            if manifest.update.enabled {
                let feed = if manifest.update.feed_url.trim().is_empty() {
                    None
                } else {
                    Some(interpolate(&manifest.update.feed_url, &interp_ctx))
                };
                let channel = if manifest.update.channel.trim().is_empty() {
                    None
                } else {
                    Some(manifest.update.channel.trim().to_owned())
                };
                let pubkey = if manifest.update.public_key_ed25519.trim().is_empty() {
                    None
                } else {
                    Some(manifest.update.public_key_ed25519.trim().to_owned())
                };
                (feed, channel, pubkey)
            } else {
                (None, None, None)
            };

        let receipt = InstallReceipt::new(
            manifest.app.id.clone(),
            manifest.app.version.clone(),
            scope,
            install_dir.to_string_lossy().into_owned(),
            selected_components,
            options.answers.clone(),
            receipt_files,
        )
        .with_backup_dir(
            resolved_backup_dir
                .as_ref()
                .map(|p| p.to_string_lossy().into_owned()),
        )
        .with_services(recorded_services)
        .with_firewall_rules(recorded_firewall)
        .with_registry_entries(recorded_registry)
        .with_env_vars(recorded_env)
        .with_shortcuts(recorded_shortcuts)
        .with_associations(recorded_associations)
        .with_autostarts(recorded_autostarts)
        .with_update_feed_url(update_feed_url)
        .with_update_channel(update_channel)
        .with_update_public_key_ed25519(update_public_key_ed25519);

        actions.push(Box::new(CommitReceiptAction::new(receipt)));

        let mut ctx = ExecutionContext {
            install_dir: install_dir.clone(),
            backup_dir: rollback_dir.clone(),
            dry_run: false,
            logger,
        };
        let report = ActionJournal::execute_plan(actions, &mut ctx)?;
        let code = if report.reboot_required {
            exit_code::SUCCESS_REBOOT_REQUIRED
        } else {
            exit_code::SUCCESS
        };
        Ok(EngineResult {
            exit_code: code,
            install_dir: install_dir.clone(),
            version: manifest.app.version.clone(),
            planned_steps: report.planned_steps,
            executed_count: report.executed_count,
            change_preview,
            backup_snapshot_id,
        })
    })();

    if let Err(err) = fs::remove_dir_all(&session_root) {
        logger.warn(&format!("failed to clean staging directory: {err}"));
    }
    result
}

/// Remove an installed TinPack application using its `install-receipt.json`.
pub fn run_uninstall(
    install_dir: &Path,
    dry_run: bool,
    logger: &RunLogger,
) -> Result<EngineResult> {
    run_uninstall_with_options(install_dir, dry_run, None, false, logger)
}

/// Remove an installed TinPack application with optional backup store override.
pub fn run_uninstall_with_options(
    install_dir: &Path,
    dry_run: bool,
    backup_dir_override: Option<&Path>,
    no_auto_backup: bool,
    logger: &RunLogger,
) -> Result<EngineResult> {
    let receipt = InstallReceipt::load_optional(install_dir)?
        .ok_or_else(|| TinPackError::ReceiptNotFound(install_dir.to_path_buf()))?;

    let mut backup_snapshot_id = None;
    let effective_backup_dir = backup_dir_override
        .map(Path::to_path_buf)
        .or_else(|| receipt.backup_dir.as_deref().map(PathBuf::from));
    if !dry_run
        && !no_auto_backup
        && let Some(ref store_dir) = effective_backup_dir
    {
        let db_paths = discover_sqlite_files(install_dir);
        let req = SnapshotRequest {
            install_dir: install_dir.to_path_buf(),
            store_dir: store_dir.clone(),
            tag: format!("pre-uninstall-{}", receipt.version),
            locked: false,
            include_paths: Vec::new(),
            exclude_globs: vec!["*.tmp".to_owned(), "logs/**".to_owned()],
            include_db: !db_paths.is_empty(),
            db_paths,
            include_registry: false,
            include_service_config: false,
            compression_level: 6,
            max_snapshots: 0,
            registry_meta: None,
            service_meta: None,
        };
        match backup::create_snapshot(&req) {
            Ok(meta) => {
                logger.info(&format!("created pre-uninstall snapshot {}", meta.id));
                backup_snapshot_id = Some(meta.id);
            }
            Err(err) => {
                logger.warn(&format!("pre-uninstall backup skipped: {err}"));
            }
        }
    }

    // Build actions in forward order; `ActionJournal::execute_uninstall` executes them in reverse!
    let mut actions: Vec<Box<dyn Action>> = Vec::new();
    actions.push(Box::new(RemoveReceiptAction));

    let current_exe = std::env::current_exe().ok();
    let mut self_delete_target: Option<PathBuf> = None;

    for rec in &receipt.files {
        let target = install_dir.join(&rec.rel_path);
        if !target.exists() {
            continue;
        }
        if current_exe
            .as_deref()
            .is_some_and(|cur| is_same_executable_path(cur, &target))
        {
            self_delete_target = Some(target);
            continue;
        }
        if rec.preserve_if_modified {
            let disk_hash = sha256_file(&target)?;
            if disk_hash != rec.sha256 {
                logger.info(&format!("preserving user-modified file {}", rec.rel_path));
                continue;
            }
        }
        actions.push(Box::new(RemoveFileAction::new(rec.rel_path.clone())));
    }

    // ARP entry
    let arp_hive = match receipt.scope {
        InstallScope::PerMachine => RegHive::Hklm,
        InstallScope::PerUser => RegHive::Hkcu,
    };
    actions.push(Box::new(ArpRegistrationAction::new(
        arp_hive,
        receipt.app_id.clone(),
        String::new(),
        receipt.version.clone(),
        String::new(),
        install_dir.to_path_buf(),
        install_dir.join("uninstall.exe"),
        None,
        String::new(),
        String::new(),
    )));

    // Registry entries
    for entry in &receipt.registry_entries {
        let hive = resolve_hive(&entry.hive, receipt.scope);
        actions.push(Box::new(RemoveRegistryEntryAction {
            id: format!(
                "reg-uninstall:{}\\{}\\{}",
                entry.hive, entry.path, entry.name
            ),
            hive,
            path: entry.path.clone(),
            name: entry.name.clone(),
        }));
    }

    // Env vars
    for ev in &receipt.env_vars {
        let hive = resolve_hive(&ev.scope, receipt.scope);
        let subkey = env_subkey_for_hive(hive).to_owned();
        let mode = if ev.name.eq_ignore_ascii_case("PATH") {
            "append_path"
        } else {
            "set"
        };
        actions.push(Box::new(EnvVarAction::new(
            hive,
            subkey,
            ev.name.clone(),
            mode.to_owned(),
            ev.added_entry.clone(),
        )));
    }

    // Shortcuts
    for lnk in &receipt.shortcuts {
        actions.push(Box::new(ShortcutAction::new(
            PathBuf::from(lnk),
            PathBuf::new(),
            String::new(),
            PathBuf::new(),
            None,
            String::new(),
        )));
    }

    // Associations
    for raw_assoc in &receipt.associations {
        let parts: Vec<&str> = raw_assoc.split('|').collect();
        if parts.len() >= 4 {
            let hive = resolve_hive(parts[0], receipt.scope);
            let def = AssociationDef {
                kind: parts[1].to_owned(),
                pattern: parts[2].to_owned(),
                prog_id: parts[3].to_owned(),
                description: String::new(),
                open_command: String::new(),
                component: "core".to_owned(),
            };
            actions.push(Box::new(AssociationAction::new(def, hive)));
        }
    }

    // Autostarts
    for auto in &receipt.autostarts {
        let hive = resolve_hive(&auto.scope, receipt.scope);
        let def = crate::manifest::AutostartDef {
            id: auto.id.clone(),
            name: auto.name.clone(),
            target: String::new(),
            args: Vec::new(),
            scope: auto.scope.clone(),
            component: "core".to_owned(),
        };
        actions.push(Box::new(AutostartAction::new(def, hive, String::new())));
    }

    // Firewall rules
    for fw_name in &receipt.firewall_rules {
        actions.push(Box::new(FirewallAction::new(
            fw_name.clone(),
            fw_name.clone(),
            "inbound".to_owned(),
            "tcp".to_owned(),
            String::new(),
            String::new(),
            Vec::new(),
        )));
    }

    // Services (executed first in reverse order)
    for svc_name in &receipt.services {
        actions.push(Box::new(ServiceAction::new(
            ServiceConfig {
                name: svc_name.clone(),
                display_name: svc_name.clone(),
                binary_path: String::new(),
                args: Vec::new(),
                start_type: "manual".to_owned(),
                stop_timeout_sec: 30,
                restart_on_failure: false,
            },
            false,
        )));
    }

    let mut ctx = ExecutionContext {
        install_dir: install_dir.to_path_buf(),
        backup_dir: PathBuf::new(),
        dry_run,
        logger,
    };
    let report = ActionJournal::execute_uninstall(actions, &mut ctx)?;

    if !dry_run {
        prune_empty_dirs(install_dir);
        if let Some(target) = self_delete_target
            && let Err(err) = win32::spawn_self_delete_helper(&target)
        {
            logger.warn(&format!("deferred self-delete helper skipped: {err}"));
        }
    }

    Ok(EngineResult {
        exit_code: exit_code::SUCCESS,
        install_dir: install_dir.to_path_buf(),
        version: receipt.version,
        planned_steps: report.planned_steps,
        executed_count: report.executed_count,
        change_preview: None,
        backup_snapshot_id,
    })
}

/// Create a manual `.tpbak` snapshot for an installed application.
pub fn run_backup(
    install_dir: &Path,
    backup_dir: Option<&Path>,
    tag: &str,
    locked: bool,
    logger: &RunLogger,
) -> Result<SnapshotMeta> {
    let receipt = InstallReceipt::load_optional(install_dir)?
        .ok_or_else(|| TinPackError::ReceiptNotFound(install_dir.to_path_buf()))?;
    let store_dir = resolve_runtime_store_dir(&receipt, backup_dir);
    let db_paths = discover_sqlite_files(install_dir);
    let req = SnapshotRequest {
        install_dir: install_dir.to_path_buf(),
        store_dir: store_dir.clone(),
        tag: tag.to_owned(),
        locked,
        include_paths: vec!["config/**".to_owned()],
        exclude_globs: vec!["*.tmp".to_owned(), "logs/**".to_owned()],
        include_db: !db_paths.is_empty(),
        db_paths,
        include_registry: false,
        include_service_config: false,
        compression_level: 6,
        max_snapshots: 0,
        registry_meta: None,
        service_meta: None,
    };
    let meta = backup::create_snapshot(&req)?;
    logger.info(&format!(
        "created snapshot {} in {}",
        meta.id,
        store_dir.display()
    ));
    Ok(meta)
}

/// Restore an installed application from a `.tpbak` snapshot ID or file path.
pub fn run_restore(
    install_dir: &Path,
    backup_dir: Option<&Path>,
    id_or_path: &str,
    logger: &RunLogger,
) -> Result<SnapshotMeta> {
    let store_dir = match backup_dir {
        Some(dir) => dir.to_path_buf(),
        None => {
            let receipt = InstallReceipt::load_optional(install_dir)?
                .ok_or_else(|| TinPackError::ReceiptNotFound(install_dir.to_path_buf()))?;
            resolve_runtime_store_dir(&receipt, None)
        }
    };

    let tpbak_path = backup::find_snapshot_path(&store_dir, id_or_path)?;
    let manifest = backup::inspect_snapshot(&tpbak_path)?;
    let mut db_restore_map = BTreeMap::new();
    for entry in &manifest.files {
        if entry.kind == SnapshotEntryKind::Database {
            db_restore_map.insert(entry.rel_path.clone(), install_dir.join(&entry.rel_path));
        }
    }

    backup::restore_snapshot(
        &store_dir,
        id_or_path,
        install_dir,
        &db_restore_map,
        true,
        logger,
    )
}

/// Resolve the final installation directory from CLI override or manifest scope defaults.
#[must_use]
pub fn resolve_install_dir(
    manifest: &TinPackManifest,
    scope: InstallScope,
    override_dir: Option<&Path>,
) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir.to_path_buf();
    }
    let ctx = build_interpolation_context(manifest, Path::new(""), &BTreeMap::new());
    let template = match scope {
        InstallScope::PerMachine => &manifest.install.default_dir_per_machine,
        InstallScope::PerUser => &manifest.install.default_dir_per_user,
    };
    PathBuf::from(interpolate(template, &ctx))
}

struct RemoveRegistryEntryAction {
    id: String,
    hive: RegHive,
    path: String,
    name: String,
}

impl Action for RemoveRegistryEntryAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!(
            "remove registry value {}\\{} -> {}",
            hive_to_str(self.hive),
            self.path,
            self.name
        )
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        win32::reg_delete_value(self.hive, &self.path, &self.name)
    }
}

fn build_interpolation_context(
    manifest: &TinPackManifest,
    install_dir: &Path,
    answers: &BTreeMap<String, String>,
) -> InterpolationContext {
    let mut fields = BTreeMap::new();
    for field in &manifest.wizard.fields {
        if !field.default.is_empty() {
            fields.insert(field.id.clone(), field.default.clone());
        }
    }
    for (k, v) in answers {
        fields.insert(k.clone(), v.clone());
    }
    InterpolationContext {
        install_dir: install_dir.to_string_lossy().into_owned(),
        app_id: manifest.app.id.clone(),
        app_name: manifest.app.name.clone(),
        app_version: manifest.app.version.clone(),
        scope_program_files: std::env::var("ProgramFiles")
            .unwrap_or_else(|_| "C:\\Program Files".to_owned()),
        scope_program_data: std::env::var("ProgramData")
            .unwrap_or_else(|_| "C:\\ProgramData".to_owned()),
        scope_local_app_data: std::env::var("LOCALAPPDATA")
            .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
        fields,
    }
}

fn resolve_backup_store_dir(
    manifest: &TinPackManifest,
    ctx: &InterpolationContext,
    override_dir: Option<&Path>,
) -> PathBuf {
    if let Some(dir) = override_dir {
        return dir.to_path_buf();
    }
    if !manifest.backup.store_dir.trim().is_empty() {
        return PathBuf::from(interpolate(&manifest.backup.store_dir, ctx));
    }
    PathBuf::from(&ctx.scope_program_data)
        .join(&manifest.app.id)
        .join("backups")
}

fn resolve_runtime_store_dir(receipt: &InstallReceipt, override_dir: Option<&Path>) -> PathBuf {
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

fn compute_effective_components(
    manifest: &TinPackManifest,
    options: &InstallOptions,
) -> Vec<String> {
    let base: BTreeSet<String> = match options.components {
        Some(ref list) => list.iter().cloned().collect(),
        None => manifest.default_selected_components().into_iter().collect(),
    };
    let required: BTreeSet<String> = manifest
        .components
        .iter()
        .filter(|c| c.required)
        .map(|c| c.id.clone())
        .collect();
    base.union(&required).cloned().collect()
}

fn component_active(component: &str, selected_set: &BTreeSet<&str>) -> bool {
    component.trim().is_empty() || selected_set.contains(component)
}

fn collect_active_config_updates(
    manifest: &TinPackManifest,
    selected_set: &BTreeSet<&str>,
    interp_ctx: &InterpolationContext,
) -> Vec<(ConfigUpdateDef, PathBuf)> {
    let install_dir = PathBuf::from(&interp_ctx.install_dir);
    manifest
        .config_updates
        .iter()
        .filter(|c| component_active(&c.component, selected_set))
        .map(|c| {
            let mut resolved = c.clone();
            let raw_path = interpolate(&c.path, interp_ctx);
            let target = resolve_target_path(&install_dir, &raw_path);
            resolved.path = target.to_string_lossy().into_owned();
            (resolved, target)
        })
        .collect()
}

fn collect_active_db_migrations(
    manifest: &TinPackManifest,
    selected_set: &BTreeSet<&str>,
    interp_ctx: &InterpolationContext,
) -> Vec<DbMigrationDef> {
    manifest
        .db_migrations
        .iter()
        .filter(|d| component_active(&d.component, selected_set))
        .map(|d| {
            let mut resolved = d.clone();
            resolved.db_path = interpolate(&d.db_path, interp_ctx);
            resolved.runner_program = interpolate(&d.runner_program, interp_ctx);
            resolved.pre_dump_cmd = interpolate(&d.pre_dump_cmd, interp_ctx);
            resolved.rollback_cmd = interpolate(&d.rollback_cmd, interp_ctx);
            resolved
        })
        .collect()
}

fn resolve_aux_file(
    aux_files: &BTreeMap<String, PathBuf>,
    prefix: &str,
    raw: &str,
) -> Option<PathBuf> {
    let norm = raw.replace('\\', "/");
    let trimmed = norm.strip_prefix("./").unwrap_or(&norm);
    let key = format!("{prefix}/{trimmed}");
    if let Some(found) = aux_files.get(&key) {
        return Some(found.clone());
    }
    let file_name = Path::new(trimmed).file_name().and_then(|s| s.to_str())?;
    let fallback_key = format!("{prefix}/{file_name}");
    aux_files.get(&fallback_key).cloned()
}

fn stage_db_migration_dirs(
    defs: &[DbMigrationDef],
    aux_files: &BTreeMap<String, PathBuf>,
    session_root: &Path,
) -> Result<BTreeMap<String, PathBuf>> {
    let mut map = BTreeMap::new();
    for def in defs {
        let dir = session_root.join("db_migrations").join(&def.id);
        fs::create_dir_all(&dir).map_err(|e| TinPackError::io(&dir, e))?;
        let prefix = format!("db_migrations/{}/", def.id);
        for (arch_key, src_path) in aux_files {
            if let Some(file_name) = arch_key.strip_prefix(&prefix) {
                let dest = dir.join(file_name);
                if let Some(parent) = dest.parent() {
                    fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
                }
                fs::copy(src_path, &dest).map_err(|e| TinPackError::io(&dest, e))?;
            }
        }
        map.insert(def.id.clone(), dir);
    }
    Ok(map)
}

fn build_config_previews(
    defs: &[(ConfigUpdateDef, PathBuf)],
    aux_files: &BTreeMap<String, PathBuf>,
    logger: &RunLogger,
) -> Result<Vec<ConfigMergePreview>> {
    let mut previews = Vec::new();
    for (def, target_path) in defs {
        let Some(src_path) = resolve_aux_file(aux_files, "config_updates", &def.source) else {
            logger.warn(&format!(
                "config update source '{}' not found in payload archive",
                def.source
            ));
            continue;
        };
        previews.push(preview_config_update(def, target_path, &src_path)?);
    }
    Ok(previews)
}

fn build_db_previews(
    defs: &[DbMigrationDef],
    staged_dirs: &BTreeMap<String, PathBuf>,
    logger: &RunLogger,
) -> Result<Vec<DbMigrationPreview>> {
    let mut previews = Vec::new();
    for def in defs {
        let Some(mig_dir) = staged_dirs.get(&def.id) else {
            continue;
        };
        let db_path = if def.db_path.is_empty() {
            PathBuf::new()
        } else {
            PathBuf::from(&def.db_path)
        };
        match preview_db_migration(def, &db_path, mig_dir) {
            Ok(preview) => previews.push(preview),
            Err(err) => {
                logger.warn(&format!(
                    "db migration preview skipped for '{}': {err}",
                    def.id
                ));
                return Err(err);
            }
        }
    }
    Ok(previews)
}

fn build_dry_run_step_summary(
    manifest: &TinPackManifest,
    file_ops: &[FilePlanOp],
    config_defs: &[(ConfigUpdateDef, PathBuf)],
    db_defs: &[DbMigrationDef],
    selected_set: &BTreeSet<&str>,
    is_upgrade: bool,
) -> Vec<String> {
    let mut steps = Vec::new();
    for op in file_ops {
        match op {
            FilePlanOp::Create { staged } => steps.push(format!("install {}", staged.rel_path)),
            FilePlanOp::Update { staged } => steps.push(format!("update {}", staged.rel_path)),
            FilePlanOp::Repair { staged } => steps.push(format!("repair {}", staged.rel_path)),
            FilePlanOp::PreserveModifiedWriteNew { staged } => {
                steps.push(format!("preserve {} (write .new)", staged.rel_path));
            }
            FilePlanOp::Remove { rel_path } => steps.push(format!("remove {rel_path}")),
            FilePlanOp::SkipUnchanged => {}
        }
    }
    for tmpl in &manifest.templates {
        if component_active(&tmpl.component, selected_set) {
            steps.push(format!("render template {}", tmpl.target));
        }
    }
    for (cfg, _) in config_defs {
        steps.push(format!("config {} ({})", cfg.id, cfg.strategy));
    }
    for db in db_defs {
        steps.push(format!("db migrate {} ({})", db.id, db.engine));
    }
    if is_upgrade && manifest.backup.enabled && manifest.backup.auto_before_upgrade {
        steps.insert(0, "create auto pre-upgrade snapshot".to_owned());
    }
    steps
}

fn collect_lock_check_paths(install_dir: &Path, file_ops: &[FilePlanOp]) -> Vec<PathBuf> {
    let self_exe = std::env::current_exe().ok();
    let mut paths = Vec::new();
    for op in file_ops {
        let rel = match op {
            FilePlanOp::Update { staged } | FilePlanOp::Repair { staged } => &staged.rel_path,
            FilePlanOp::Remove { rel_path } => rel_path,
            FilePlanOp::Create { .. }
            | FilePlanOp::PreserveModifiedWriteNew { .. }
            | FilePlanOp::SkipUnchanged => continue,
        };
        let full = install_dir.join(rel);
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

fn extract_bare_stub_from_self(exe_path: &Path, stub_len: u64, dest: &Path) -> Result<()> {
    use std::io::Read;
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    let src = fs::File::open(exe_path).map_err(|e| TinPackError::io(exe_path, e))?;
    let mut limited = src.take(stub_len);
    let mut out = fs::File::create(dest).map_err(|e| TinPackError::io(dest, e))?;
    let copied = std::io::copy(&mut limited, &mut out).map_err(|e| TinPackError::io(dest, e))?;
    if copied != stub_len {
        return Err(TinPackError::InvalidFooter(format!(
            "truncated bare stub while slicing self: expected {stub_len} bytes, copied {copied}"
        )));
    }
    out.sync_all().map_err(|e| TinPackError::io(dest, e))?;
    Ok(())
}

fn resolve_arp_display_icon(
    manifest: &TinPackManifest,
    install_dir: &Path,
    ctx: &InterpolationContext,
) -> Option<PathBuf> {
    let raw = manifest.install.arp_icon.trim();
    if !raw.is_empty() {
        let interpolated = interpolate(raw, ctx);
        let candidate = resolve_target_path(install_dir, &interpolated);
        let looks_like_build_src = !raw.contains("${")
            && (raw.contains("..")
                || Path::new(raw).is_absolute()
                || (raw.contains('/') && !candidate.exists()));
        if !looks_like_build_src && (raw.contains("${") || candidate.exists()) {
            return Some(candidate);
        }
    }
    let launch_exe = manifest.install.launch_exe.trim();
    if !launch_exe.is_empty() {
        return Some(resolve_target_path(
            install_dir,
            &interpolate(launch_exe, ctx),
        ));
    }
    Some(install_dir.join("uninstall.exe"))
}

fn resolve_target_path(install_dir: &Path, raw: &str) -> PathBuf {
    let p = PathBuf::from(raw);
    if p.is_absolute() {
        p
    } else {
        install_dir.join(p)
    }
}

fn resolve_shortcut_path(
    sc: &crate::manifest::ShortcutDef,
    scope: InstallScope,
    ctx: &InterpolationContext,
) -> PathBuf {
    let name = interpolate(&sc.name, ctx);
    let file_name = if name.to_ascii_lowercase().ends_with(".lnk") {
        name
    } else {
        format!("{name}.lnk")
    };
    let loc_raw = interpolate(&sc.location, ctx);
    let loc_lower = loc_raw.trim().to_ascii_lowercase();
    let user_profile =
        std::env::var("USERPROFILE").unwrap_or_else(|_| ctx.scope_local_app_data.clone());
    let app_data = std::env::var("APPDATA").unwrap_or_else(|_| ctx.scope_local_app_data.clone());
    let public_dir = std::env::var("PUBLIC").unwrap_or_else(|_| r"C:\Users\Public".to_owned());

    let dir = match loc_lower.as_str() {
        "desktop" => match scope {
            InstallScope::PerMachine => PathBuf::from(public_dir).join("Desktop"),
            InstallScope::PerUser => PathBuf::from(user_profile).join("Desktop"),
        },
        "start_menu" => match scope {
            InstallScope::PerMachine => PathBuf::from(&ctx.scope_program_data)
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(&ctx.app_name),
            InstallScope::PerUser => PathBuf::from(app_data)
                .join(r"Microsoft\Windows\Start Menu\Programs")
                .join(&ctx.app_name),
        },
        _ => resolve_target_path(Path::new(&ctx.install_dir), &loc_raw),
    };
    dir.join(file_name)
}

fn parse_reg_value(value_type: &str, raw: &str) -> Result<RegValue> {
    match value_type.trim().to_ascii_lowercase().as_str() {
        "" | "sz" | "reg_sz" | "string" => Ok(RegValue::Sz(raw.to_owned())),
        "expand_sz" | "reg_expand_sz" => Ok(RegValue::ExpandSz(raw.to_owned())),
        "dword" | "reg_dword" => {
            let parsed = if let Some(hex_str) =
                raw.strip_prefix("0x").or_else(|| raw.strip_prefix("0X"))
            {
                u32::from_str_radix(hex_str, 16)
            } else {
                raw.parse::<u32>()
            }
            .map_err(|e| TinPackError::ManifestInvalid(format!("invalid dword '{raw}': {e}")))?;
            Ok(RegValue::Dword(parsed))
        }
        "multi_sz" | "reg_multi_sz" => Ok(RegValue::MultiSz(
            raw.split('\n').map(str::to_owned).collect(),
        )),
        other => Err(TinPackError::ManifestInvalid(format!(
            "unsupported registry value_type '{other}'"
        ))),
    }
}

fn format_reg_value_summary(val: &RegValue) -> String {
    match val {
        RegValue::Sz(s) | RegValue::ExpandSz(s) => s.clone(),
        RegValue::Dword(v) => v.to_string(),
        RegValue::MultiSz(items) => items.join("\n"),
    }
}

fn hive_to_str(hive: RegHive) -> &'static str {
    match hive {
        RegHive::Hklm => "HKLM",
        RegHive::Hkcu => "HKCU",
    }
}

fn env_subkey_for_hive(hive: RegHive) -> &'static str {
    match hive {
        RegHive::Hklm => MACHINE_ENV_SUBKEY,
        RegHive::Hkcu => USER_ENV_SUBKEY,
    }
}

fn build_command_line(target: &str, args: &[String]) -> String {
    let mut parts = Vec::with_capacity(1 + args.len());
    if target.contains(' ') && !target.starts_with('"') {
        parts.push(format!("\"{target}\""));
    } else {
        parts.push(target.to_owned());
    }
    for arg in args {
        if arg.contains(' ') && !arg.starts_with('"') {
            parts.push(format!("\"{arg}\""));
        } else {
            parts.push(arg.clone());
        }
    }
    parts.join(" ")
}

fn is_same_executable_path(a: &Path, b: &Path) -> bool {
    let ca = fs::canonicalize(a).unwrap_or_else(|_| a.to_path_buf());
    let cb = fs::canonicalize(b).unwrap_or_else(|_| b.to_path_buf());
    if cfg!(windows) {
        ca.to_string_lossy()
            .eq_ignore_ascii_case(&cb.to_string_lossy())
    } else {
        ca == cb
    }
}

fn discover_sqlite_files(root: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    walk_sqlite_files(root, &mut out);
    out.sort();
    out
}

fn walk_sqlite_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk_sqlite_files(&path, out);
        } else if path.is_file()
            && let Some(ext) = path.extension().and_then(|s| s.to_str())
            && matches!(
                ext.to_ascii_lowercase().as_str(),
                "db" | "sqlite" | "sqlite3"
            )
        {
            out.push(path);
        }
    }
}

fn sha256_bytes(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn rel_key_str(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn create_session_dir(app_id: &str) -> Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let safe_id: String = app_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let dir = base.join("TinPack").join(".staging").join(format!(
        "{safe_id}-{}-{}",
        std::process::id(),
        now_unix()
    ));
    fs::create_dir_all(&dir).map_err(|e| TinPackError::io(&dir, e))?;
    Ok(dir)
}

fn prune_empty_dirs(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            prune_empty_dirs(&path);
            if is_dir_empty(&path)
                && let Err(err) = fs::remove_dir(&path)
            {
                eprintln!(
                    "warning: could not remove empty dir {}: {err}",
                    path.display()
                );
            }
        }
    }
    if is_dir_empty(root)
        && let Err(err) = fs::remove_dir(root)
    {
        eprintln!(
            "warning: could not remove empty dir {}: {err}",
            root.display()
        );
    }
}

fn is_dir_empty(path: &Path) -> bool {
    fs::read_dir(path)
        .map(|mut entries| entries.next().is_none())
        .unwrap_or(false)
}
