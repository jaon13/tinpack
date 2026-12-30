//! `ChangePreview` unified file, config, and DB diff engine.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::backup::{SnapshotEntryKind, SnapshotManifest};
use crate::config_merge::{ConfigDiffEntry, ConfigDiffKind, ConfigMergePreview};
use crate::db_migrate::{DbDiffEntry, DbDiffKind, DbMigrationPreview};
use crate::receipt::{FilePlanOp, InstallReceipt};

/// Kind of change predicted for a single file during install, upgrade, or restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FileDiffKind {
    Added,
    Modified,
    Removed,
    PreservedNew,
    Unchanged,
}

/// Per-file diff entry included in a [`ChangePreview`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDiffEntry {
    pub rel_path: String,
    pub kind: FileDiffKind,
    pub old_sha256: Option<String>,
    pub new_sha256: Option<String>,
}

/// Aggregate counters summarizing a [`ChangePreview`].
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ChangeSummaryCounts {
    pub files_added: usize,
    pub files_modified: usize,
    pub files_removed: usize,
    pub files_preserved: usize,
    pub config_changes: usize,
    pub db_changes: usize,
}

/// Unified pre-flight diff preview spanning files, configuration merges, and DB migrations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChangePreview {
    pub context: String,
    pub from_version: Option<String>,
    pub to_version: String,
    pub summary: ChangeSummaryCounts,
    pub files: Vec<FileDiffEntry>,
    pub configs: Vec<ConfigDiffEntry>,
    pub db: Vec<DbDiffEntry>,
}

impl ChangePreview {
    /// Render a concise human-readable diff summary suitable for CLI `--dry-run --diff`.
    #[must_use]
    pub fn format_text(&self) -> String {
        let from_label = self.from_version.as_deref().unwrap_or("none");
        let mut out = format!("[{}] {from_label} -> {}\n", self.context, self.to_version);
        out.push_str(&format!(
            "Summary: files +{} ~{} -{} (preserved {}), config {}, db {}\n",
            self.summary.files_added,
            self.summary.files_modified,
            self.summary.files_removed,
            self.summary.files_preserved,
            self.summary.config_changes,
            self.summary.db_changes,
        ));

        let visible_files: Vec<&FileDiffEntry> = self
            .files
            .iter()
            .filter(|f| f.kind != FileDiffKind::Unchanged)
            .collect();
        if !visible_files.is_empty() {
            out.push_str("Files:\n");
            for file in visible_files {
                let line = match file.kind {
                    FileDiffKind::Added => format!("  + {}", file.rel_path),
                    FileDiffKind::Modified => format!("  ~ {}", file.rel_path),
                    FileDiffKind::Removed => format!("  - {}", file.rel_path),
                    FileDiffKind::PreservedNew => {
                        format!("  ! {} (preserved; write .new)", file.rel_path)
                    }
                    FileDiffKind::Unchanged => continue,
                };
                out.push_str(&line);
                out.push('\n');
            }
        }

        if !self.configs.is_empty() {
            out.push_str("Config:\n");
            for cfg in &self.configs {
                let old_val = cfg.old_value.as_deref().unwrap_or("<none>");
                let new_val = cfg.new_value.as_deref().unwrap_or("<none>");
                let line = match cfg.kind {
                    ConfigDiffKind::Added => format!("  + {} = {new_val}", cfg.key_path),
                    ConfigDiffKind::Modified => {
                        format!("  ~ {}: {old_val} -> {new_val}", cfg.key_path)
                    }
                    ConfigDiffKind::Removed => format!("  - {} (was {old_val})", cfg.key_path),
                    ConfigDiffKind::Kept => format!("  = {} ({old_val})", cfg.key_path),
                };
                out.push_str(&line);
                out.push('\n');
            }
        }

        if !self.db.is_empty() {
            out.push_str("Database:\n");
            for entry in &self.db {
                let kind_label = db_kind_label(entry.kind);
                out.push_str(&format!(
                    "  [{kind_label}] {}: {}\n",
                    entry.object_name, entry.detail
                ));
            }
        }

        out
    }
}

