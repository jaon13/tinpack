//! Background worker runner bridging UI actions to `tinpack-core` engines without blocking rendering.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use tinpack_core::TinPackError;
use tinpack_core::backup::{self, SnapshotMeta};
use tinpack_core::diff::{ChangePreview, preview_restore_diff};
use tinpack_core::engine::{
    InstallOptions, run_backup, run_install, run_restore, run_uninstall_with_options,
};
use tinpack_core::exit_code;
use tinpack_core::logging::{RunLogger, default_log_path};
use tinpack_core::manifest::InstallScope;
use tinpack_core::win32::{self, LockedProcessInfo};

use crate::state::{RunKind, UiState};

/// Events pushed from background engine threads to the `egui` render loop.
#[derive(Debug, Clone)]
pub enum WorkerEvent {
    Progress {
        pct: u8,
        message: String,
    },
    Log(String),
    DiffReady(ChangePreview),
    SnapshotsLoaded(Vec<SnapshotMeta>),
    LockedApps(Vec<LockedProcessInfo>),
    Finished {
        kind: RunKind,
        exit_code: i32,
        reboot_required: bool,
        summary: String,
    },
    Failed {
        summary: String,
    },
}

/// Active background channel holder.
pub struct WorkerBridge {
    tx: Sender<WorkerEvent>,
    rx: Receiver<WorkerEvent>,
}

impl Default for WorkerBridge {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx }
    }
}

