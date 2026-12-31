//! Studio data model, TOML serialization, validation, and live Design B preview synchronization.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use egui::Color32;
use tinpack_core::manifest::{ComponentDef, ConfigUpdateDef, DbMigrationDef, TinPackManifest};
use tinpack_ui::i18n::Locale;
use tinpack_ui::runner::demo_change_preview;
use tinpack_ui::state::{
    AdaptiveFlags, DiffContext, DiffModalState, DiffTab, RunKind, UiState, View,
};
use tinpack_ui::theme::parse_hex_color;
use tinpack_ui::{demo_installed_receipt, demo_manifest};

/// Preset accent swatches shown in the Branding tab.
pub const ACCENT_SWATCHES: [&str; 6] = [
    "#2563EB", // Brand Blue
    "#0D9488", // Teal
    "#059669", // Emerald
    "#7C3AED", // Violet
    "#E11D48", // Rose
    "#EA580C", // Amber-Orange
];

/// Supported config formats for `[[config_updates]]`.
pub const CONFIG_FORMATS: [&str; 5] = ["json", "yaml", "toml", "ini", "xml"];

/// Supported database engines for `[[db_migrations]]`.
pub const DB_ENGINES: [&str; 2] = ["sqlite", "external"];

/// Active editor tab in the Studio left sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioTab {
    Branding,
    Components,
    ConfigDb,
    Backup,
    Update,
    Build,
}

impl StudioTab {
    pub const ALL: [Self; 6] = [
        Self::Branding,
        Self::Components,
        Self::ConfigDb,
        Self::Backup,
        Self::Update,
        Self::Build,
    ];
}

/// Top-level live preview simulation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewMode {
    FreshInstall,
    Installed,
    FloatingOrb,
}

/// Selectable Design B screen inside Studio's live preview pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PreviewScreen {
    Install,
    Options,
    Manage,
    Backup,
    Update,
    Diff,
}

/// Studio outer chrome color theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioTheme {
    Dark,
    Light,
}

impl StudioTheme {
    /// Mode string passed into [`tinpack_ui::theme::Palette::build`].
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Dark => "dark",
            Self::Light => "light",
        }
    }

    /// Flip between dark and light Studio chrome.
    #[must_use]
    pub const fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }

    /// Parse `--theme <dark|light|system>` into a concrete Studio theme.
    #[must_use]
    pub fn from_flag(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "light" => Self::Light,
            _ => Self::Dark,
        }
    }
}

/// Transient status toast shown inside Studio.
#[derive(Debug, Clone)]
pub struct StudioToast {
    pub message: String,
    pub is_error: bool,
    pub expires_at: Instant,
}

/// Complete mutable state of the TinPack Studio desktop app.
pub struct StudioState {
    pub manifest: TinPackManifest,
    pub manifest_path: Option<PathBuf>,
    pub tab: StudioTab,
    pub locale: Locale,
    pub theme: StudioTheme,
    pub preview_mode: PreviewMode,
    pub preview_screen: PreviewScreen,
    pub stub_path: String,
    pub updater_path: String,
    pub output_exe_path: String,
    pub zstd_level: i32,
    pub sign_cmd: String,
    pub build_running: bool,
    pub build_progress: u8,
    pub build_logs: Vec<String>,
    pub validation_errors: Vec<String>,
    pub toml_preview: String,
    pub dirty: bool,
    pub toast: Option<StudioToast>,
    pub smoke_exit_ms: Option<u64>,
    pub started_at: Instant,
}

