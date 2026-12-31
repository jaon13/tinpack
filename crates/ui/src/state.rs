//! UI state model, adaptive visibility flags, 3-stage morphing phase, and modal states.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::time::Instant;

use egui::Color32;
use tinpack_core::backup::{self, SnapshotMeta};
use tinpack_core::diff::ChangePreview;
use tinpack_core::engine::resolve_install_dir;
use tinpack_core::manifest::{
    InstallScope, InstallScopeMode, InterpolationContext, TinPackManifest, UiMode, interpolate,
};
use tinpack_core::receipt::InstallReceipt;
use tinpack_core::win32::{self, LockedProcessInfo};

use crate::i18n::Locale;
use crate::theme::parse_hex_color;

const AUTO_BACKUP_BUFFER_BYTES: u64 = 16 * 1024 * 1024;
const DEFAULT_REQUIRED_BYTES: u64 = 148 * 1024 * 1024;

/// Active screen shown inside the Design B Spatial Sheet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    Install,
    Options,
    Backup,
    Update,
    Running,
    Lock,
    Error,
    Done,
    Maintenance,
    Modify,
    Uninstall,
}

/// 3-stage State-Driven Smart Morphing phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UxPhase {
    Interactive,
    Running,
    Attention,
}

/// Kind of background operation currently running or completed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    Install,
    Restore,
    Update,
    Repair,
    Modify,
    Uninstall,
}

/// Preset profile shown in the `Options` segmented control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Standard,
    WithService,
    Minimal,
}

/// Target field updated when the Folder Tree Picker confirms a directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FolderTarget {
    Install,
    Data,
    Backup,
}

/// Active tab inside the 3-tab Change/Config/DB Diff Preview modal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffTab {
    Summary,
    Config,
    Db,
}

/// Context for the Diff Preview modal.
#[derive(Debug, Clone)]
pub enum DiffContext {
    Install,
    Restore { snapshot_id: String },
}

/// Adaptive visibility flags derived from `tinpack.toml` (unconfigured features stay hidden).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdaptiveFlags {
    pub show_presets: bool,
    pub show_data_dir: bool,
    pub show_scope: bool,
    pub show_config: bool,
    pub show_db: bool,
    pub show_backup: bool,
    pub show_update: bool,
    pub show_service: bool,
    pub show_eula: bool,
}

impl AdaptiveFlags {
    /// Compute visibility strictly from what the manifest defines and enables.
    #[must_use]
    pub fn from_manifest(manifest: &TinPackManifest) -> Self {
        let show_service = !manifest.services.is_empty();
        let has_optional_components = manifest.components.iter().any(|c| !c.required);
        let show_db = !manifest.db_migrations.is_empty();
        Self {
            show_presets: show_service || has_optional_components,
            show_data_dir: manifest.wizard.fields.iter().any(|f| f.id == "data_dir") || show_db,
            show_scope: manifest.install.scope == InstallScopeMode::Selectable,
            show_config: !manifest.config_updates.is_empty(),
            show_db,
            show_backup: manifest.backup.enabled,
            show_update: manifest.update.enabled,
            show_service,
            show_eula: !manifest.install.license_ko.trim().is_empty()
                || !manifest.install.license_en.trim().is_empty(),
        }
    }

    /// Whether the Options view has at least one visible control to display.
    #[must_use]
    pub const fn has_options(&self) -> bool {
        self.show_presets
            || self.show_data_dir
            || self.show_scope
            || self.show_service
            || self.show_config
            || self.show_db
    }
}

/// Transient toast banner rendered at the bottom of the Spatial Sheet.
#[derive(Debug, Clone)]
pub struct ToastState {
    pub message: String,
    pub color: Color32,
    pub expires_at: Instant,
}

/// Diff Preview modal state.
#[derive(Debug, Clone)]
pub struct DiffModalState {
    pub context: DiffContext,
    pub tab: DiffTab,
}