impl WorkerBridge {
    /// Drain all pending worker events without blocking the UI thread.
    pub fn try_recv_all(&self) -> Vec<WorkerEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            out.push(ev);
        }
        out
    }

    /// Spawn a background install, upgrade, modify, or repair operation (or simulated demo run).
    pub fn start_install_like(&self, state: &UiState, kind: RunKind, close_apps: bool) {
        let tx = self.tx.clone();
        if state.demo_mode {
            spawn_demo_run(tx, kind);
            return;
        }

        let exe_path = state.exe_path.clone();
        let app_id = state.manifest.app.id.clone();
        let scope = state.scope;
        let opts = build_install_options(state, kind, false, false, close_apps);

        thread::spawn(move || {
            // Dynamically elevate via UAC when per_machine install is requested without admin.
            if scope == InstallScope::PerMachine && !win32::is_process_elevated() {
                let args = vec![
                    "--dir".to_owned(),
                    opts.target_dir
                        .as_ref()
                        .map_or_else(String::new, |p| p.to_string_lossy().into_owned()),
                    "--scope".to_owned(),
                    "per_machine".to_owned(),
                ];
                match win32::relaunch_elevated(&exe_path, &args) {
                    Ok(code)
                        if code == exit_code::SUCCESS
                            || code == exit_code::SUCCESS_REBOOT_REQUIRED =>
                    {
                        send(
                            &tx,
                            WorkerEvent::Finished {
                                kind,
                                exit_code: code,
                                reboot_required: code == exit_code::SUCCESS_REBOOT_REQUIRED,
                                summary: "elevated install finished".to_owned(),
                            },
                        );
                    }
                    Ok(code) => {
                        send(
                            &tx,
                            WorkerEvent::Failed {
                                summary: format!("exit code {code}"),
                            },
                        );
                    }
                    Err(err) => {
                        send(
                            &tx,
                            WorkerEvent::Failed {
                                summary: err.to_string(),
                            },
                        );
                    }
                }
                return;
            }

            let logger = make_live_logger(&app_id, tx.clone());
            match run_install(&exe_path, &opts, &logger) {
                Ok(res) => {
                    send(
                        &tx,
                        WorkerEvent::Finished {
                            kind,
                            exit_code: res.exit_code,
                            reboot_required: res.exit_code == exit_code::SUCCESS_REBOOT_REQUIRED,
                            summary: format!("{} v{}", res.install_dir.display(), res.version),
                        },
                    );
                }
                Err(TinPackError::ProcessLocked(msg)) => {
                    send(&tx, WorkerEvent::Log(msg));
                    send(&tx, WorkerEvent::LockedApps(Vec::new()));
                }
                Err(err) => {
                    send(
                        &tx,
                        WorkerEvent::Failed {
                            summary: err.to_string(),
                        },
                    );
                }
            }
        });
    }

    /// Spawn a background uninstall run.
    pub fn start_uninstall(&self, state: &UiState) {
        let tx = self.tx.clone();
        if state.demo_mode {
            spawn_demo_run(tx, RunKind::Uninstall);
            return;
        }
        let install_dir = state.install_dir.clone();
        let backup_dir = Some(state.backup_dir.clone());
        let no_auto_backup = !state.backup_before_uninstall;
        let app_id = state.manifest.app.id.clone();

        thread::spawn(move || {
            let logger = make_live_logger(&app_id, tx.clone());
            match run_uninstall_with_options(
                &install_dir,
                false,
                backup_dir.as_deref(),
                no_auto_backup,
                &logger,
            ) {
                Ok(res) => send(
                    &tx,
                    WorkerEvent::Finished {
                        kind: RunKind::Uninstall,
                        exit_code: res.exit_code,
                        reboot_required: false,
                        summary: format!("removed {}", res.install_dir.display()),
                    },
                ),
                Err(err) => send(
                    &tx,
                    WorkerEvent::Failed {
                        summary: err.to_string(),
                    },
                ),
            }
        });
    }

    /// Spawn dry-run diff preview calculation for install/upgrade.
    pub fn start_install_diff(&self, state: &UiState) {
        let tx = self.tx.clone();
        if state.demo_mode {
            send(
                &tx,
                WorkerEvent::DiffReady(demo_change_preview(&state.manifest.app.version)),
            );
            return;
        }
        let exe_path = state.exe_path.clone();
        let app_id = state.manifest.app.id.clone();
        let opts = build_install_options(state, RunKind::Install, true, true, false);

        thread::spawn(move || {
            let logger = make_live_logger(&app_id, tx.clone());
            match run_install(&exe_path, &opts, &logger) {
                Ok(res) => {
                    if let Some(preview) = res.change_preview {
                        send(&tx, WorkerEvent::DiffReady(preview));
                    }
                }
                Err(err) => send(
                    &tx,
                    WorkerEvent::Failed {
                        summary: err.to_string(),
                    },
                ),
            }
        });
    }

    /// Spawn restore preview diff calculation for a snapshot ID or external `.tpbak` file.
    pub fn start_restore_diff(&self, state: &UiState, id_or_path: String) {
        let tx = self.tx.clone();
        if state.demo_mode {
            send(&tx, WorkerEvent::DiffReady(demo_change_preview("1.3.2")));
            return;
        }
        let store_dir = state.backup_dir.clone();
        let current_receipt = state.existing_receipt.clone();

        thread::spawn(
            move || match backup::find_snapshot_path(&store_dir, &id_or_path) {
                Ok(path) => match backup::inspect_snapshot(&path) {
                    Ok(manifest) => {
                        let preview = preview_restore_diff(&manifest, current_receipt.as_ref());
                        send(&tx, WorkerEvent::DiffReady(preview));
                    }
                    Err(err) => send(
                        &tx,
                        WorkerEvent::Failed {
                            summary: err.to_string(),
                        },
                    ),
                },
                Err(err) => send(
                    &tx,
                    WorkerEvent::Failed {
                        summary: err.to_string(),
                    },
                ),
            },
        );
    }

    /// Spawn a manual `.tpbak` snapshot creation.
    pub fn start_backup_create(&self, state: &UiState, tag: String) {
        let tx = self.tx.clone();
        if state.demo_mode {
            let mut list = state.snapshots.clone();
            list.insert(
                0,
                SnapshotMeta {
                    id: format!("demo-{}", tinpack_core::logging::now_unix()),
                    app_id: state.manifest.app.id.clone(),
                    version: state.manifest.app.version.clone(),
                    tag: if tag.trim().is_empty() {
                        "manual".to_owned()
                    } else {
                        tag
                    },
                    created_at_unix: tinpack_core::logging::now_unix(),
                    locked: false,
                    has_db: state.backup_db,
                    file_count: 14,
                    archive_size_bytes: 15_200_000,
                    archive_sha256: String::new(),
                },
            );
            send(&tx, WorkerEvent::SnapshotsLoaded(list));
            return;
        }
        let install_dir = state.install_dir.clone();
        let backup_dir = state.backup_dir.clone();
        let app_id = state.manifest.app.id.clone();

        thread::spawn(move || {
            let logger = make_live_logger(&app_id, tx.clone());
            match run_backup(&install_dir, Some(&backup_dir), &tag, false, &logger) {
                Ok(_) => {
                    let list = backup::list_snapshots(&backup_dir).unwrap_or_default();
                    send(&tx, WorkerEvent::SnapshotsLoaded(list));
                }
                Err(err) => send(
                    &tx,
                    WorkerEvent::Failed {
                        summary: err.to_string(),
                    },
                ),
            }
        });
    }

    /// Spawn a snapshot restore operation.
    pub fn start_restore(&self, state: &UiState, id_or_path: String) {
        let tx = self.tx.clone();
        if state.demo_mode {
            spawn_demo_run(tx, RunKind::Restore);
            return;
        }
        let install_dir = state.install_dir.clone();
        let backup_dir = state.backup_dir.clone();
        let app_id = state.manifest.app.id.clone();

        thread::spawn(move || {
            let logger = make_live_logger(&app_id, tx.clone());
            match run_restore(&install_dir, Some(&backup_dir), &id_or_path, &logger) {
                Ok(meta) => send(
                    &tx,
                    WorkerEvent::Finished {
                        kind: RunKind::Restore,
                        exit_code: exit_code::SUCCESS,
                        reboot_required: false,
                        summary: format!("restored {} (v{})", meta.id, meta.version),
                    },
                ),
                Err(err) => send(
                    &tx,
                    WorkerEvent::Failed {
                        summary: err.to_string(),
                    },
                ),
            }
        });
    }

    /// Toggle golden protection lock on a snapshot.
    pub fn toggle_snapshot_lock(&self, state: &UiState, id: String, lock: bool) {
        let tx = self.tx.clone();
        if state.demo_mode {
            let mut list = state.snapshots.clone();
            for item in &mut list {
                if item.id == id {
                    item.locked = lock;
                }
            }
            send(&tx, WorkerEvent::SnapshotsLoaded(list));
            return;
        }
        let store_dir = state.backup_dir.clone();
        thread::spawn(move || {
            let res = if lock {
                backup::lock_snapshot(&store_dir, &id)
            } else {
                backup::unlock_snapshot(&store_dir, &id)
            };
            match res {
                Ok(_) => {
                    let list = backup::list_snapshots(&store_dir).unwrap_or_default();
                    send(&tx, WorkerEvent::SnapshotsLoaded(list));
                }
                Err(err) => send(
                    &tx,
                    WorkerEvent::Failed {
                        summary: err.to_string(),
                    },
                ),
            }
        });
    }
}