impl StudioState {
    /// Construct initial Studio state seeded with a rich demo manifest.
    #[must_use]
    pub fn new(theme: StudioTheme, locale: Locale, smoke_exit_ms: Option<u64>) -> Self {
        let mut manifest = default_studio_manifest();
        manifest.i18n.default_locale = match locale {
            Locale::Ko => "ko",
            Locale::En => "en",
        }
        .to_owned();
        let validation_errors = validate_manifest_errors(&manifest);
        let toml_preview = build_manifest_toml(&manifest).unwrap_or_default();

        let default_stub = guess_existing_path(&[
            "target/release/tinpack-stub.exe",
            "target/debug/tinpack-stub.exe",
        ]);
        let default_updater = guess_existing_path(&[
            "target/release/tinpack-updater.exe",
            "target/debug/tinpack-updater.exe",
        ]);

        Self {
            manifest,
            manifest_path: None,
            tab: StudioTab::Branding,
            locale,
            theme,
            preview_mode: PreviewMode::FreshInstall,
            preview_screen: PreviewScreen::Install,
            stub_path: default_stub,
            updater_path: default_updater,
            output_exe_path: "dist/Setup.exe".to_owned(),
            zstd_level: 6,
            sign_cmd: String::new(),
            build_running: false,
            build_progress: 0,
            build_logs: Vec::new(),
            validation_errors,
            toml_preview,
            dirty: false,
            toast: None,
            smoke_exit_ms,
            started_at: Instant::now(),
        }
    }

    /// Recompute validation errors, cached TOML preview, and keep `preview_screen` valid.
    pub fn refresh_derived(&mut self) {
        self.validation_errors = validate_manifest_errors(&self.manifest);
        self.toml_preview = match build_manifest_toml(&self.manifest) {
            Ok(text) => text,
            Err(err) => format!("# TOML serialization error: {err}"),
        };
        let screens = available_preview_screens(&self.manifest, self.preview_mode);
        if !screens.is_empty() && !screens.contains(&self.preview_screen) {
            self.preview_screen = screens[0];
        }
    }

    /// Return `true` when the manifest passes all Studio validation checks.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.validation_errors.is_empty()
    }

    /// Push a short-lived toast notification.
    pub fn push_toast(&mut self, message: impl Into<String>, is_error: bool) {
        self.toast = Some(StudioToast {
            message: message.into(),
            is_error,
            expires_at: Instant::now() + Duration::from_secs(4),
        });
    }

    /// Append a new default `[[components]]` entry.
    pub fn add_component(&mut self) {
        let idx = self.manifest.components.len() + 1;
        self.manifest.components.push(ComponentDef {
            id: format!("component_{idx}"),
            name_ko: format!("추가 구성 {idx}"),
            name_en: format!("Extra Component {idx}"),
            description_ko: String::new(),
            description_en: String::new(),
            source: format!("dist/extra_{idx}"),
            required: false,
            default_selected: true,
            requires_elevation: false,
        });
        self.dirty = true;
    }

    /// Append a new default `[[config_updates]]` entry.
    pub fn add_config_update(&mut self) {
        let idx = self.manifest.config_updates.len() + 1;
        self.manifest.config_updates.push(ConfigUpdateDef {
            id: format!("cfg_{idx}"),
            path: "config/appsettings.json".to_owned(),
            format: "json".to_owned(),
            strategy: "deep_merge".to_owned(),
            source: "config/defaults.json".to_owned(),
            rename_keys: Default::default(),
            remove_keys: Vec::new(),
            component: first_component_id(&self.manifest),
        });
        self.dirty = true;
    }

    /// Append a new default `[[db_migrations]]` entry.
    pub fn add_db_migration(&mut self) {
        let idx = self.manifest.db_migrations.len() + 1;
        self.manifest.db_migrations.push(DbMigrationDef {
            id: format!("db_{idx}"),
            engine: "sqlite".to_owned(),
            db_path: "${install_dir}\\data\\app.db".to_owned(),
            migrations_dir: "migrations/db".to_owned(),
            backup_before_migrate: true,
            connection_env: String::new(),
            runner_program: String::new(),
            pre_dump_cmd: String::new(),
            rollback_cmd: String::new(),
            component: first_component_id(&self.manifest),
        });
        self.dirty = true;
    }

    /// Synchronize a toast color from the active Studio palette.
    #[must_use]
    pub fn toast_color(is_error: bool) -> Color32 {
        if is_error {
            Color32::from_rgb(239, 68, 68)
        } else {
            Color32::from_rgb(16, 185, 129)
        }
    }
}