/// Build a [`ChangePreview`] from planned install/upgrade file ops, config previews, and DB previews.
#[must_use]
pub fn build_install_preview(
    from_version: Option<&str>,
    to_version: &str,
    file_ops: &[FilePlanOp],
    config_previews: &[ConfigMergePreview],
    db_previews: &[DbMigrationPreview],
) -> ChangePreview {
    let mut summary = ChangeSummaryCounts::default();
    let mut files = Vec::new();

    for op in file_ops {
        match op {
            FilePlanOp::Create { staged } => {
                summary.files_added += 1;
                files.push(FileDiffEntry {
                    rel_path: staged.rel_path.clone(),
                    kind: FileDiffKind::Added,
                    old_sha256: None,
                    new_sha256: Some(staged.sha256.clone()),
                });
            }
            FilePlanOp::Update { staged } | FilePlanOp::Repair { staged } => {
                summary.files_modified += 1;
                files.push(FileDiffEntry {
                    rel_path: staged.rel_path.clone(),
                    kind: FileDiffKind::Modified,
                    old_sha256: None,
                    new_sha256: Some(staged.sha256.clone()),
                });
            }
            FilePlanOp::PreserveModifiedWriteNew { staged } => {
                summary.files_preserved += 1;
                files.push(FileDiffEntry {
                    rel_path: staged.rel_path.clone(),
                    kind: FileDiffKind::PreservedNew,
                    old_sha256: None,
                    new_sha256: Some(staged.sha256.clone()),
                });
            }
            FilePlanOp::Remove { rel_path } => {
                summary.files_removed += 1;
                files.push(FileDiffEntry {
                    rel_path: rel_path.clone(),
                    kind: FileDiffKind::Removed,
                    old_sha256: None,
                    new_sha256: None,
                });
            }
            FilePlanOp::SkipUnchanged => {}
        }
    }

    let mut configs = Vec::new();
    for preview in config_previews {
        for entry in &preview.entries {
            if entry.kind != ConfigDiffKind::Kept {
                summary.config_changes += 1;
            }
            configs.push(entry.clone());
        }
    }

    let mut db = Vec::new();
    for preview in db_previews {
        db.extend(preview.entries.iter().cloned());
    }
    summary.db_changes = db.len();

    let context = if from_version.is_some() {
        "upgrade".to_owned()
    } else {
        "install".to_owned()
    };

    ChangePreview {
        context,
        from_version: from_version.map(str::to_owned),
        to_version: to_version.to_owned(),
        summary,
        files,
        configs,
        db,
    }
}

/// Build a [`ChangePreview`] showing what restoring `snapshot` changes vs `current_receipt`.
#[must_use]
pub fn preview_restore_diff(
    snapshot: &SnapshotManifest,
    current_receipt: Option<&InstallReceipt>,
) -> ChangePreview {
    let mut summary = ChangeSummaryCounts::default();
    let mut files = Vec::new();
    let mut db = Vec::new();

    let mut current_map: BTreeMap<&str, &str> = BTreeMap::new();
    if let Some(receipt) = current_receipt {
        for rec in &receipt.files {
            current_map.insert(rec.rel_path.as_str(), rec.sha256.as_str());
        }
    }

    let mut snapshot_receipt_paths: BTreeSet<&str> = BTreeSet::new();

    for entry in &snapshot.files {
        match entry.kind {
            SnapshotEntryKind::ReceiptFile => {
                snapshot_receipt_paths.insert(entry.rel_path.as_str());
                match current_map.get(entry.rel_path.as_str()) {
                    None => {
                        summary.files_added += 1;
                        files.push(FileDiffEntry {
                            rel_path: entry.rel_path.clone(),
                            kind: FileDiffKind::Added,
                            old_sha256: None,
                            new_sha256: Some(entry.sha256.clone()),
                        });
                    }
                    Some(&old_hash) if old_hash == entry.sha256 => {
                        files.push(FileDiffEntry {
                            rel_path: entry.rel_path.clone(),
                            kind: FileDiffKind::Unchanged,
                            old_sha256: Some(old_hash.to_owned()),
                            new_sha256: Some(entry.sha256.clone()),
                        });
                    }
                    Some(&old_hash) => {
                        summary.files_modified += 1;
                        files.push(FileDiffEntry {
                            rel_path: entry.rel_path.clone(),
                            kind: FileDiffKind::Modified,
                            old_sha256: Some(old_hash.to_owned()),
                            new_sha256: Some(entry.sha256.clone()),
                        });
                    }
                }
            }
            SnapshotEntryKind::Database => {
                db.push(DbDiffEntry {
                    object_name: entry.rel_path.clone(),
                    kind: DbDiffKind::DataChange,
                    detail: format!(
                        "restore snapshot {} ({} bytes)",
                        snapshot.meta.id, entry.size_bytes
                    ),
                });
            }
            SnapshotEntryKind::Receipt
            | SnapshotEntryKind::IncludePath
            | SnapshotEntryKind::RegistryMeta
            | SnapshotEntryKind::ServiceMeta => {}
        }
    }

    if let Some(receipt) = current_receipt {
        for rec in &receipt.files {
            if !snapshot_receipt_paths.contains(rec.rel_path.as_str()) {
                summary.files_removed += 1;
                files.push(FileDiffEntry {
                    rel_path: rec.rel_path.clone(),
                    kind: FileDiffKind::Removed,
                    old_sha256: Some(rec.sha256.clone()),
                    new_sha256: None,
                });
            }
        }
    }

    files.sort_by(|a, b| a.rel_path.cmp(&b.rel_path));
    summary.db_changes = db.len();

    ChangePreview {
        context: "restore".to_owned(),
        from_version: current_receipt.map(|r| r.version.clone()),
        to_version: snapshot.meta.version.clone(),
        summary,
        files,
        configs: Vec::new(),
        db,
    }
}