/// Launch the installed application on finish (de-elevated unless `launch_elevated = true`).
pub fn launch_installed_app(state: &UiState) {
    let exe_name = state.manifest.install.launch_exe.trim();
    if exe_name.is_empty() {
        return;
    }
    let target = PathBuf::from(&state.install_dir).join(exe_name);
    if !target.exists() {
        return;
    }
    let args = &state.manifest.install.launch_args;
    if state.manifest.install.launch_elevated {
        if let Err(err) = std::process::Command::new(&target).args(args).spawn() {
            eprintln!("failed to launch elevated app {}: {err}", target.display());
        }
    } else if let Err(err) = win32::launch_de_elevated(&target, args) {
        eprintln!("failed to launch app {}: {err}", target.display());
    }
}

fn build_install_options(
    state: &UiState,
    kind: RunKind,
    dry_run: bool,
    diff: bool,
    close_apps: bool,
) -> InstallOptions {
    let mut answers = state.wizard_answers.clone();
    if state.flags.show_data_dir {
        answers.insert(
            "data_dir".to_owned(),
            state.data_dir.to_string_lossy().into_owned(),
        );
    }
    if state.flags.show_service {
        answers.insert("http_port".to_owned(), state.port.clone());
    }
    let components = Some(state.selected_components.iter().cloned().collect());
    InstallOptions {
        target_dir: Some(state.install_dir.clone()),
        scope: Some(state.scope),
        components,
        answers,
        dry_run,
        diff,
        modify: kind == RunKind::Modify,
        repair: kind == RunKind::Repair,
        allow_downgrade: false,
        close_apps,
        backup_dir: Some(state.backup_dir.clone()),
        no_auto_backup: !state.auto_backup,
    }
}