/// Starter manifest loaded on launch and when clicking `New`.
#[must_use]
pub fn default_studio_manifest() -> TinPackManifest {
    let mut m = demo_manifest();
    m.update.feed_url = "https://updates.example.com/myproduct/feed.json".to_owned();
    m.update.channel = "stable".to_owned();
    m.update.install_updater_sidecar = true;
    m
}

/// Serialize a [`TinPackManifest`] into pretty, human-readable TOML.
///
/// Strips empty array fields (`templates = []`, `hooks = []`, etc.) so `[app]` leads cleanly
/// at the top and the preview reads like a hand-authored `tinpack.toml`.
pub fn build_manifest_toml(manifest: &TinPackManifest) -> Result<String, String> {
    let mut value = toml::Value::try_from(manifest).map_err(|e| e.to_string())?;
    if let toml::Value::Table(ref mut table) = value {
        table.retain(|_, v| !matches!(v, toml::Value::Array(arr) if arr.is_empty()));
    }
    toml::to_string_pretty(&value).map_err(|e| e.to_string())
}

/// Validate a manifest and return every detected error message (empty when valid).
#[must_use]
pub fn validate_manifest_errors(manifest: &TinPackManifest) -> Vec<String> {
    let mut errors = Vec::new();
    if manifest.app.id.trim().is_empty() {
        errors.push("app.id must not be empty".to_owned());
    }
    if manifest.app.name.trim().is_empty() {
        errors.push("app.name must not be empty".to_owned());
    }
    if !is_valid_semver(&manifest.app.version) {
        errors.push(format!(
            "app.version '{}' is not valid SemVer (expected e.g. 1.2.3)",
            manifest.app.version
        ));
    }
    let hex = manifest
        .branding
        .accent_color
        .trim()
        .trim_start_matches('#');
    if hex.len() != 6 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        errors.push(format!(
            "branding.accent_color '{}' must be #RRGGBB hex",
            manifest.branding.accent_color
        ));
    }
    if manifest.components.is_empty() {
        errors.push("at least one [[components]] entry is required".to_owned());
    }
    let mut seen_ids = BTreeSet::new();
    for (idx, comp) in manifest.components.iter().enumerate() {
        if comp.id.trim().is_empty() {
            errors.push(format!("components[{idx}].id must not be empty"));
        } else if !seen_ids.insert(comp.id.as_str()) {
            errors.push(format!("duplicate component id '{}'", comp.id));
        }
        if comp.source.trim().is_empty() {
            errors.push(format!("component '{}' source must not be empty", comp.id));
        }
    }
    errors
}

/// Return the adaptive preview screen buttons visible for the current manifest and mode.
#[must_use]
pub fn available_preview_screens(
    manifest: &TinPackManifest,
    mode: PreviewMode,
) -> Vec<PreviewScreen> {
    let flags = AdaptiveFlags::from_manifest(manifest);
    match mode {
        PreviewMode::FreshInstall => {
            let mut list = vec![PreviewScreen::Install];
            if flags.has_options() {
                list.push(PreviewScreen::Options);
            }
            list
        }
        PreviewMode::Installed => {
            let mut list = vec![PreviewScreen::Manage];
            if flags.has_options() {
                list.push(PreviewScreen::Options);
            }
            if flags.show_backup {
                list.push(PreviewScreen::Backup);
            }
            if flags.show_update {
                list.push(PreviewScreen::Update);
            }
            list.push(PreviewScreen::Diff);
            list
        }
        PreviewMode::FloatingOrb => Vec::new(),
    }
}

