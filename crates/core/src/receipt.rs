//! Install receipt (`install-receipt.json`) persistence and smart-upgrade file diff planning.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::archive::StagedFile;
use crate::error::{Result, TinPackError};
use crate::logging::now_unix;
use crate::manifest::InstallScope;

/// Canonical receipt filename stored in the installation root.
pub const RECEIPT_FILENAME: &str = "install-receipt.json";
/// Current receipt schema version.
pub const RECEIPT_SCHEMA_VERSION: u32 = 1;

/// Record describing a single installed file tracked by `install-receipt.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFileRecord {
    pub rel_path: String,
    pub component: String,
    pub sha256: String,
    #[serde(default)]
    pub preserve_if_modified: bool,
}

/// Recorded registry value written during install for accurate rollback and uninstall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedRegistryEntry {
    pub hive: String,
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub prev: Option<String>,
}

/// Recorded environment variable mutation for clean reversal on uninstall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedEnvVar {
    pub scope: String,
    pub name: String,
    pub added_entry: String,
}

/// Recorded autostart entry written during install for clean removal on uninstall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecordedAutostart {
    pub id: String,
    pub scope: String,
    pub name: String,
}

/// Persistent single source of truth for smart upgrades, repair, rollback, and uninstall.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstallReceipt {
    pub schema_version: u32,
    pub app_id: String,
    pub version: String,
    pub scope: InstallScope,
    pub install_dir: String,
    pub installed_at_unix: u64,
    pub selected_components: Vec<String>,
    #[serde(default)]
    pub wizard_answers: BTreeMap<String, String>,
    pub files: Vec<InstalledFileRecord>,
    #[serde(default)]
    pub backup_dir: Option<String>,
    #[serde(default)]
    pub services: Vec<String>,
    #[serde(default)]
    pub firewall_rules: Vec<String>,
    #[serde(default)]
    pub registry_entries: Vec<RecordedRegistryEntry>,
    #[serde(default)]
    pub env_vars: Vec<RecordedEnvVar>,
    #[serde(default)]
    pub shortcuts: Vec<String>,
    #[serde(default)]
    pub associations: Vec<String>,
    #[serde(default)]
    pub autostarts: Vec<RecordedAutostart>,
    #[serde(default)]
    pub update_feed_url: Option<String>,
    #[serde(default)]
    pub update_channel: Option<String>,
    #[serde(default)]
    pub update_public_key_ed25519: Option<String>,
}

impl InstallReceipt {
    /// Construct a new receipt stamped with the current Unix time.
    #[must_use]
    pub fn new(
        app_id: String,
        version: String,
        scope: InstallScope,
        install_dir: String,
        selected_components: Vec<String>,
        wizard_answers: BTreeMap<String, String>,
        files: Vec<InstalledFileRecord>,
    ) -> Self {
        Self {
            schema_version: RECEIPT_SCHEMA_VERSION,
            app_id,
            version,
            scope,
            install_dir,
            installed_at_unix: now_unix(),
            selected_components,
            wizard_answers,
            files,
            backup_dir: None,
            services: Vec::new(),
            firewall_rules: Vec::new(),
            registry_entries: Vec::new(),
            env_vars: Vec::new(),
            shortcuts: Vec::new(),
            associations: Vec::new(),
            autostarts: Vec::new(),
            update_feed_url: None,
            update_channel: None,
            update_public_key_ed25519: None,
        }
    }

    #[must_use]
    pub fn with_backup_dir(mut self, backup_dir: Option<String>) -> Self {
        self.backup_dir = backup_dir;
        self
    }

    #[must_use]
    pub fn with_services(mut self, services: Vec<String>) -> Self {
        self.services = services;
        self
    }

    #[must_use]
    pub fn with_firewall_rules(mut self, firewall_rules: Vec<String>) -> Self {
        self.firewall_rules = firewall_rules;
        self
    }

    #[must_use]
    pub fn with_registry_entries(mut self, registry_entries: Vec<RecordedRegistryEntry>) -> Self {
        self.registry_entries = registry_entries;
        self
    }

    #[must_use]
    pub fn with_env_vars(mut self, env_vars: Vec<RecordedEnvVar>) -> Self {
        self.env_vars = env_vars;
        self
    }

    #[must_use]
    pub fn with_shortcuts(mut self, shortcuts: Vec<String>) -> Self {
        self.shortcuts = shortcuts;
        self
    }

    #[must_use]
    pub fn with_associations(mut self, associations: Vec<String>) -> Self {
        self.associations = associations;
        self
    }

    #[must_use]
    pub fn with_autostarts(mut self, autostarts: Vec<RecordedAutostart>) -> Self {
        self.autostarts = autostarts;
        self
    }