fn make_live_logger(app_id: &str, tx: Sender<WorkerEvent>) -> RunLogger {
    let log_path = default_log_path(app_id);
    let sink = Arc::new(move |ev: tinpack_core::logging::LogEvent| {
        if let Some(pct) = ev.percent {
            send(
                &tx,
                WorkerEvent::Progress {
                    pct,
                    message: ev.message.clone(),
                },
            );
        }
        send(
            &tx,
            WorkerEvent::Log(format!("[{}] {}", ev.level, ev.message)),
        );
    });
    RunLogger::with_listener(Some(&log_path), false, sink).unwrap_or_else(|_| RunLogger::silent())
}

fn spawn_demo_run(tx: Sender<WorkerEvent>, kind: RunKind) {
    thread::spawn(move || {
        for step in 1..=20u8 {
            thread::sleep(Duration::from_millis(85));
            let pct = step * 5;
            send(
                &tx,
                WorkerEvent::Progress {
                    pct,
                    message: format!("Step {pct}%"),
                },
            );
            if step % 5 == 0 {
                send(
                    &tx,
                    WorkerEvent::Log(format!("[INFO] demo progress {pct}%")),
                );
            }
        }
        send(
            &tx,
            WorkerEvent::Finished {
                kind,
                exit_code: exit_code::SUCCESS,
                reboot_required: false,
                summary: "demo completed".to_owned(),
            },
        );
    });
}

fn send(tx: &Sender<WorkerEvent>, ev: WorkerEvent) {
    if let Err(err) = tx.send(ev) {
        eprintln!("ui worker channel closed: {err}");
    }
}

pub fn demo_change_preview(to_version: &str) -> ChangePreview {
    use tinpack_core::config_merge::{ConfigDiffEntry, ConfigDiffKind};
    use tinpack_core::db_migrate::{DbDiffEntry, DbDiffKind};
    use tinpack_core::diff::{ChangeSummaryCounts, FileDiffEntry, FileDiffKind};

    ChangePreview {
        context: "install".to_owned(),
        from_version: Some("1.4.0".to_owned()),
        to_version: to_version.to_owned(),
        summary: ChangeSummaryCounts {
            files_added: 2,
            files_modified: 4,
            files_removed: 0,
            files_preserved: 1,
            config_changes: 2,
            db_changes: 2,
        },
        files: vec![
            FileDiffEntry {
                rel_path: "MyProduct.exe".to_owned(),
                kind: FileDiffKind::Modified,
                old_sha256: None,
                new_sha256: None,
            },
            FileDiffEntry {
                rel_path: "config/appsettings.json".to_owned(),
                kind: FileDiffKind::PreservedNew,
                old_sha256: None,
                new_sha256: None,
            },
        ],
        configs: vec![
            ConfigDiffEntry {
                key_path: "sensor.retries".to_owned(),
                kind: ConfigDiffKind::Added,
                old_value: None,
                new_value: Some("3".to_owned()),
            },
            ConfigDiffEntry {
                key_path: "server.port".to_owned(),
                kind: ConfigDiffKind::Kept,
                old_value: Some("8080".to_owned()),
                new_value: Some("8080".to_owned()),
            },
        ],
        db: vec![
            DbDiffEntry {
                object_name: "alarm_summary".to_owned(),
                kind: DbDiffKind::CreateTable,
                detail: "new summary table".to_owned(),
            },
            DbDiffEntry {
                object_name: "idx_alarm_ts".to_owned(),
                kind: DbDiffKind::CreateIndex,
                detail: "faster history lookup".to_owned(),
            },
        ],
    }
}