/// Launch configuration passed into [`crate::launch_installer_ui`].
#[derive(Debug, Clone)]
pub struct UiLaunchConfig {
    pub exe_path: PathBuf,
    pub manifest: TinPackManifest,
    pub existing_receipt: Option<InstallReceipt>,
    pub initial_dir: Option<PathBuf>,
    pub initial_scope: Option<InstallScope>,
    pub initial_backup_dir: Option<PathBuf>,
    pub force_warp: bool,
    pub demo_mode: bool,
    pub smoke_exit_ms: Option<u64>,
    pub capture_dir: Option<PathBuf>,
    pub brand_logo_bytes: Option<Vec<u8>>,
}

/// Full mutable state of the TinPack Design B UI.
pub struct UiState {
    pub exe_path: PathBuf,
    pub manifest: TinPackManifest,
    pub existing_receipt: Option<InstallReceipt>,
    pub demo_mode: bool,
    pub smoke_exit_ms: Option<u64>,
    pub started_at: Instant,
    pub locale: Locale,
    pub accent: Color32,
    pub flags: AdaptiveFlags,
    pub floating_mode: bool,
    pub embedded_preview: bool,
    pub view: View,
    pub expanded: bool,
    pub pinned: bool,
    pub scope: InstallScope,
    pub install_dir: PathBuf,
    pub data_dir: PathBuf,
    pub backup_dir: PathBuf,
    pub preset: Preset,
    pub selected_components: BTreeSet<String>,
    pub port: String,
    pub wizard_answers: BTreeMap<String, String>,
    pub auto_backup: bool,
    pub merge_config: bool,
    pub auto_db: bool,
    pub backup_db: bool,
    pub max_snapshots: usize,
    pub new_backup_tag: String,
    pub backup_before_uninstall: bool,
    pub purge_user_data: bool,
    pub eula_accepted: bool,
    pub run_kind: RunKind,
    pub progress_pct: u8,
    pub progress_message: String,
    pub reboot_required: bool,
    pub error_summary: String,
    pub log_lines: Vec<String>,
    pub locked_processes: Vec<LockedProcessInfo>,
    pub snapshots: Vec<SnapshotMeta>,
    pub current_diff: Option<ChangePreview>,
    pub local_update_note: Option<String>,
    pub toast: Option<ToastState>,
    pub diff_modal: Option<DiffModalState>,
    pub log_modal_open: bool,
    pub eula_modal_open: bool,
    pub window_title: String,
    pub last_viewport_size: Option<(f32, f32)>,
    pub exit_code: i32,
}

