//! Declarative `tinpack.toml` manifest model, validation, JSON Schema generation, and interpolation.

use std::collections::BTreeMap;

#[cfg(feature = "schema")]
use schemars::{JsonSchema, schema_for};
use serde::{Deserialize, Serialize};

use crate::error::{Result, TinPackError};

/// Root manifest parsed from `tinpack.toml` or embedded `manifest.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TinPackManifest {
    pub app: AppSection,
    #[serde(default)]
    pub install: InstallSection,
    #[serde(default)]
    pub ui: UiSection,
    #[serde(default)]
    pub branding: BrandingSection,
    #[serde(default)]
    pub i18n: I18nSection,
    #[serde(default)]
    pub components: Vec<ComponentDef>,
    #[serde(default)]
    pub wizard: WizardSection,
    #[serde(default)]
    pub templates: Vec<TemplateDef>,
    #[serde(default)]
    pub config_updates: Vec<ConfigUpdateDef>,
    #[serde(default)]
    pub db_migrations: Vec<DbMigrationDef>,
    #[serde(default)]
    pub prerequisites: Vec<PrerequisiteDef>,
    #[serde(default)]
    pub autostart: Vec<AutostartDef>,
    #[serde(default)]
    pub services: Vec<ServiceDef>,
    #[serde(default)]
    pub firewall: Vec<FirewallRuleDef>,
    #[serde(default)]
    pub shortcuts: Vec<ShortcutDef>,
    #[serde(default)]
    pub registry: Vec<RegistryEntryDef>,
    #[serde(default)]
    pub env: Vec<EnvVarDef>,
    #[serde(default)]
    pub associations: Vec<AssociationDef>,
    #[serde(default)]
    pub hooks: Vec<HookDef>,
    #[serde(default)]
    pub backup: BackupSection,
    #[serde(default)]
    pub signing: SigningSection,
    #[serde(default)]
    pub update: UpdateSection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct AppSection {
    pub id: String,
    pub name: String,
    pub version: String,
    #[serde(default)]
    pub publisher: String,
    #[serde(default)]
    pub description_ko: String,
    #[serde(default)]
    pub description_en: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub support_url: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum InstallScopeMode {
    PerUser,
    PerMachine,
    #[default]
    Selectable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum InstallScope {
    #[default]
    PerUser,
    PerMachine,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
pub struct InstallSection {
    pub scope: InstallScopeMode,
    pub default_scope: InstallScope,
    pub default_dir_per_machine: String,
    pub default_dir_per_user: String,
    pub launch_exe: String,
    pub launch_args: Vec<String>,
    pub allow_downgrade: bool,
    pub launch_elevated: bool,
    pub min_os_build: u32,
    pub required_space_mb: u64,
    pub license_ko: String,
    pub license_en: String,
    pub single_instance_mutex: String,
    pub arp_icon: String,
}

impl Default for InstallSection {
    fn default() -> Self {
        Self {
            scope: InstallScopeMode::Selectable,
            default_scope: InstallScope::PerUser,
            default_dir_per_machine: "${scope_program_files}\\${app_name}".to_owned(),
            default_dir_per_user: "${scope_local_app_data}\\${app_name}".to_owned(),
            launch_exe: String::new(),
            launch_args: Vec::new(),
            allow_downgrade: false,
            launch_elevated: false,
            min_os_build: 19041,
            required_space_mb: 0,
            license_ko: String::new(),
            license_en: String::new(),
            single_instance_mutex: String::new(),
            arp_icon: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum UiMode {
    #[default]
    FloatingPod,
    Window,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
pub struct UiSection {
    pub mode: UiMode,
    pub style: String,
    pub always_on_top: bool,
    pub expand_trigger: String,
    pub keep_open_on_input: bool,
    pub auto_collapse_on_run: bool,
    pub edge_snap_px: u32,
    pub default_corner: String,
}

impl Default for UiSection {
    fn default() -> Self {
        Self {
            mode: UiMode::FloatingPod,
            style: "aura_orb".to_owned(),
            always_on_top: true,
            expand_trigger: "click".to_owned(),
            keep_open_on_input: true,
            auto_collapse_on_run: true,
            edge_snap_px: 18,
            default_corner: "top_right".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
pub struct BrandingSection {
    pub accent_color: String,
    pub theme: String,
    #[serde(default)]
    pub icon: String,
    pub logo: String,
    pub banner: String,
}

impl Default for BrandingSection {
    fn default() -> Self {
        Self {
            accent_color: "#2563EB".to_owned(),
            theme: "system".to_owned(),
            icon: String::new(),
            logo: String::new(),
            banner: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
pub struct I18nSection {
    pub default_locale: String,
    pub supported: Vec<String>,
}

impl Default for I18nSection {
    fn default() -> Self {
        Self {
            default_locale: "auto".to_owned(),
            supported: vec!["ko".to_owned(), "en".to_owned()],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ComponentDef {
    pub id: String,
    #[serde(default)]
    pub name_ko: String,
    #[serde(default)]
    pub name_en: String,
    #[serde(default)]
    pub description_ko: String,
    #[serde(default)]
    pub description_en: String,
    pub source: String,
    #[serde(default = "default_true")]
    pub required: bool,
    #[serde(default = "default_true")]
    pub default_selected: bool,
    #[serde(default)]
    pub requires_elevation: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct WizardSection {
    #[serde(default)]
    pub fields: Vec<WizardFieldDef>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct WizardFieldDef {
    pub id: String,
    pub kind: String,
    #[serde(default)]
    pub label_ko: String,
    #[serde(default)]
    pub label_en: String,
    #[serde(default)]
    pub default: String,
    #[serde(default)]
    pub validation_regex: String,
    #[serde(default)]
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct TemplateDef {
    pub source: String,
    pub target: String,
    #[serde(default = "default_core_component")]
    pub component: String,
    #[serde(default = "default_true")]
    pub preserve_if_modified: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ConfigUpdateDef {
    pub id: String,
    pub path: String,
    pub format: String,
    #[serde(default = "default_deep_merge")]
    pub strategy: String,
    pub source: String,
    #[serde(default)]
    pub rename_keys: BTreeMap<String, String>,
    #[serde(default)]
    pub remove_keys: Vec<String>,
    #[serde(default = "default_core_component")]
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct DbMigrationDef {
    pub id: String,
    pub engine: String,
    #[serde(default)]
    pub db_path: String,
    #[serde(default)]
    pub migrations_dir: String,
    #[serde(default = "default_true")]
    pub backup_before_migrate: bool,
    #[serde(default)]
    pub connection_env: String,
    #[serde(default)]
    pub runner_program: String,
    #[serde(default)]
    pub pre_dump_cmd: String,
    #[serde(default)]
    pub rollback_cmd: String,
    #[serde(default = "default_core_component")]
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct CheckRegistryDef {
    #[serde(default = "default_hklm")]
    pub hive: String,
    pub path: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub min_dword: Option<u32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct CheckDotnetDef {
    pub runtime: String,
    pub min_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct CheckFileVersionDef {
    pub path: String,
    pub min_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct CheckCmdDef {
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub expect_exit: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct PrerequisiteDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub check_registry: Option<CheckRegistryDef>,
    #[serde(default)]
    pub check_dotnet: Option<CheckDotnetDef>,
    #[serde(default)]
    pub check_file_version: Option<CheckFileVersionDef>,
    #[serde(default)]
    pub check_cmd: Option<CheckCmdDef>,
    #[serde(default)]
    pub bundled_file: String,
    #[serde(default)]
    pub download_url: String,
    #[serde(default)]
    pub sha256: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub reboot_codes: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct AutostartDef {
    pub id: String,
    pub name: String,
    pub target: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_auto")]
    pub scope: String,
    #[serde(default = "default_core_component")]
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ServiceDef {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub display_name: String,
    pub binary: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_auto_delayed")]
    pub start_type: String,
    #[serde(default = "default_core_component")]
    pub component: String,
    #[serde(default = "default_stop_timeout")]
    pub stop_timeout_sec: u32,
    #[serde(default = "default_true")]
    pub restart_on_failure: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct FirewallRuleDef {
    pub id: String,
    pub name: String,
    #[serde(default = "default_inbound")]
    pub direction: String,
    #[serde(default = "default_tcp")]
    pub protocol: String,
    pub port: String,
    #[serde(default)]
    pub program: String,
    #[serde(default)]
    pub profiles: Vec<String>,
    #[serde(default = "default_core_component")]
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct ShortcutDef {
    pub location: String,
    pub name: String,
    pub target: String,
    #[serde(default)]
    pub working_dir: String,
    #[serde(default)]
    pub icon: String,
    #[serde(default = "default_core_component")]
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct RegistryEntryDef {
    #[serde(default = "default_auto")]
    pub hive: String,
    pub path: String,
    pub name: String,
    #[serde(default = "default_reg_sz")]
    pub value_type: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct EnvVarDef {
    #[serde(default = "default_auto")]
    pub scope: String,
    pub name: String,
    #[serde(default = "default_append_path")]
    pub mode: String,
    pub value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct AssociationDef {
    pub kind: String,
    pub pattern: String,
    pub prog_id: String,
    #[serde(default)]
    pub description: String,
    pub open_command: String,
    #[serde(default = "default_core_component")]
    pub component: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
pub struct HookDef {
    pub phase: String,
    pub program: String,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default = "default_hook_timeout")]
    pub timeout_sec: u32,
    #[serde(default = "default_true")]
    pub fail_on_nonzero: bool,
    #[serde(default = "default_expected_exit")]
    pub expected_exit_codes: Vec<i32>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
pub struct BackupSection {
    pub enabled: bool,
    pub auto_before_upgrade: bool,
    pub auto_before_uninstall: bool,
    pub store_dir: String,
    pub allow_ui_store_dir_edit: bool,
    pub max_snapshots: usize,
    pub allow_ui_retention_edit: bool,
    pub include_paths: Vec<String>,
    pub exclude_globs: Vec<String>,
    pub include_registry: bool,
    pub include_service_config: bool,
    pub include_db: bool,
    pub db_backup_mode: String,
    pub backup_before_restore: bool,
    pub compression_level: i32,
}

impl Default for BackupSection {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_before_upgrade: true,
            auto_before_uninstall: true,
            store_dir: "${scope_program_data}\\${app_id}\\backups".to_owned(),
            allow_ui_store_dir_edit: true,
            max_snapshots: 5,
            allow_ui_retention_edit: true,
            include_paths: Vec::new(),
            exclude_globs: vec!["*.tmp".to_owned(), "logs/**".to_owned()],
            include_registry: true,
            include_service_config: true,
            include_db: true,
            db_backup_mode: "sqlite_safe".to_owned(),
            backup_before_restore: true,
            compression_level: 6,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
pub struct SigningSection {
    pub command_env: String,
}

impl Default for SigningSection {
    fn default() -> Self {
        Self {
            command_env: "TINPACK_SIGN_CMD".to_owned(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[cfg_attr(feature = "schema", derive(JsonSchema))]
#[serde(default)]
pub struct UpdateSection {
    pub enabled: bool,
    pub feed_url: String,
    pub channel: String,
    pub public_key_ed25519: String,
    pub install_updater_sidecar: bool,
}

/// Values available for `${token}` interpolation inside manifest fields.
#[derive(Debug, Clone, Default)]
pub struct InterpolationContext {
    pub install_dir: String,
    pub app_id: String,
    pub app_name: String,
    pub app_version: String,
    pub scope_program_files: String,
    pub scope_program_data: String,
    pub scope_local_app_data: String,
    pub fields: BTreeMap<String, String>,
}

impl TinPackManifest {
    /// Parse a `tinpack.toml` document and validate required fields.
    pub fn from_toml_str(src: &str) -> Result<Self> {
        let manifest: Self =
            toml::from_str(src).map_err(|e| TinPackError::ManifestParse(e.to_string()))?;
        manifest.validate()?;
        Ok(manifest)
    }

    /// Validate semantic invariants across the manifest.
    pub fn validate(&self) -> Result<()> {
        if self.app.id.trim().is_empty() {
            return Err(TinPackError::ManifestInvalid(
                "app.id must not be empty".to_owned(),
            ));
        }
        if self.app.name.trim().is_empty() {
            return Err(TinPackError::ManifestInvalid(
                "app.name must not be empty".to_owned(),
            ));
        }
        semver::Version::parse(&self.app.version)
            .map_err(|e| TinPackError::InvalidVersion(self.app.version.clone(), e.to_string()))?;
        if self.components.is_empty() {
            return Err(TinPackError::ManifestInvalid(
                "at least one [[components]] entry is required".to_owned(),
            ));
        }
        let mut seen = std::collections::BTreeSet::new();
        for comp in &self.components {
            if comp.id.trim().is_empty() {
                return Err(TinPackError::ManifestInvalid(
                    "component id must not be empty".to_owned(),
                ));
            }
            if !seen.insert(comp.id.as_str()) {
                return Err(TinPackError::ManifestInvalid(format!(
                    "duplicate component id '{}'",
                    comp.id
                )));
            }
            if comp.source.trim().is_empty() {
                return Err(TinPackError::ManifestInvalid(format!(
                    "component '{}' source must not be empty",
                    comp.id
                )));
            }
        }
        Ok(())
    }

    /// Emit the pretty-printed JSON Schema for `tinpack.toml`.
    #[cfg(feature = "schema")]
    pub fn json_schema_pretty() -> Result<String> {
        let schema = schema_for!(Self);
        serde_json::to_string_pretty(&schema).map_err(TinPackError::from)
    }

    /// Return the default component IDs selected when `--components` is not supplied.
    #[must_use]
    pub fn default_selected_components(&self) -> Vec<String> {
        self.components
            .iter()
            .filter(|c| c.required || c.default_selected)
            .map(|c| c.id.clone())
            .collect()
    }
}

/// Replace `${token}` placeholders using `ctx`. Unknown tokens are left untouched.
#[must_use]
pub fn interpolate(template: &str, ctx: &InterpolationContext) -> String {
    let mut out = template
        .replace("${install_dir}", &ctx.install_dir)
        .replace("${app_id}", &ctx.app_id)
        .replace("${app_name}", &ctx.app_name)
        .replace("${app_version}", &ctx.app_version)
        .replace("${scope_program_files}", &ctx.scope_program_files)
        .replace("${scope_program_data}", &ctx.scope_program_data)
        .replace("${scope_local_app_data}", &ctx.scope_local_app_data);
    for (key, value) in &ctx.fields {
        let token = format!("${{field.{key}}}");
        out = out.replace(&token, value);
    }
    out
}

fn default_true() -> bool {
    true
}
fn default_core_component() -> String {
    "core".to_owned()
}
fn default_deep_merge() -> String {
    "deep_merge".to_owned()
}
fn default_auto_delayed() -> String {
    "auto_delayed".to_owned()
}
fn default_stop_timeout() -> u32 {
    30
}
fn default_inbound() -> String {
    "inbound".to_owned()
}
fn default_tcp() -> String {
    "tcp".to_owned()
}
fn default_auto() -> String {
    "auto".to_owned()
}
fn default_hklm() -> String {
    "HKLM".to_owned()
}
fn default_reg_sz() -> String {
    "sz".to_owned()
}
fn default_append_path() -> String {
    "append_path".to_owned()
}
fn default_hook_timeout() -> u32 {
    120
}
fn default_expected_exit() -> Vec<i32> {
    vec![0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minimal_manifest_and_interpolates() {
        let toml = r#"
[app]
id = "com.example.demo"
name = "Demo App"
version = "1.2.3"

[[components]]
id = "core"
source = "dist/core"
"#;
        let m = TinPackManifest::from_toml_str(toml).unwrap();
        assert_eq!(m.app.id, "com.example.demo");
        assert_eq!(m.default_selected_components(), vec!["core"]);

        let mut ctx = InterpolationContext {
            install_dir: "C:\\Apps\\Demo".to_owned(),
            app_version: m.app.version.clone(),
            ..InterpolationContext::default()
        };
        ctx.fields.insert("http_port".to_owned(), "8080".to_owned());
        assert_eq!(
            interpolate(
                "${install_dir}\\svc.exe --port ${field.http_port} --v ${app_version}",
                &ctx
            ),
            "C:\\Apps\\Demo\\svc.exe --port 8080 --v 1.2.3"
        );
    }

    #[test]
    fn rejects_invalid_version_and_duplicate_component() {
        let bad_ver = r#"
[app]
id = "a"
name = "b"
version = "not-semver"

[[components]]
id = "core"
source = "dist"
"#;
        assert!(TinPackManifest::from_toml_str(bad_ver).is_err());

        let dup = r#"
[app]
id = "a"
name = "b"
version = "1.0.0"

[[components]]
id = "core"
source = "dist/a"

[[components]]
id = "core"
source = "dist/b"
"#;
        assert!(TinPackManifest::from_toml_str(dup).is_err());
    }

    #[cfg(feature = "schema")]
    #[test]
    fn generates_json_schema() {
        let schema = TinPackManifest::json_schema_pretty().unwrap();
        assert!(schema.contains("TinPackManifest"));
        assert!(schema.contains("components"));
        assert!(schema.contains("AutostartDef"));
        assert!(schema.contains("CheckRegistryDef"));
        assert!(schema.contains("CheckDotnetDef"));
        assert!(schema.contains("CheckFileVersionDef"));
        assert!(schema.contains("CheckCmdDef"));
        assert!(schema.contains("launch_exe"));
        assert!(schema.contains("min_os_build"));
        assert!(schema.contains("required_space_mb"));
        assert!(schema.contains("allow_ui_store_dir_edit"));
        assert!(schema.contains("db_backup_mode"));
    }

    #[test]
    fn parses_m2_manifest_fields_and_defaults() {
        let minimal = r#"
[app]
id = "com.example.min"
name = "Minimal"
version = "1.0.0"

[[components]]
id = "core"
source = "dist/core"
"#;
        let m_min = TinPackManifest::from_toml_str(minimal).unwrap();
        assert_eq!(m_min.install.launch_exe, "");
        assert!(m_min.install.launch_args.is_empty());
        assert_eq!(m_min.install.min_os_build, 19041);
        assert_eq!(m_min.install.required_space_mb, 0);
        assert!(m_min.backup.allow_ui_store_dir_edit);
        assert_eq!(m_min.backup.db_backup_mode, "sqlite_safe");
        assert!(m_min.autostart.is_empty());

        let full = r#"
[app]
id = "com.example.full"
name = "Full"
version = "2.0.0"

[install]
launch_exe = "Full.exe"
launch_args = ["--tray", "--lang", "ko"]
min_os_build = 22000
required_space_mb = 256

[backup]
enabled = true
allow_ui_store_dir_edit = false
db_backup_mode = "external_dump"

[[components]]
id = "core"
source = "dist/core"

[[prerequisites]]
id = "vc_redist"
name = "VC++ Redist"
check_registry = { hive = "HKLM", path = "SOFTWARE\\Microsoft\\VisualStudio\\14.0\\VC\\Runtimes\\x64", name = "Installed", min_dword = 1 }

[[prerequisites]]
id = "dotnet8"
name = ".NET 8 Desktop"
check_dotnet = { runtime = "Microsoft.WindowsDesktop.App", min_version = "8.0.0" }

[[prerequisites]]
id = "vc_dll"
name = "vcruntime140"
check_file_version = { path = "C:\\Windows\\System32\\vcruntime140.dll", min_version = "14.30" }

[[prerequisites]]
id = "custom_cmd"
name = "Custom Tool"
check_cmd = { program = "tool.exe", args = ["--version"], expect_exit = 0 }

[[autostart]]
id = "main_autostart"
name = "Full Suite"
target = "${install_dir}\\Full.exe"
args = ["--minimized"]
scope = "user"
component = "core"
"#;
        let m_full = TinPackManifest::from_toml_str(full).unwrap();
        assert_eq!(m_full.install.launch_exe, "Full.exe");
        assert_eq!(m_full.install.launch_args, vec!["--tray", "--lang", "ko"]);
        assert_eq!(m_full.install.min_os_build, 22000);
        assert_eq!(m_full.install.required_space_mb, 256);
        assert!(!m_full.backup.allow_ui_store_dir_edit);
        assert_eq!(m_full.backup.db_backup_mode, "external_dump");

        assert_eq!(m_full.prerequisites.len(), 4);
        let reg = m_full.prerequisites[0].check_registry.as_ref().unwrap();
        assert_eq!(reg.hive, "HKLM");
        assert_eq!(reg.min_dword, Some(1));
        let dn = m_full.prerequisites[1].check_dotnet.as_ref().unwrap();
        assert_eq!(dn.runtime, "Microsoft.WindowsDesktop.App");
        assert_eq!(dn.min_version, "8.0.0");
        let fv = m_full.prerequisites[2].check_file_version.as_ref().unwrap();
        assert_eq!(fv.min_version, "14.30");
        let cmd = m_full.prerequisites[3].check_cmd.as_ref().unwrap();
        assert_eq!(cmd.program, "tool.exe");
        assert_eq!(cmd.args, vec!["--version"]);
        assert_eq!(cmd.expect_exit, 0);

        assert_eq!(m_full.autostart.len(), 1);
        assert_eq!(m_full.autostart[0].id, "main_autostart");
        assert_eq!(m_full.autostart[0].scope, "user");
        assert_eq!(m_full.autostart[0].args, vec!["--minimized"]);
    }
}