    #[must_use]
    pub fn with_update_feed_url(mut self, update_feed_url: Option<String>) -> Self {
        self.update_feed_url = update_feed_url;
        self
    }

    #[must_use]
    pub fn with_update_channel(mut self, update_channel: Option<String>) -> Self {
        self.update_channel = update_channel;
        self
    }

    #[must_use]
    pub fn with_update_public_key_ed25519(
        mut self,
        update_public_key_ed25519: Option<String>,
    ) -> Self {
        self.update_public_key_ed25519 = update_public_key_ed25519;
        self
    }

    /// Load `install-receipt.json` from `install_dir`, returning `Ok(None)` if absent.
    pub fn load_optional(install_dir: &Path) -> Result<Option<Self>> {
        let path = install_dir.join(RECEIPT_FILENAME);
        if !path.exists() {
            return Ok(None);
        }
        let data = fs::read(&path).map_err(|e| TinPackError::io(&path, e))?;
        let receipt: Self = serde_json::from_slice(&data)?;
        Ok(Some(receipt))
    }

    /// Atomically persist `install-receipt.json` via write-tmp, fsync, and replace/rename.
    pub fn save_atomic(&self, install_dir: &Path) -> Result<()> {
        fs::create_dir_all(install_dir).map_err(|e| TinPackError::io(install_dir, e))?;
        let target = install_dir.join(RECEIPT_FILENAME);
        let tmp = install_dir.join(format!("{RECEIPT_FILENAME}.tmp"));
        let bytes = serde_json::to_vec_pretty(self)?;

        {
            let mut f = File::create(&tmp).map_err(|e| TinPackError::io(&tmp, e))?;
            std::io::Write::write_all(&mut f, &bytes).map_err(|e| TinPackError::io(&tmp, e))?;
            f.sync_all().map_err(|e| TinPackError::io(&tmp, e))?;
        }
        if target.exists() {
            fs::remove_file(&target).map_err(|e| TinPackError::io(&target, e))?;
        }
        fs::rename(&tmp, &target).map_err(|e| TinPackError::io(&target, e))?;
        Ok(())
    }
}

/// Planned operation computed for a single file during install, upgrade, or repair.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilePlanOp {
    Create { staged: StagedKey },
    Update { staged: StagedKey },
    Repair { staged: StagedKey },
    SkipUnchanged,
    PreserveModifiedWriteNew { staged: StagedKey },
    Remove { rel_path: String },
}

/// Key info for a staged file inside a [`FilePlanOp`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedKey {
    pub rel_path: String,
    pub sha256: String,
}

/// Compute per-file diff operations between an optional previous receipt, staged files, and disk.
pub fn compute_file_plan(
    old_receipt: Option<&InstallReceipt>,
    staged_files: &[StagedFile],
    install_dir: &Path,
    repair_mode: bool,
) -> Result<Vec<FilePlanOp>> {
    let mut old_map: BTreeMap<&str, &InstalledFileRecord> = BTreeMap::new();
    if let Some(old) = old_receipt {
        for rec in &old.files {
            old_map.insert(rec.rel_path.as_str(), rec);
        }
    }

    let mut ops = Vec::new();
    let mut next_paths: BTreeSet<&str> = BTreeSet::new();

    for staged in staged_files {
        next_paths.insert(staged.rel_path.as_str());
        let target_path = install_dir.join(&staged.rel_path);
        let key = StagedKey {
            rel_path: staged.rel_path.clone(),
            sha256: staged.sha256.clone(),
        };

        let Some(old_rec) = old_map.get(staged.rel_path.as_str()) else {
            ops.push(if target_path.exists() {
                FilePlanOp::Update { staged: key }
            } else {
                FilePlanOp::Create { staged: key }
            });
            continue;
        };

        if !target_path.exists() {
            ops.push(FilePlanOp::Repair { staged: key });
            continue;
        }

        let disk_hash = sha256_file(&target_path)?;
        let preserve = staged.preserve_if_modified || old_rec.preserve_if_modified;

        if old_rec.sha256 == staged.sha256 {
            if disk_hash != staged.sha256 {
                if preserve && !repair_mode {
                    ops.push(FilePlanOp::SkipUnchanged);
                } else {
                    ops.push(FilePlanOp::Repair { staged: key });
                }
            } else {
                ops.push(FilePlanOp::SkipUnchanged);
            }
        } else if preserve && disk_hash != old_rec.sha256 {
            ops.push(FilePlanOp::PreserveModifiedWriteNew { staged: key });
        } else {
            ops.push(FilePlanOp::Update { staged: key });
        }
    }

    if let Some(old) = old_receipt {
        for rec in &old.files {
            if next_paths.contains(rec.rel_path.as_str()) {
                continue;
            }
            let target_path = install_dir.join(&rec.rel_path);
            if !target_path.exists() {
                continue;
            }
            if rec.preserve_if_modified {
                let disk_hash = sha256_file(&target_path)?;
                if disk_hash != rec.sha256 {
                    // Preserve user-modified config files even when removed from a newer version.
                    continue;
                }
            }
            ops.push(FilePlanOp::Remove {
                rel_path: rec.rel_path.clone(),
            });
        }
    }

    Ok(ops)
}