impl UiState {
    /// Build initial UI state from a [`UiLaunchConfig`].
    #[must_use]
    pub fn from_config(cfg: UiLaunchConfig) -> Self {
        let locale = Locale::from_manifest_or_system(&cfg.manifest.i18n.default_locale);
        let flags = AdaptiveFlags::from_manifest(&cfg.manifest);
        let accent = parse_hex_color(&cfg.manifest.branding.accent_color);
        let scope = cfg
            .initial_scope
            .unwrap_or(cfg.manifest.install.default_scope);
        let install_dir = resolve_install_dir(&cfg.manifest, scope, cfg.initial_dir.as_deref());

        let interp = InterpolationContext {
            install_dir: install_dir.to_string_lossy().into_owned(),
            app_id: cfg.manifest.app.id.clone(),
            app_name: cfg.manifest.app.name.clone(),
            app_version: cfg.manifest.app.version.clone(),
            scope_program_files: std::env::var("ProgramFiles")
                .unwrap_or_else(|_| r"C:\Program Files".to_owned()),
            scope_program_data: std::env::var("ProgramData")
                .unwrap_or_else(|_| r"C:\ProgramData".to_owned()),
            scope_local_app_data: std::env::var("LOCALAPPDATA")
                .unwrap_or_else(|_| std::env::temp_dir().to_string_lossy().into_owned()),
            fields: BTreeMap::new(),
        };

        let backup_dir = cfg
            .initial_backup_dir
            .clone()
            .or_else(|| {
                cfg.existing_receipt
                    .as_ref()
                    .and_then(|r| r.backup_dir.as_deref())
                    .map(PathBuf::from)
            })
            .unwrap_or_else(|| PathBuf::from(interpolate(&cfg.manifest.backup.store_dir, &interp)));

        let mut wizard_answers = BTreeMap::new();
        let mut data_dir = install_dir.join("data");
        let mut port = "8080".to_owned();
        for field in &cfg.manifest.wizard.fields {
            let val = interpolate(&field.default, &interp);
            if field.id == "data_dir" && !val.is_empty() {
                data_dir = PathBuf::from(&val);
            }
            if field.kind == "port" && !val.is_empty() {
                port.clone_from(&val);
            }
            wizard_answers.insert(field.id.clone(), val);
        }

        let selected_components: BTreeSet<String> = cfg
            .manifest
            .default_selected_components()
            .into_iter()
            .collect();

        let is_installed = cfg.existing_receipt.is_some();
        let initial_view = match &cfg.existing_receipt {
            None => View::Install,
            Some(existing) if existing.version != cfg.manifest.app.version && flags.show_update => {
                View::Update
            }
            Some(_) => View::Maintenance,
        };

        let snapshots = if flags.show_backup && !cfg.demo_mode {
            backup::list_snapshots(&backup_dir).unwrap_or_default()
        } else if cfg.demo_mode && is_installed && flags.show_backup {
            build_demo_snapshots(
                &cfg.manifest.app.id,
                &cfg.manifest.app.version,
                locale,
                flags.show_db,
            )
        } else {
            Vec::new()
        };

        let floating_mode = cfg.manifest.ui.mode == UiMode::FloatingPod;

        Self {
            exe_path: cfg.exe_path,
            existing_receipt: cfg.existing_receipt,
            demo_mode: cfg.demo_mode,
            smoke_exit_ms: cfg.smoke_exit_ms,
            started_at: Instant::now(),
            locale,
            accent,
            flags,
            floating_mode,
            embedded_preview: false,
            view: initial_view,
            expanded: true,
            pinned: false,
            scope,
            install_dir,
            data_dir,
            backup_dir,
            preset: if flags.show_service {
                Preset::WithService
            } else {
                Preset::Standard
            },
            selected_components,
            port,
            wizard_answers,
            auto_backup: is_installed
                && flags.show_backup
                && cfg.manifest.backup.auto_before_upgrade,
            merge_config: flags.show_config,
            auto_db: flags.show_db,
            backup_db: flags.show_backup && cfg.manifest.backup.include_db,
            max_snapshots: cfg.manifest.backup.max_snapshots,
            new_backup_tag: String::new(),
            backup_before_uninstall: flags.show_backup && cfg.manifest.backup.auto_before_uninstall,
            purge_user_data: false,
            eula_accepted: !flags.show_eula,
            run_kind: RunKind::Install,
            progress_pct: 0,
            progress_message: String::new(),
            reboot_required: false,
            error_summary: String::new(),
            log_lines: Vec::new(),
            locked_processes: Vec::new(),
            snapshots,
            current_diff: None,
            local_update_note: None,
            toast: None,
            diff_modal: None,
            log_modal_open: false,
            eula_modal_open: false,
            window_title: format!("{} Installer", cfg.manifest.app.name),
            last_viewport_size: None,
            exit_code: 0,
            manifest: cfg.manifest,
        }
    }

    /// Map the current [`View`] to its 3-stage smart morphing [`UxPhase`].
    #[must_use]
    pub const fn phase(&self) -> UxPhase {
        match self.view {
            View::Running => UxPhase::Running,
            View::Lock | View::Error | View::Done => UxPhase::Attention,
            View::Install
            | View::Options
            | View::Backup
            | View::Update
            | View::Maintenance
            | View::Modify
            | View::Uninstall => UxPhase::Interactive,
        }
    }