fn db_kind_label(kind: DbDiffKind) -> &'static str {
    match kind {
        DbDiffKind::CreateTable => "create_table",
        DbDiffKind::AlterTable => "alter_table",
        DbDiffKind::CreateIndex => "create_index",
        DbDiffKind::DataChange => "data_change",
        DbDiffKind::MigrationScript => "migration_script",
        DbDiffKind::Other => "other",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backup::{SnapshotFileEntry, SnapshotMeta};
    use crate::manifest::InstallScope;
    use crate::receipt::{InstalledFileRecord, StagedKey};

    #[test]
    fn builds_and_formats_install_preview() {
        let ops = vec![
            FilePlanOp::Create {
                staged: StagedKey {
                    rel_path: "new.dll".to_owned(),
                    sha256: "aaa".to_owned(),
                },
            },
            FilePlanOp::Update {
                staged: StagedKey {
                    rel_path: "app.exe".to_owned(),
                    sha256: "bbb".to_owned(),
                },
            },
            FilePlanOp::PreserveModifiedWriteNew {
                staged: StagedKey {
                    rel_path: "config/app.json".to_owned(),
                    sha256: "ccc".to_owned(),
                },
            },
            FilePlanOp::Remove {
                rel_path: "old.dll".to_owned(),
            },
            FilePlanOp::SkipUnchanged,
        ];
        let cfg = vec![ConfigMergePreview {
            id: "cfg1".to_owned(),
            path: "config/app.json".to_owned(),
            format: "json".to_owned(),
            strategy: "deep_merge".to_owned(),
            entries: vec![
                ConfigDiffEntry {
                    key_path: "server.port".to_owned(),
                    kind: ConfigDiffKind::Kept,
                    old_value: Some("8080".to_owned()),
                    new_value: Some("8080".to_owned()),
                },
                ConfigDiffEntry {
                    key_path: "server.timeout".to_owned(),
                    kind: ConfigDiffKind::Added,
                    old_value: None,
                    new_value: Some("30".to_owned()),
                },
            ],
            merged_content: String::new(),
        }];
        let db = vec![DbMigrationPreview {
            id: "db1".to_owned(),
            engine: "sqlite".to_owned(),
            pending_scripts: vec!["0002_idx.sql".to_owned()],
            entries: vec![DbDiffEntry {
                object_name: "idx_readings_ts".to_owned(),
                kind: DbDiffKind::CreateIndex,
                detail: "CREATE INDEX idx_readings_ts".to_owned(),
            }],
        }];

        let preview = build_install_preview(Some("1.0.0"), "1.1.0", &ops, &cfg, &db);
        assert_eq!(preview.context, "upgrade");
        assert_eq!(preview.summary.files_added, 1);
        assert_eq!(preview.summary.files_modified, 1);
        assert_eq!(preview.summary.files_preserved, 1);
        assert_eq!(preview.summary.files_removed, 1);
        assert_eq!(preview.summary.config_changes, 1);
        assert_eq!(preview.summary.db_changes, 1);

        let text = preview.format_text();
        assert!(text.contains("[upgrade] 1.0.0 -> 1.1.0"));
        assert!(text.contains("+ new.dll"));
        assert!(text.contains("~ app.exe"));
        assert!(text.contains("! config/app.json"));
        assert!(text.contains("- old.dll"));
        assert!(text.contains("+ server.timeout = 30"));
        assert!(text.contains("[create_index] idx_readings_ts"));
    }

    #[test]
    fn previews_restore_diff_against_current_receipt() {
        let snap = SnapshotManifest {
            schema_version: 1,
            meta: SnapshotMeta {
                id: "snap-1".to_owned(),
                app_id: "com.example.app".to_owned(),
                version: "1.0.0".to_owned(),
                tag: "golden".to_owned(),
                created_at_unix: 1_700_000_000,
                locked: true,
                has_db: true,
                file_count: 3,
                archive_size_bytes: 123,
                archive_sha256: "deadbeef".to_owned(),
            },
            install_dir: "C:\\App".to_owned(),
            files: vec![
                SnapshotFileEntry {
                    archive_path: "files/app.exe".to_owned(),
                    rel_path: "app.exe".to_owned(),
                    kind: SnapshotEntryKind::ReceiptFile,
                    sha256: "hash_v1".to_owned(),
                    size_bytes: 100,
                },
                SnapshotFileEntry {
                    archive_path: "files/same.dll".to_owned(),
                    rel_path: "same.dll".to_owned(),
                    kind: SnapshotEntryKind::ReceiptFile,
                    sha256: "hash_same".to_owned(),
                    size_bytes: 50,
                },
                SnapshotFileEntry {
                    archive_path: "db/equipment.db".to_owned(),
                    rel_path: "equipment.db".to_owned(),
                    kind: SnapshotEntryKind::Database,
                    sha256: "hash_db".to_owned(),
                    size_bytes: 4096,
                },
            ],
            registry_meta: None,
            service_meta: None,
        };

        let current = InstallReceipt::new(
            "com.example.app".to_owned(),
            "1.2.0".to_owned(),
            InstallScope::PerUser,
            "C:\\App".to_owned(),
            vec!["core".to_owned()],
            BTreeMap::new(),
            vec![
                InstalledFileRecord {
                    rel_path: "app.exe".to_owned(),
                    component: "core".to_owned(),
                    sha256: "hash_v2".to_owned(),
                    preserve_if_modified: false,
                },
                InstalledFileRecord {
                    rel_path: "same.dll".to_owned(),
                    component: "core".to_owned(),
                    sha256: "hash_same".to_owned(),
                    preserve_if_modified: false,
                },
                InstalledFileRecord {
                    rel_path: "extra.dll".to_owned(),
                    component: "core".to_owned(),
                    sha256: "hash_extra".to_owned(),
                    preserve_if_modified: false,
                },
            ],
        );

        let diff = preview_restore_diff(&snap, Some(&current));
        assert_eq!(diff.context, "restore");
        assert_eq!(diff.from_version.as_deref(), Some("1.2.0"));
        assert_eq!(diff.to_version, "1.0.0");
        assert_eq!(diff.summary.files_added, 0);
        assert_eq!(diff.summary.files_modified, 1);
        assert_eq!(diff.summary.files_removed, 1);
        assert_eq!(diff.summary.db_changes, 1);
        assert!(
            diff.files
                .iter()
                .any(|f| f.rel_path == "same.dll" && f.kind == FileDiffKind::Unchanged)
        );
        assert!(
            diff.files
                .iter()
                .any(|f| f.rel_path == "app.exe" && f.kind == FileDiffKind::Modified)
        );
        assert!(
            diff.files
                .iter()
                .any(|f| f.rel_path == "extra.dll" && f.kind == FileDiffKind::Removed)
        );
        let text = diff.format_text();
        assert!(!text.contains("same.dll"));
        assert!(text.contains("[data_change] equipment.db"));
    }
}