/// Synchronize the live embedded Design B `UiState` with current Studio manifest and mode selections.
pub fn sync_preview_state(studio: &StudioState, ui_state: &mut UiState) {
    ui_state.manifest = studio.manifest.clone();
    ui_state.flags = AdaptiveFlags::from_manifest(&studio.manifest);
    ui_state.accent = parse_hex_color(&studio.manifest.branding.accent_color);
    ui_state.embedded_preview = true;
    ui_state.floating_mode = false;
    ui_state.demo_mode = true;
    ui_state.max_snapshots = studio.manifest.backup.max_snapshots;
    ui_state.backup_db = ui_state.flags.show_backup && studio.manifest.backup.include_db;
    ui_state.backup_before_uninstall =
        ui_state.flags.show_backup && studio.manifest.backup.auto_before_uninstall;
    ui_state.eula_accepted = !ui_state.flags.show_eula;
    ui_state.log_modal_open = false;
    ui_state.eula_modal_open = false;
    ui_state.toast = None;

    match studio.preview_mode {
        PreviewMode::FreshInstall => {
            ui_state.existing_receipt = None;
            ui_state.auto_backup = false;
            ui_state.diff_modal = None;
            ui_state.current_diff = None;
            ui_state.snapshots.clear();
            ui_state.expanded = true;
            ui_state.view = match studio.preview_screen {
                PreviewScreen::Options => View::Options,
                _ => View::Install,
            };
        }
        PreviewMode::Installed => {
            ui_state.existing_receipt = Some(demo_installed_receipt(&studio.manifest));
            ui_state.auto_backup =
                ui_state.flags.show_backup && studio.manifest.backup.auto_before_upgrade;
            ui_state.expanded = true;
            match studio.preview_screen {
                PreviewScreen::Options => {
                    ui_state.diff_modal = None;
                    ui_state.view = View::Options;
                }
                PreviewScreen::Backup => {
                    ui_state.diff_modal = None;
                    if ui_state.snapshots.is_empty() {
                        ui_state.seed_demo_snapshots();
                    }
                    ui_state.view = View::Backup;
                }
                PreviewScreen::Update => {
                    ui_state.diff_modal = None;
                    ui_state.view = View::Update;
                }
                PreviewScreen::Diff => {
                    let target_ver = bump_minor_preview(&studio.manifest.app.version);
                    ui_state.current_diff = Some(demo_change_preview(&target_ver));
                    let desired_tab = if ui_state.flags.show_config {
                        DiffTab::Config
                    } else if ui_state.flags.show_db {
                        DiffTab::Db
                    } else {
                        DiffTab::Summary
                    };
                    if ui_state.diff_modal.is_none() {
                        ui_state.diff_modal = Some(DiffModalState {
                            context: DiffContext::Install,
                            tab: desired_tab,
                        });
                    }
                    ui_state.view = View::Update;
                }
                _ => {
                    ui_state.diff_modal = None;
                    ui_state.view = View::Maintenance;
                }
            }
        }
        PreviewMode::FloatingOrb => {
            ui_state.existing_receipt = None;
            ui_state.diff_modal = None;
            ui_state.current_diff = None;
            ui_state.run_kind = RunKind::Install;
            ui_state.progress_pct = 64;
            ui_state.view = View::Running;
            ui_state.expanded = false;
        }
    }
}

fn first_component_id(manifest: &TinPackManifest) -> String {
    manifest
        .components
        .first()
        .map_or_else(|| "core".to_owned(), |c| c.id.clone())
}

fn is_valid_semver(version: &str) -> bool {
    let v = version.trim();
    if v.is_empty() {
        return false;
    }
    let without_build = v.split('+').next().unwrap_or(v);
    let (core, pre) = match without_build.split_once('-') {
        Some((c, p)) => {
            if p.is_empty()
                || !p.split('.').all(|seg| {
                    !seg.is_empty()
                        && seg
                            .chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || ch == '-')
                })
            {
                return false;
            }
            (c, Some(p))
        }
        None => (without_build, None),
    };
    let _has_pre = pre.is_some();
    let mut parts = core.split('.');
    let (Some(maj), Some(min), Some(pat), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    [maj, min, pat]
        .iter()
        .all(|p| !p.is_empty() && p.chars().all(|ch| ch.is_ascii_digit()))
}

fn bump_minor_preview(version: &str) -> String {
    let mut parts = version.split('.');
    if let (Some(maj), Some(min)) = (parts.next(), parts.next())
        && let Ok(m) = min.parse::<u64>()
    {
        return format!("{maj}.{}.0", m + 1);
    }
    "2.0.0".to_owned()
}