    /// Whether any modal overlay is currently open inside the sheet.
    #[must_use]
    pub const fn has_modal(&self) -> bool {
        self.diff_modal.is_some() || self.log_modal_open || self.eula_modal_open
    }

    /// Whether an existing installation receipt was detected.
    #[must_use]
    pub const fn is_installed(&self) -> bool {
        self.existing_receipt.is_some()
    }

    /// Return the visible bottom dock tabs respecting both install state and manifest flags.
    #[must_use]
    pub fn effective_dock_tabs(&self) -> Vec<View> {
        if !self.is_installed() {
            let mut tabs = vec![View::Install];
            if self.flags.has_options() {
                tabs.push(View::Options);
            }
            return tabs;
        }
        let mut tabs = vec![View::Maintenance];
        if self.flags.has_options() {
            tabs.push(View::Options);
        }
        if self.flags.show_backup {
            tabs.push(View::Backup);
        }
        if self.flags.show_update {
            tabs.push(View::Update);
        }
        tabs
    }

    /// Apply a component selection preset and synchronize `selected_components`.
    pub fn apply_preset(&mut self, preset: Preset) {
        self.preset = preset;
        self.selected_components = self
            .manifest
            .components
            .iter()
            .filter(|c| match preset {
                Preset::Minimal => c.required,
                Preset::Standard => c.required || c.default_selected,
                Preset::WithService => true,
            })
            .map(|c| c.id.clone())
            .collect();
    }

    /// Required disk space in bytes, adding backup headroom when auto-backup is toggled on.
    #[must_use]
    pub fn required_space_bytes(&self) -> u64 {
        let base = if self.manifest.install.required_space_mb > 0 {
            self.manifest
                .install
                .required_space_mb
                .saturating_mul(1024 * 1024)
        } else {
            DEFAULT_REQUIRED_BYTES
        };
        if self.is_installed() && self.flags.show_backup && self.auto_backup {
            base.saturating_add(AUTO_BACKUP_BUFFER_BYTES)
        } else {
            base
        }
    }

    /// Free disk bytes on the currently selected install drive (returns `u64::MAX` on lookup error).
    #[must_use]
    pub fn available_space_bytes(&self) -> u64 {
        win32::get_disk_free_bytes(&self.install_dir).unwrap_or(u64::MAX)
    }

    /// Whether the install drive has enough free space.
    #[must_use]
    pub fn has_enough_disk_space(&self) -> bool {
        self.available_space_bytes() >= self.required_space_bytes()
    }

    /// Whether the primary Install button should be enabled.
    #[must_use]
    pub fn can_start_install(&self) -> bool {
        (!self.flags.show_eula || self.eula_accepted) && self.has_enough_disk_space()
    }

    /// Display a short-lived toast banner at the bottom of the sheet.
    pub fn push_toast(&mut self, message: impl Into<String>, color: Color32) {
        self.toast = Some(ToastState {
            message: message.into(),
            color,
            expires_at: Instant::now() + std::time::Duration::from_secs(3),
        });
    }

    /// Format bytes into a concise human-readable readout (`GB` or `MB`).
    #[must_use]
    pub fn format_bytes(bytes: u64) -> String {
        const MB: f64 = 1024.0 * 1024.0;
        const GB: f64 = 1024.0 * MB;
        if bytes >= 1024 * 1024 * 1024 {
            format!("{:.1} GB", bytes as f64 / GB)
        } else {
            format!("{:.0} MB", bytes as f64 / MB)
        }
    }

    /// Load snapshot metadata list from `backup_dir` (no-op in demo mode).
    pub fn refresh_snapshots(&mut self) {
        if self.flags.show_backup && !self.demo_mode {
            self.snapshots = backup::list_snapshots(&self.backup_dir).unwrap_or_default();
        }
    }

    /// Transition into `View::Running` and auto-collapse into the floating Aura Orb when unpinned.
    pub fn begin_run(&mut self, kind: RunKind, initial_message: &str) {
        self.run_kind = kind;
        self.progress_pct = 0;
        self.progress_message = initial_message.to_owned();
        self.reboot_required = false;
        self.view = View::Running;
        if self.floating_mode && self.manifest.ui.auto_collapse_on_run && !self.pinned {
            self.expanded = false;
        }
    }