/// Compute lowercase hex SHA-256 digest of a file on disk.
pub fn sha256_file(path: &Path) -> Result<String> {
    let mut file = File::open(path).map_err(|e| TinPackError::io(path, e))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let read = file.read(&mut buf).map_err(|e| TinPackError::io(path, e))?;
        if read == 0 {
            break;
        }
        hasher.update(&buf[..read]);
    }
    Ok(hex::encode(hasher.finalize()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_legacy_m1_receipt_with_defaults() {
        let legacy = r#"{
            "schema_version": 1,
            "app_id": "com.example.legacy",
            "version": "1.0.0",
            "scope": "per_user",
            "install_dir": "C:\\Apps\\Legacy",
            "installed_at_unix": 1700000000,
            "selected_components": ["core"],
            "files": []
        }"#;
        let receipt: InstallReceipt = serde_json::from_str(legacy).unwrap();
        assert_eq!(receipt.backup_dir, None);
        assert!(receipt.services.is_empty());
        assert!(receipt.firewall_rules.is_empty());
        assert!(receipt.registry_entries.is_empty());
        assert!(receipt.env_vars.is_empty());
        assert!(receipt.shortcuts.is_empty());
        assert!(receipt.associations.is_empty());
        assert!(receipt.autostarts.is_empty());
        assert_eq!(receipt.update_feed_url, None);
        assert_eq!(receipt.update_channel, None);
        assert_eq!(receipt.update_public_key_ed25519, None);
    }

    #[test]
    fn roundtrips_m2_receipt_fields() {
        let receipt = InstallReceipt::new(
            "com.example.m2".to_owned(),
            "1.4.0".to_owned(),
            InstallScope::PerMachine,
            "C:\\Program Files\\M2".to_owned(),
            vec!["core".to_owned()],
            BTreeMap::new(),
            Vec::new(),
        )
        .with_backup_dir(Some("C:\\ProgramData\\M2\\backups".to_owned()))
        .with_services(vec!["M2Agent".to_owned()])
        .with_firewall_rules(vec!["M2 HTTP".to_owned()])
        .with_registry_entries(vec![RecordedRegistryEntry {
            hive: "HKLM".to_owned(),
            path: "Software\\Example\\M2".to_owned(),
            name: "InstallDir".to_owned(),
            prev: None,
        }])
        .with_env_vars(vec![RecordedEnvVar {
            scope: "machine".to_owned(),
            name: "PATH".to_owned(),
            added_entry: "C:\\Program Files\\M2\\bin".to_owned(),
        }])
        .with_shortcuts(vec!["C:\\Users\\Public\\Desktop\\M2.lnk".to_owned()])
        .with_associations(vec![".m2proj".to_owned()])
        .with_autostarts(vec![RecordedAutostart {
            id: "m2_run".to_owned(),
            scope: "machine".to_owned(),
            name: "M2 Suite".to_owned(),
        }])
        .with_update_feed_url(Some("https://updates.example.com/releases.json".to_owned()))
        .with_update_channel(Some("stable".to_owned()))
        .with_update_public_key_ed25519(Some("dGVzdHB1YmtleQ==".to_owned()));

        let json = serde_json::to_string(&receipt).unwrap();
        let parsed: InstallReceipt = serde_json::from_str(&json).unwrap();
        assert_eq!(
            parsed.backup_dir.as_deref(),
            Some("C:\\ProgramData\\M2\\backups")
        );
        assert_eq!(parsed.services, vec!["M2Agent"]);
        assert_eq!(parsed.firewall_rules, vec!["M2 HTTP"]);
        assert_eq!(parsed.registry_entries.len(), 1);
        assert_eq!(parsed.env_vars.len(), 1);
        assert_eq!(parsed.shortcuts, vec!["C:\\Users\\Public\\Desktop\\M2.lnk"]);
        assert_eq!(parsed.associations, vec![".m2proj"]);
        assert_eq!(parsed.autostarts.len(), 1);
        assert_eq!(
            parsed.update_feed_url.as_deref(),
            Some("https://updates.example.com/releases.json")
        );
        assert_eq!(parsed.update_channel.as_deref(), Some("stable"));
        assert_eq!(
            parsed.update_public_key_ed25519.as_deref(),
            Some("dGVzdHB1YmtleQ==")
        );
    }
}