fn guess_existing_path(candidates: &[&str]) -> String {
    for c in candidates {
        if PathBuf::from(c).is_file() {
            return (*c).to_owned();
        }
    }
    candidates.first().copied().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use tinpack_ui::UiLaunchConfig;

    #[test]
    fn manifest_toml_roundtrip_preserves_fields() {
        let mut orig = default_studio_manifest();
        orig.app.id = "com.acme.widget".to_owned();
        orig.app.name = "Acme Widget".to_owned();
        orig.app.version = "2.3.1".to_owned();
        orig.branding.accent_color = "#0D9488".to_owned();
        orig.update.public_key_ed25519 = "AAAA".to_owned();

        let toml_text = build_manifest_toml(&orig);
        assert!(toml_text.is_ok(), "serialize failed: {toml_text:?}");
        if let Ok(text) = toml_text {
            assert!(text.starts_with("[app]"), "expected [app] at top:\n{text}");
            assert!(
                !text.contains("templates = []"),
                "empty array leaked:\n{text}"
            );
            let parsed = TinPackManifest::from_toml_str(&text);
            assert!(parsed.is_ok(), "parse failed: {parsed:?}");
            if let Ok(p) = parsed {
                assert_eq!(p.app.id, "com.acme.widget");
                assert_eq!(p.app.name, "Acme Widget");
                assert_eq!(p.app.version, "2.3.1");
                assert_eq!(p.branding.accent_color, "#0D9488");
                assert_eq!(p.update.public_key_ed25519, "AAAA");
                assert!(p.backup.enabled);
                assert!(p.update.enabled);
            }
        }
    }

    #[test]
    fn validation_reports_empty_id_name_and_bad_semver() {
        let mut m = default_studio_manifest();
        m.app.id = "   ".to_owned();
        m.app.name = String::new();
        m.app.version = "1.2".to_owned();
        m.branding.accent_color = "blue".to_owned();
        m.components.clear();

        let errs = validate_manifest_errors(&m);
        assert!(errs.iter().any(|e| e.contains("app.id")));
        assert!(errs.iter().any(|e| e.contains("app.name")));
        assert!(errs.iter().any(|e| e.contains("app.version")));
        assert!(errs.iter().any(|e| e.contains("accent_color")));
        assert!(errs.iter().any(|e| e.contains("components")));
        assert!(!is_valid_semver("not-a-ver"));
        assert!(is_valid_semver("1.0.0"));
        assert!(is_valid_semver("1.2.3-rc.1+build.9"));
    }

    #[test]
    fn adaptive_preview_sync_reflects_backup_and_update_flags() {
        let mut studio = StudioState::new(StudioTheme::Dark, Locale::En, None);
        studio.manifest.backup.enabled = false;
        studio.manifest.update.enabled = false;
        studio.preview_mode = PreviewMode::Installed;
        studio.preview_screen = PreviewScreen::Update;
        studio.refresh_derived();

        let screens = available_preview_screens(&studio.manifest, PreviewMode::Installed);
        assert!(!screens.contains(&PreviewScreen::Backup));
        assert!(!screens.contains(&PreviewScreen::Update));
        assert!(screens.contains(&PreviewScreen::Manage));
        assert_eq!(studio.preview_screen, PreviewScreen::Manage);

        let mut ui_state = UiState::from_config(UiLaunchConfig {
            exe_path: PathBuf::from("Setup.exe"),
            manifest: studio.manifest.clone(),
            existing_receipt: None,
            initial_dir: None,
            initial_scope: None,
            initial_backup_dir: None,
            force_warp: true,
            demo_mode: true,
            smoke_exit_ms: None,
            capture_dir: None,
            brand_logo_bytes: None,
        });

        studio.manifest.backup.enabled = true;
        studio.manifest.update.enabled = true;
        studio.preview_screen = PreviewScreen::Backup;
        studio.refresh_derived();
        sync_preview_state(&studio, &mut ui_state);

        assert!(ui_state.embedded_preview);
        assert!(!ui_state.floating_mode);
        assert!(ui_state.flags.show_backup);
        assert!(ui_state.flags.show_update);
        assert_eq!(ui_state.view, View::Backup);
        assert!(!ui_state.snapshots.is_empty());
    }
}