    /// Populate sample backup snapshot entries for demo mode and screenshot capture.
    pub fn seed_demo_snapshots(&mut self) {
        self.snapshots = build_demo_snapshots(
            &self.manifest.app.id,
            &self.manifest.app.version,
            self.locale,
            self.flags.show_db,
        );
    }
}

fn build_demo_snapshots(
    app_id: &str,
    version: &str,
    locale: Locale,
    has_db: bool,
) -> Vec<SnapshotMeta> {
    let (tag1, tag2) = match locale {
        Locale::Ko => ("오늘 저장됨", "안정 버전"),
        Locale::En => ("Saved today", "Stable release"),
    };
    vec![
        SnapshotMeta {
            id: "demo_snap_1".to_owned(),
            app_id: app_id.to_owned(),
            version: version.to_owned(),
            tag: tag1.to_owned(),
            created_at_unix: 1_798_600_000,
            locked: false,
            has_db,
            file_count: 42,
            archive_size_bytes: 18 * 1024 * 1024,
            archive_sha256: String::new(),
        },
        SnapshotMeta {
            id: "demo_snap_2".to_owned(),
            app_id: app_id.to_owned(),
            version: "1.3.2".to_owned(),
            tag: tag2.to_owned(),
            created_at_unix: 1_798_500_000,
            locked: true,
            has_db,
            file_count: 39,
            archive_size_bytes: 16 * 1024 * 1024,
            archive_sha256: String::new(),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_manifest() -> TinPackManifest {
        TinPackManifest::from_toml_str(
            r#"
[app]
id = "com.example.uitest"
name = "UiTest"
version = "1.0.0"

[[components]]
id = "core"
source = "dist/core"
"#,
        )
        .unwrap()
    }

    #[test]
    fn adaptive_flags_hide_unconfigured_features() {
        // Tinbox-like minimal manifest: default selectable scope, single required component.
        let m = sample_manifest();
        let flags = AdaptiveFlags::from_manifest(&m);
        assert!(!flags.show_presets);
        assert!(!flags.show_data_dir);
        assert!(flags.show_scope);
        assert!(!flags.show_config);
        assert!(!flags.show_db);
        assert!(!flags.show_backup);
        assert!(!flags.show_update);
        assert!(!flags.show_service);
        assert!(!flags.show_eula);
        assert!(flags.has_options());

        let st = UiState::from_config(UiLaunchConfig {
            exe_path: PathBuf::from("Setup.exe"),
            manifest: m.clone(),
            existing_receipt: None,
            initial_dir: None,
            initial_scope: Some(InstallScope::PerUser),
            initial_backup_dir: None,
            force_warp: true,
            demo_mode: true,
            smoke_exit_ms: None,
            capture_dir: None,
            brand_logo_bytes: None,
        });
        assert_eq!(st.effective_dock_tabs(), vec![View::Install, View::Options]);
        assert!(st.eula_accepted);

        // Locked scope + no optional features -> hide Options tab entirely.
        let mut locked = m;
        locked.install.scope = InstallScopeMode::PerUser;
        let locked_flags = AdaptiveFlags::from_manifest(&locked);
        assert!(!locked_flags.show_scope);
        assert!(!locked_flags.has_options());
        let st_locked = UiState::from_config(UiLaunchConfig {
            exe_path: PathBuf::from("Setup.exe"),
            manifest: locked,
            existing_receipt: None,
            initial_dir: None,
            initial_scope: Some(InstallScope::PerUser),
            initial_backup_dir: None,
            force_warp: true,
            demo_mode: true,
            smoke_exit_ms: None,
            capture_dir: None,
            brand_logo_bytes: None,
        });
        assert_eq!(st_locked.effective_dock_tabs(), vec![View::Install]);
    }

    #[test]
    fn adaptive_flags_enable_presets_and_data_dir_when_configured() {
        let m = TinPackManifest::from_toml_str(
            r#"
[app]
id = "com.example.opt"
name = "OptTest"
version = "1.0.0"

[install]
scope = "per_user"

[[components]]
id = "core"
source = "dist/core"
required = true

[[components]]
id = "extras"
source = "dist/extras"
required = false
default_selected = true

[[wizard.fields]]
id = "data_dir"
kind = "folder"
default = "${install_dir}\\data"
"#,
        )
        .unwrap();
        let flags = AdaptiveFlags::from_manifest(&m);
        assert!(flags.show_presets);
        assert!(flags.show_data_dir);
        assert!(!flags.show_scope);
        assert!(!flags.show_service);
        assert!(flags.has_options());

        let mut st = UiState::from_config(UiLaunchConfig {
            exe_path: PathBuf::from("Setup.exe"),
            manifest: m,
            existing_receipt: None,
            initial_dir: None,
            initial_scope: Some(InstallScope::PerUser),
            initial_backup_dir: None,
            force_warp: true,
            demo_mode: true,
            smoke_exit_ms: None,
            capture_dir: None,
            brand_logo_bytes: None,
        });
        st.apply_preset(Preset::Minimal);
        assert_eq!(st.selected_components, BTreeSet::from(["core".to_owned()]));
        st.apply_preset(Preset::Standard);
        assert_eq!(
            st.selected_components,
            BTreeSet::from(["core".to_owned(), "extras".to_owned()])
        );
    }

    #[test]
    fn phase_transitions_and_eula_gating() {
        let mut m = sample_manifest();
        m.install.license_ko = "assets/EULA.ko.txt".to_owned();
        m.backup.enabled = true;
        m.update.enabled = true;

        // Fresh install hides Backup and Update even when enabled in the manifest.
        let mut st = UiState::from_config(UiLaunchConfig {
            exe_path: PathBuf::from("Setup.exe"),
            manifest: m.clone(),
            existing_receipt: None,
            initial_dir: Some(std::env::temp_dir()),
            initial_scope: Some(InstallScope::PerUser),
            initial_backup_dir: None,
            force_warp: true,
            demo_mode: true,
            smoke_exit_ms: None,
            capture_dir: None,
            brand_logo_bytes: None,
        });
        assert_eq!(st.effective_dock_tabs(), vec![View::Install, View::Options]);
        assert!(!st.auto_backup);
        assert!(!st.eula_accepted);
        assert!(!st.can_start_install());
        st.eula_accepted = true;
        assert!(st.can_start_install());

        assert_eq!(st.phase(), UxPhase::Interactive);
        st.view = View::Running;
        assert_eq!(st.phase(), UxPhase::Running);
        st.view = View::Error;
        assert_eq!(st.phase(), UxPhase::Attention);

        // Already-installed state hides Install and exposes Manage/Options/Backup/Update.
        let receipt = InstallReceipt::new(
            m.app.id.clone(),
            m.app.version.clone(),
            InstallScope::PerUser,
            std::env::temp_dir().to_string_lossy().into_owned(),
            vec!["core".to_owned()],
            BTreeMap::new(),
            Vec::new(),
        );
        let installed = UiState::from_config(UiLaunchConfig {
            exe_path: PathBuf::from("Setup.exe"),
            manifest: m,
            existing_receipt: Some(receipt),
            initial_dir: Some(std::env::temp_dir()),
            initial_scope: Some(InstallScope::PerUser),
            initial_backup_dir: None,
            force_warp: true,
            demo_mode: true,
            smoke_exit_ms: None,
            capture_dir: None,
            brand_logo_bytes: None,
        });
        assert_eq!(
            installed.effective_dock_tabs(),
            vec![View::Maintenance, View::Options, View::Backup, View::Update]
        );
        assert_eq!(installed.view, View::Maintenance);
        assert!(installed.auto_backup);
    }
}
