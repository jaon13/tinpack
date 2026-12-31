//! Milestone 2 extended installer actions covering templates, prerequisites, services,
//! firewall rules, shortcuts, registry, environment variables, associations, autostart,
//! Add/Remove Programs registration, hooks, and signing helpers.

use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{Result, TinPackError};
use crate::journal::{Action, ActionOutcome, ExecutionContext};
use crate::manifest::{
    AssociationDef, AutostartDef, CheckCmdDef, CheckDotnetDef, CheckFileVersionDef,
    CheckRegistryDef, InstallScope, InterpolationContext, PrerequisiteDef, interpolate,
};
use crate::receipt::sha256_file;
use crate::win32::{
    RegHive, RegValue, ServiceConfig, ServiceState, add_firewall_rule, broadcast_env_change,
    create_shortcut_lnk, delete_service, install_or_update_service, query_service_state,
    reg_delete_tree, reg_delete_value, reg_read, reg_write, remove_firewall_rule, start_service,
    stop_service,
};

const RUN_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const UNINSTALL_BASE_SUBKEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// Resolve a manifest hive/scope selector string against the active [`InstallScope`].
#[must_use]
pub fn resolve_hive(scope_str: &str, install_scope: InstallScope) -> RegHive {
    match scope_str.trim().to_ascii_lowercase().as_str() {
        "hklm" | "machine" | "per_machine" => RegHive::Hklm,
        "hkcu" | "user" | "per_user" => RegHive::Hkcu,
        _ => match install_scope {
            InstallScope::PerMachine => RegHive::Hklm,
            InstallScope::PerUser => RegHive::Hkcu,
        },
    }
}

/// Execute an external code-signing command template against `target_file`.
///
/// Replaces `{file}` if present (avoiding duplicate surrounding quotes), or appends the
/// quoted path of `target_file` otherwise.
pub fn run_sign_command(sign_cmd_template: &str, target_file: &Path) -> Result<()> {
    let template = sign_cmd_template.trim();
    if template.is_empty() {
        return Err(TinPackError::Signing(
            "sign command template must not be empty".to_owned(),
        ));
    }
    if !target_file.exists() {
        return Err(TinPackError::Signing(format!(
            "target file to sign does not exist: {}",
            target_file.display()
        )));
    }

    let full_cmd = build_sign_command(template, target_file);
    let output = if cfg!(windows) {
        let mut cmd = Command::new("cmd");
        cmd.args(["/C", &full_cmd]);
        hide_console_window(&mut cmd);
        cmd.output()
    } else {
        Command::new("sh").args(["-c", &full_cmd]).output()
    }
    .map_err(|e| TinPackError::Signing(format!("failed to spawn sign command: {e}")))?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        let detail = if stderr.trim().is_empty() {
            stdout.trim()
        } else {
            stderr.trim()
        };
        return Err(TinPackError::Signing(format!(
            "sign command failed (exit {:?}): {detail}",
            output.status.code()
        )));
    }
    Ok(())
}

fn build_sign_command(template: &str, target_file: &Path) -> String {
    let file_str = target_file.to_string_lossy();
    let quoted = format!("\"{file_str}\"");
    if template.contains("\"{file}\"") {
        template.replace("\"{file}\"", &quoted)
    } else if template.contains("{file}") {
        template.replace("{file}", &quoted)
    } else {
        format!("{template} {quoted}")
    }
}

/// Renders a UTF-8 template file with `${token}` interpolation into `install_dir/<target_rel_path>`.
pub struct RenderTemplateAction {
    id: String,
    template_path: PathBuf,
    target_rel_path: String,
    preserve_if_modified: bool,
    ctx: InterpolationContext,
    backup_path: Option<PathBuf>,
    written_dest: Option<PathBuf>,
    created_new: bool,
}

impl RenderTemplateAction {
    #[must_use]
    pub fn new(
        template_path: PathBuf,
        target_rel_path: String,
        preserve_if_modified: bool,
        ctx: InterpolationContext,
    ) -> Self {
        Self {
            id: format!("template:{target_rel_path}"),
            template_path,
            target_rel_path,
            preserve_if_modified,
            ctx,
            backup_path: None,
            written_dest: None,
            created_new: false,
        }
    }
}

impl Action for RenderTemplateAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("render template {}", self.target_rel_path)
    }

    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        if !self.template_path.exists() {
            return Err(TinPackError::ActionFailed {
                action_id: self.id.clone(),
                message: format!("template file missing: {}", self.template_path.display()),
            });
        }
        Ok(())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let raw = fs::read_to_string(&self.template_path)
            .map_err(|e| TinPackError::io(&self.template_path, e))?;
        let rendered = interpolate(&raw, &self.ctx);
        let target = ctx.install_dir.join(&self.target_rel_path);

        let dest = if target.exists() {
            let existing = fs::read(&target).map_err(|e| TinPackError::io(&target, e))?;
            if existing == rendered.as_bytes() {
                ctx.logger.info(&format!(
                    "template {} already matches rendered output",
                    self.target_rel_path
                ));
                return Ok(ActionOutcome::default());
            }
            if self.preserve_if_modified {
                let sidecar = ctx
                    .install_dir
                    .join(format!("{}.new", self.target_rel_path));
                ctx.logger.info(&format!(
                    "preserving existing {}; writing rendered template to {}.new",
                    self.target_rel_path, self.target_rel_path
                ));
                sidecar
            } else {
                target
            }
        } else {
            target
        };

        if dest.exists() {
            let bak_key = format!("tpl_{}", dest.to_string_lossy());
            let bak = backup_slot(&ctx.backup_dir, &bak_key);
            copy_with_parents(&dest, &bak)?;
            self.backup_path = Some(bak);
            self.created_new = false;
        } else {
            self.created_new = true;
        }

        write_with_parents(&dest, rendered.as_bytes())?;
        self.written_dest = Some(dest);
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let Some(dest) = self.written_dest.take() else {
            return Ok(());
        };
        if let Some(bak) = self.backup_path.take() {
            copy_with_parents(&bak, &dest)?;
        } else if self.created_new && dest.exists() {
            fs::remove_file(&dest).map_err(|e| TinPackError::io(&dest, e))?;
        }
        self.created_new = false;
        Ok(())
    }
}

/// Checks a prerequisite detector and runs its bundled installer when unsatisfied.
pub struct PrerequisiteAction {
    id: String,
    def: PrerequisiteDef,
    bundled_path: Option<PathBuf>,
}

impl PrerequisiteAction {
    #[must_use]
    pub fn new(def: PrerequisiteDef, bundled_path: Option<PathBuf>) -> Self {
        Self {
            id: format!("prereq:{}", def.id),
            def,
            bundled_path,
        }
    }

    fn is_satisfied(&self, ctx: &ExecutionContext<'_>) -> Result<bool> {
        let mut any_rule = false;

        if let Some(check) = &self.def.check_registry {
            any_rule = true;
            if !check_registry_rule(check)? {
                return Ok(false);
            }
        }
        if let Some(check) = &self.def.check_dotnet {
            any_rule = true;
            if !check_dotnet_rule(check, ctx) {
                return Ok(false);
            }
        }
        if let Some(check) = &self.def.check_file_version {
            any_rule = true;
            if !check_file_version_rule(check, ctx) {
                return Ok(false);
            }
        }
        if let Some(check) = &self.def.check_cmd {
            any_rule = true;
            if !check_cmd_rule(check) {
                return Ok(false);
            }
        }

        Ok(any_rule)
    }
}

impl Action for PrerequisiteAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("prerequisite {}", self.def.name)
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        if self.is_satisfied(ctx)? {
            ctx.logger
                .info(&format!("prerequisite '{}' already satisfied", self.def.id));
            return Ok(ActionOutcome::default());
        }

        let installer =
            self.bundled_path
                .as_deref()
                .ok_or_else(|| TinPackError::PrerequisiteFailed {
                    id: self.def.id.clone(),
                    message: "prerequisite is missing and no bundled installer was provided"
                        .to_owned(),
                })?;
        if !installer.exists() {
            return Err(TinPackError::PrerequisiteFailed {
                id: self.def.id.clone(),
                message: format!("bundled installer not found: {}", installer.display()),
            });
        }

        let expected_sha = self.def.sha256.trim();
        if !expected_sha.is_empty() {
            let actual_sha = sha256_file(installer)?;
            if !actual_sha.eq_ignore_ascii_case(expected_sha) {
                return Err(TinPackError::IntegrityMismatch {
                    expected: expected_sha.to_owned(),
                    actual: actual_sha,
                });
            }
        }

        let status = Command::new(installer)
            .args(&self.def.args)
            .status()
            .map_err(|e| TinPackError::PrerequisiteFailed {
                id: self.def.id.clone(),
                message: format!("failed to launch bundled installer: {e}"),
            })?;
        let code = status.code().unwrap_or(-1);

        if self.def.reboot_codes.contains(&code) {
            ctx.logger.info(&format!(
                "prerequisite '{}' completed with reboot-required code {code}",
                self.def.id
            ));
            return Ok(ActionOutcome {
                reboot_required: true,
            });
        }
        if code != 0 {
            return Err(TinPackError::PrerequisiteFailed {
                id: self.def.id.clone(),
                message: format!("installer exited with code {code}"),
            });
        }
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        Ok(())
    }
}

fn check_registry_rule(check: &CheckRegistryDef) -> Result<bool> {
    let hive = resolve_hive(&check.hive, InstallScope::PerMachine);
    let Some(value) = reg_read(hive, &check.path, &check.name)? else {
        return Ok(false);
    };
    let Some(min_dword) = check.min_dword else {
        return Ok(true);
    };
    let satisfied = match value {
        RegValue::Dword(v) => v >= min_dword,
        RegValue::Sz(s) | RegValue::ExpandSz(s) => {
            s.trim().parse::<u32>().is_ok_and(|v| v >= min_dword)
        }
        RegValue::MultiSz(_) => false,
    };
    Ok(satisfied)
}

fn hide_console_window(cmd: &mut Command) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    #[cfg(not(windows))]
    {
        let _ = cmd;
    }
}

fn check_dotnet_rule(check: &CheckDotnetDef, ctx: &ExecutionContext<'_>) -> bool {
    let mut cmd = Command::new("dotnet");
    cmd.arg("--list-runtimes");
    hide_console_window(&mut cmd);
    let output = match cmd.output() {
        Ok(out) => out,
        Err(err) => {
            ctx.logger
                .warn(&format!("dotnet runtime detection skipped: {err}"));
            return false;
        }
    };
    if !output.status.success() {
        return false;
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    for line in stdout.lines() {
        let mut parts = line.split_whitespace();
        let (Some(runtime_name), Some(version)) = (parts.next(), parts.next()) else {
            continue;
        };
        if runtime_name.eq_ignore_ascii_case(&check.runtime)
            && version_at_least(version, &check.min_version)
        {
            return true;
        }
    }
    false
}

fn check_file_version_rule(check: &CheckFileVersionDef, ctx: &ExecutionContext<'_>) -> bool {
    let path = Path::new(&check.path);
    if !path.exists() {
        return false;
    }
    if check.min_version.trim().is_empty() {
        return true;
    }

    if cfg!(windows) {
        let mut cmd = Command::new("powershell");
        cmd.args([
            "-NoProfile",
            "-NonInteractive",
            "-Command",
            "(Get-Item -LiteralPath $env:TINPACK_CHECK_PATH).VersionInfo.FileVersion",
        ])
        .env("TINPACK_CHECK_PATH", path);
        hide_console_window(&mut cmd);
        let output = cmd.output();
        match output {
            Ok(out) if out.status.success() => {
                let ver_text = String::from_utf8_lossy(&out.stdout);
                let trimmed = ver_text.trim();
                if !trimmed.is_empty() {
                    return version_at_least(trimmed, &check.min_version);
                }
            }
            Ok(_) => {
                ctx.logger.warn(&format!(
                    "could not query file version for {}; falling back to existence check",
                    path.display()
                ));
            }
            Err(err) => {
                ctx.logger.warn(&format!(
                    "powershell unavailable for version check ({err}); falling back to existence check"
                ));
            }
        }
    }
    true
}

fn check_cmd_rule(check: &CheckCmdDef) -> bool {
    let mut cmd = Command::new(&check.program);
    cmd.args(&check.args);
    hide_console_window(&mut cmd);
    let Ok(output) = cmd.output() else {
        return false;
    };
    output.status.code() == Some(check.expect_exit)
}

fn version_at_least(found: &str, required: &str) -> bool {
    let found_clean = found.trim();
    let req_clean = required.trim();
    if let (Ok(fv), Ok(rv)) = (
        semver::Version::parse(found_clean),
        semver::Version::parse(req_clean),
    ) {
        return fv >= rv;
    }
    let Some(fp) = parse_numeric_version_parts(found_clean) else {
        return false;
    };
    let Some(rp) = parse_numeric_version_parts(req_clean) else {
        return false;
    };
    let len = fp.len().max(rp.len());
    for idx in 0..len {
        let a = fp.get(idx).copied().unwrap_or(0);
        let b = rp.get(idx).copied().unwrap_or(0);
        if a > b {
            return true;
        }
        if a < b {
            return false;
        }
    }
    true
}

fn parse_numeric_version_parts(raw: &str) -> Option<Vec<u64>> {
    let token: String = raw
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    if token.is_empty() {
        return None;
    }
    let mut parts = Vec::new();
    for seg in token.split('.').filter(|s| !s.is_empty()) {
        parts.push(seg.parse::<u64>().ok()?);
    }
    if parts.is_empty() { None } else { Some(parts) }
}

/// Stops an existing Windows service before files are replaced, restarting it on rollback.
pub struct StopServiceAction {
    id: String,
    name: String,
    timeout_sec: u32,
    was_running: bool,
}

impl StopServiceAction {
    #[must_use]
    pub fn new(name: String, timeout_sec: u32) -> Self {
        Self {
            id: format!("service-stop:{name}"),
            name,
            timeout_sec,
            was_running: false,
        }
    }
}

impl Action for StopServiceAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("stop service {}", self.name)
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let state = query_service_state(&self.name)?;
        if matches!(state, ServiceState::Running | ServiceState::Pending) {
            stop_service(&self.name, self.timeout_sec)?;
            self.was_running = true;
        }
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if self.was_running {
            start_service(&self.name)?;
            self.was_running = false;
        }
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let state = query_service_state(&self.name)?;
        if matches!(state, ServiceState::Running | ServiceState::Pending) {
            stop_service(&self.name, self.timeout_sec)?;
        }
        Ok(())
    }
}

/// Installs or updates a Windows service and optionally starts it.
pub struct ServiceAction {
    id: String,
    cfg: ServiceConfig,
    start_after: bool,
    installed_now: bool,
    was_running: bool,
}

impl ServiceAction {
    #[must_use]
    pub fn new(cfg: ServiceConfig, start_after: bool) -> Self {
        Self {
            id: format!("service:{}", cfg.name),
            cfg,
            start_after,
            installed_now: false,
            was_running: false,
        }
    }

    /// Convenience helper to construct a [`StopServiceAction`] for pre-replace shutdown.
    #[must_use]
    pub fn stop_only(name: String, timeout_sec: u32) -> StopServiceAction {
        StopServiceAction::new(name, timeout_sec)
    }
}

impl Action for ServiceAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("configure service {}", self.cfg.name)
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let prev = query_service_state(&self.cfg.name)?;
        self.installed_now = prev == ServiceState::NotInstalled;
        self.was_running = prev == ServiceState::Running;

        install_or_update_service(&self.cfg)?;
        if self.start_after
            && let Err(err) = start_service(&self.cfg.name)
        {
            if self.installed_now
                && let Err(del_err) = delete_service(&self.cfg.name)
            {
                return Err(TinPackError::ActionFailed {
                    action_id: self.id.clone(),
                    message: format!(
                        "failed to start service ({err}) and cleanup failed ({del_err})"
                    ),
                });
            }
            return Err(err);
        }
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if self.installed_now {
            if let Err(err) = stop_service(&self.cfg.name, self.cfg.stop_timeout_sec) {
                ctx.logger.warn(&format!(
                    "failed to stop newly installed service '{}' during rollback: {err}",
                    self.cfg.name
                ));
            }
            delete_service(&self.cfg.name)?;
            self.installed_now = false;
        } else if self.start_after && !self.was_running {
            stop_service(&self.cfg.name, self.cfg.stop_timeout_sec)?;
        }
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let state = query_service_state(&self.cfg.name)?;
        if state == ServiceState::NotInstalled {
            return Ok(());
        }
        if matches!(state, ServiceState::Running | ServiceState::Pending) {
            stop_service(&self.cfg.name, self.cfg.stop_timeout_sec)?;
        }
        delete_service(&self.cfg.name)?;
        Ok(())
    }
}

/// Registers a Windows Defender Firewall rule and removes it on rollback or uninstall.
pub struct FirewallAction {
    id: String,
    name: String,
    direction: String,
    protocol: String,
    port: String,
    program: String,
    profiles: Vec<String>,
    applied: bool,
}

impl FirewallAction {
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        id: String,
        name: String,
        direction: String,
        protocol: String,
        port: String,
        program: String,
        profiles: Vec<String>,
    ) -> Self {
        Self {
            id: format!("firewall:{id}"),
            name,
            direction,
            protocol,
            port,
            program,
            profiles,
            applied: false,
        }
    }
}

impl Action for FirewallAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("add firewall rule {}", self.name)
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        add_firewall_rule(
            &self.name,
            &self.direction,
            &self.protocol,
            &self.port,
            &self.program,
            &self.profiles,
        )?;
        self.applied = true;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if self.applied {
            remove_firewall_rule(&self.name)?;
            self.applied = false;
        }
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        remove_firewall_rule(&self.name)
    }
}

/// Creates a `.lnk` shortcut with backup/rollback and uninstall removal.
pub struct ShortcutAction {
    id: String,
    lnk_path: PathBuf,
    target: PathBuf,
    args: String,
    working_dir: PathBuf,
    icon: Option<PathBuf>,
    description: String,
    backup_path: Option<PathBuf>,
    created_new: bool,
}

impl ShortcutAction {
    #[must_use]
    pub fn new(
        lnk_path: PathBuf,
        target: PathBuf,
        args: String,
        working_dir: PathBuf,
        icon: Option<PathBuf>,
        description: String,
    ) -> Self {
        Self {
            id: format!("shortcut:{}", lnk_path.display()),
            lnk_path,
            target,
            args,
            working_dir,
            icon,
            description,
            backup_path: None,
            created_new: false,
        }
    }
}

impl Action for ShortcutAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("create shortcut {}", self.lnk_path.display())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        if self.lnk_path.exists() {
            let key = format!("lnk_{}", self.lnk_path.to_string_lossy());
            let bak = backup_slot(&ctx.backup_dir, &key);
            copy_with_parents(&self.lnk_path, &bak)?;
            self.backup_path = Some(bak);
            self.created_new = false;
        } else {
            self.created_new = true;
        }
        if let Some(parent) = self.lnk_path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
        }
        create_shortcut_lnk(
            &self.lnk_path,
            &self.target,
            &self.args,
            &self.working_dir,
            self.icon.as_deref(),
            &self.description,
        )?;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if let Some(bak) = self.backup_path.take() {
            copy_with_parents(&bak, &self.lnk_path)?;
        } else if self.created_new && self.lnk_path.exists() {
            fs::remove_file(&self.lnk_path).map_err(|e| TinPackError::io(&self.lnk_path, e))?;
        }
        self.created_new = false;
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if self.lnk_path.exists() {
            fs::remove_file(&self.lnk_path).map_err(|e| TinPackError::io(&self.lnk_path, e))?;
        }
        Ok(())
    }
}

/// Writes a Windows registry value, capturing its prior state for rollback and uninstall.
pub struct RegistryAction {
    id: String,
    hive: RegHive,
    path: String,
    name: String,
    value: RegValue,
    prev_value: Option<RegValue>,
    executed: bool,
}

impl RegistryAction {
    #[must_use]
    pub fn new(hive: RegHive, path: String, name: String, value: RegValue) -> Self {
        let hive_label = hive_name(hive);
        Self {
            id: format!("reg:{hive_label}\\{path}\\{name}"),
            hive,
            path,
            name,
            value,
            prev_value: None,
            executed: false,
        }
    }
}

impl Action for RegistryAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!(
            "set registry {}\\{} -> {}",
            hive_name(self.hive),
            self.path,
            self.name
        )
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        self.prev_value = reg_read(self.hive, &self.path, &self.name)?;
        reg_write(self.hive, &self.path, &self.name, &self.value)?;
        self.executed = true;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if !self.executed {
            return Ok(());
        }
        restore_or_delete_value(self.hive, &self.path, &self.name, self.prev_value.take())?;
        self.executed = false;
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        restore_or_delete_value(self.hive, &self.path, &self.name, self.prev_value.take())
    }
}

/// Sets or updates a semicolon-delimited environment variable in the registry.
pub struct EnvVarAction {
    id: String,
    hive: RegHive,
    env_subkey: String,
    name: String,
    mode: String,
    value: String,
    prev_value: Option<RegValue>,
    added_entry: Option<String>,
    executed: bool,
}

impl EnvVarAction {
    #[must_use]
    pub fn new(
        hive: RegHive,
        env_subkey: String,
        name: String,
        mode: String,
        value: String,
    ) -> Self {
        Self {
            id: format!("env:{}:{name}", hive_name(hive)),
            hive,
            env_subkey,
            name,
            mode,
            value,
            prev_value: None,
            added_entry: None,
            executed: false,
        }
    }

    fn use_expand_sz(&self, prev: Option<&RegValue>) -> bool {
        matches!(prev, Some(RegValue::ExpandSz(_)))
            || self.value.contains('%')
            || self.name.eq_ignore_ascii_case("PATH")
    }
}

impl Action for EnvVarAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("update env {} ({})", self.name, self.mode)
    }

    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        let mode = self.mode.trim().to_ascii_lowercase();
        if !matches!(mode.as_str(), "set" | "append_path" | "prepend_path") {
            return Err(TinPackError::ActionFailed {
                action_id: self.id.clone(),
                message: format!("unsupported env var mode '{}'", self.mode),
            });
        }
        Ok(())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let prev = reg_read(self.hive, &self.env_subkey, &self.name)?;
        let use_expand = self.use_expand_sz(prev.as_ref());
        let mode = self.mode.trim().to_ascii_lowercase();
        self.prev_value = prev.clone();

        let next_value = match mode.as_str() {
            "set" => {
                self.added_entry = Some(self.value.clone());
                wrap_env_value(self.value.clone(), use_expand)
            }
            "append_path" => {
                let current = prev.as_ref().map(reg_value_to_string).unwrap_or_default();
                if path_entries_contains(&current, &self.value) {
                    self.added_entry = None;
                    self.executed = true;
                    return Ok(ActionOutcome::default());
                }
                let updated = if current.trim().is_empty() {
                    self.value.clone()
                } else {
                    format!("{};{}", current.trim_end_matches(';'), self.value)
                };
                self.added_entry = Some(self.value.clone());
                wrap_env_value(updated, use_expand)
            }
            "prepend_path" => {
                let current = prev.as_ref().map(reg_value_to_string).unwrap_or_default();
                if path_entries_contains(&current, &self.value) {
                    self.added_entry = None;
                    self.executed = true;
                    return Ok(ActionOutcome::default());
                }
                let updated = if current.trim().is_empty() {
                    self.value.clone()
                } else {
                    format!("{};{}", self.value, current.trim_start_matches(';'))
                };
                self.added_entry = Some(self.value.clone());
                wrap_env_value(updated, use_expand)
            }
            other => {
                return Err(TinPackError::ActionFailed {
                    action_id: self.id.clone(),
                    message: format!("unsupported env var mode '{other}'"),
                });
            }
        };

        reg_write(self.hive, &self.env_subkey, &self.name, &next_value)?;
        self.executed = true;
        if let Err(err) = broadcast_env_change() {
            ctx.logger
                .warn(&format!("broadcast_env_change failed: {err}"));
        }
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if !self.executed {
            return Ok(());
        }
        let had_change = self.added_entry.is_some();
        let prev = self.prev_value.take();
        if had_change {
            restore_or_delete_value(self.hive, &self.env_subkey, &self.name, prev)?;
            if let Err(err) = broadcast_env_change() {
                ctx.logger.warn(&format!(
                    "broadcast_env_change failed during rollback: {err}"
                ));
            }
        }
        self.executed = false;
        self.added_entry = None;
        Ok(())
    }

    fn uninstall(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let mode = self.mode.trim().to_ascii_lowercase();
        match mode.as_str() {
            "append_path" | "prepend_path" => {
                let Some(current_val) = reg_read(self.hive, &self.env_subkey, &self.name)? else {
                    return Ok(());
                };
                let use_expand = matches!(current_val, RegValue::ExpandSz(_));
                let current_str = reg_value_to_string(&current_val);
                if !path_entries_contains(&current_str, &self.value) {
                    return Ok(());
                }
                let updated = remove_path_entry(&current_str, &self.value);
                if updated.is_empty() {
                    reg_delete_value(self.hive, &self.env_subkey, &self.name)?;
                } else {
                    let wrapped = wrap_env_value(updated, use_expand);
                    reg_write(self.hive, &self.env_subkey, &self.name, &wrapped)?;
                }
            }
            _ => {
                restore_or_delete_value(
                    self.hive,
                    &self.env_subkey,
                    &self.name,
                    self.prev_value.take(),
                )?;
            }
        }
        if let Err(err) = broadcast_env_change() {
            ctx.logger.warn(&format!(
                "broadcast_env_change failed during uninstall: {err}"
            ));
        }
        Ok(())
    }
}

type AssociationEntry = (String, String, RegValue);
type AssociationPlan = (Vec<AssociationEntry>, Vec<String>);

/// Registers a file extension or URL protocol association under `Software\Classes`.
pub struct AssociationAction {
    id: String,
    def: AssociationDef,
    hive: RegHive,
    prev_values: Vec<(String, String, Option<RegValue>)>,
    created_root_keys: Vec<String>,
    executed: bool,
}

impl AssociationAction {
    #[must_use]
    pub fn new(def: AssociationDef, hive: RegHive) -> Self {
        Self {
            id: format!("assoc:{}:{}", def.kind, def.pattern),
            def,
            hive,
            prev_values: Vec::new(),
            created_root_keys: Vec::new(),
            executed: false,
        }
    }

    fn planned_entries(&self) -> Result<AssociationPlan> {
        let kind = self.def.kind.trim().to_ascii_lowercase();
        match kind.as_str() {
            "extension" => {
                let raw = self.def.pattern.trim();
                let ext = if raw.starts_with('.') {
                    raw.to_owned()
                } else {
                    format!(".{raw}")
                };
                let ext_key = format!(r"Software\Classes\{ext}");
                let prog_key = format!(r"Software\Classes\{}", self.def.prog_id);
                let cmd_key = format!(r"{prog_key}\shell\open\command");
                let entries = vec![
                    (
                        ext_key.clone(),
                        String::new(),
                        RegValue::Sz(self.def.prog_id.clone()),
                    ),
                    (
                        prog_key.clone(),
                        String::new(),
                        RegValue::Sz(self.def.description.clone()),
                    ),
                    (
                        cmd_key,
                        String::new(),
                        RegValue::Sz(self.def.open_command.clone()),
                    ),
                ];
                Ok((entries, vec![ext_key, prog_key]))
            }
            "url_protocol" => {
                let scheme = self.def.pattern.trim().trim_end_matches(':');
                let scheme_key = format!(r"Software\Classes\{scheme}");
                let cmd_key = format!(r"{scheme_key}\shell\open\command");
                let desc = if self.def.description.trim().is_empty() {
                    format!("URL:{scheme}")
                } else {
                    format!("URL:{}", self.def.description)
                };
                let entries = vec![
                    (scheme_key.clone(), String::new(), RegValue::Sz(desc)),
                    (
                        scheme_key.clone(),
                        "URL Protocol".to_owned(),
                        RegValue::Sz(String::new()),
                    ),
                    (
                        cmd_key,
                        String::new(),
                        RegValue::Sz(self.def.open_command.clone()),
                    ),
                ];
                Ok((entries, vec![scheme_key]))
            }
            other => Err(TinPackError::ActionFailed {
                action_id: self.id.clone(),
                message: format!("unsupported association kind '{other}'"),
            }),
        }
    }
}

impl Action for AssociationAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!(
            "register {} association {}",
            self.def.kind, self.def.pattern
        )
    }

    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        let _entries = self.planned_entries()?;
        Ok(())
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let (entries, root_keys) = self.planned_entries()?;
        self.prev_values.clear();
        self.created_root_keys.clear();

        for root in &root_keys {
            if reg_read(self.hive, root, "")?.is_none() {
                self.created_root_keys.push(root.clone());
            }
        }
        for (key, name, val) in entries {
            let prev = reg_read(self.hive, &key, &name)?;
            self.prev_values.push((key.clone(), name.clone(), prev));
            reg_write(self.hive, &key, &name, &val)?;
        }
        self.executed = true;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if !self.executed {
            return Ok(());
        }
        for (key, name, prev) in self.prev_values.drain(..).rev() {
            restore_or_delete_value(self.hive, &key, &name, prev)?;
        }
        for root in self.created_root_keys.drain(..).rev() {
            reg_delete_tree(self.hive, &root)?;
        }
        self.executed = false;
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let (_entries, root_keys) = self.planned_entries()?;
        for root in root_keys.into_iter().rev() {
            reg_delete_tree(self.hive, &root)?;
        }
        Ok(())
    }
}

/// Registers an application startup command under `...\CurrentVersion\Run`.
pub struct AutostartAction {
    id: String,
    def: AutostartDef,
    hive: RegHive,
    command_line: String,
    prev_value: Option<RegValue>,
    executed: bool,
}

impl AutostartAction {
    #[must_use]
    pub fn new(def: AutostartDef, hive: RegHive, command_line: String) -> Self {
        Self {
            id: format!("autostart:{}", def.id),
            def,
            hive,
            command_line,
            prev_value: None,
            executed: false,
        }
    }
}

impl Action for AutostartAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("register autostart {}", self.def.name)
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        self.prev_value = reg_read(self.hive, RUN_SUBKEY, &self.def.name)?;
        reg_write(
            self.hive,
            RUN_SUBKEY,
            &self.def.name,
            &RegValue::Sz(self.command_line.clone()),
        )?;
        self.executed = true;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if !self.executed {
            return Ok(());
        }
        restore_or_delete_value(
            self.hive,
            RUN_SUBKEY,
            &self.def.name,
            self.prev_value.take(),
        )?;
        self.executed = false;
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        restore_or_delete_value(
            self.hive,
            RUN_SUBKEY,
            &self.def.name,
            self.prev_value.take(),
        )
    }
}

/// Writes the standard Windows Add/Remove Programs (`Uninstall\<app_id>`) registry entry.
pub struct ArpRegistrationAction {
    id: String,
    hive: RegHive,
    app_id: String,
    display_name: String,
    version: String,
    publisher: String,
    install_dir: PathBuf,
    uninstall_exe: PathBuf,
    icon_path: Option<PathBuf>,
    homepage: String,
    support_url: String,
    prev_entries: Vec<(String, Option<RegValue>)>,
    executed: bool,
}

impl ArpRegistrationAction {
    #[allow(clippy::too_many_arguments)]
    #[must_use]
    pub fn new(
        hive: RegHive,
        app_id: String,
        display_name: String,
        version: String,
        publisher: String,
        install_dir: PathBuf,
        uninstall_exe: PathBuf,
        icon_path: Option<PathBuf>,
        homepage: String,
        support_url: String,
    ) -> Self {
        Self {
            id: format!("arp:{app_id}"),
            hive,
            app_id,
            display_name,
            version,
            publisher,
            install_dir,
            uninstall_exe,
            icon_path,
            homepage,
            support_url,
            prev_entries: Vec::new(),
            executed: false,
        }
    }

    fn subkey(&self) -> String {
        format!(r"{UNINSTALL_BASE_SUBKEY}\{}", self.app_id)
    }

    fn planned_values(&self) -> Vec<(String, RegValue)> {
        let uninstall_str = format!("\"{}\"", self.uninstall_exe.display());
        let quiet_uninstall_str =
            format!("\"{}\" --uninstall --quiet", self.uninstall_exe.display());
        let mut entries = vec![
            (
                "DisplayName".to_owned(),
                RegValue::Sz(self.display_name.clone()),
            ),
            (
                "DisplayVersion".to_owned(),
                RegValue::Sz(self.version.clone()),
            ),
            (
                "InstallLocation".to_owned(),
                RegValue::Sz(self.install_dir.to_string_lossy().into_owned()),
            ),
            ("UninstallString".to_owned(), RegValue::Sz(uninstall_str)),
            (
                "QuietUninstallString".to_owned(),
                RegValue::Sz(quiet_uninstall_str),
            ),
            ("NoModify".to_owned(), RegValue::Dword(0)),
            ("NoRepair".to_owned(), RegValue::Dword(0)),
        ];
        if !self.publisher.trim().is_empty() {
            entries.push(("Publisher".to_owned(), RegValue::Sz(self.publisher.clone())));
        }
        if let Some(icon) = &self.icon_path {
            entries.push((
                "DisplayIcon".to_owned(),
                RegValue::Sz(icon.to_string_lossy().into_owned()),
            ));
        }
        if !self.homepage.trim().is_empty() {
            entries.push((
                "URLInfoAbout".to_owned(),
                RegValue::Sz(self.homepage.clone()),
            ));
        }
        if !self.support_url.trim().is_empty() {
            entries.push((
                "HelpLink".to_owned(),
                RegValue::Sz(self.support_url.clone()),
            ));
        }
        entries
    }
}

impl Action for ArpRegistrationAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("register Add/Remove Programs entry {}", self.display_name)
    }

    fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let subkey = self.subkey();
        self.prev_entries.clear();
        for (name, val) in self.planned_values() {
            let prev = reg_read(self.hive, &subkey, &name)?;
            self.prev_entries.push((name.clone(), prev));
            reg_write(self.hive, &subkey, &name, &val)?;
        }
        self.executed = true;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if !self.executed {
            return Ok(());
        }
        let subkey = self.subkey();
        let all_new = self.prev_entries.iter().all(|(_, prev)| prev.is_none());
        if all_new {
            reg_delete_tree(self.hive, &subkey)?;
        } else {
            for (name, prev) in self.prev_entries.drain(..) {
                restore_or_delete_value(self.hive, &subkey, &name, prev)?;
            }
        }
        self.prev_entries.clear();
        self.executed = false;
        Ok(())
    }

    fn uninstall(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let subkey = self.subkey();
        reg_delete_tree(self.hive, &subkey)
    }
}

/// Executes a lifecycle hook process with timeout polling and output logging.
pub struct HookAction {
    id: String,
    phase: String,
    program: PathBuf,
    args: Vec<String>,
    timeout_sec: u32,
    fail_on_nonzero: bool,
    expected_exit_codes: Vec<i32>,
}

impl HookAction {
    #[must_use]
    pub fn new(
        phase: String,
        program: PathBuf,
        args: Vec<String>,
        timeout_sec: u32,
        fail_on_nonzero: bool,
        expected_exit_codes: Vec<i32>,
    ) -> Self {
        Self {
            id: format!("hook:{phase}:{}", program.display()),
            phase,
            program,
            args,
            timeout_sec,
            fail_on_nonzero,
            expected_exit_codes,
        }
    }

    fn handle_exit_code(&self, code: i32, ctx: &ExecutionContext<'_>) -> Result<ActionOutcome> {
        let ok = if self.expected_exit_codes.is_empty() {
            code == 0
        } else {
            self.expected_exit_codes.contains(&code)
        };
        if ok {
            return Ok(ActionOutcome::default());
        }
        if self.fail_on_nonzero {
            return Err(TinPackError::HookFailed {
                phase: self.phase.clone(),
                exit_code: code,
            });
        }
        ctx.logger.warn(&format!(
            "hook '{}' exited with unexpected code {code} (continuing because fail_on_nonzero=false)",
            self.phase
        ));
        Ok(ActionOutcome::default())
    }
}

impl Action for HookAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("run {} hook {}", self.phase, self.program.display())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let mut cmd = Command::new(&self.program);
        cmd.args(&self.args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        hide_console_window(&mut cmd);
        let mut child = cmd.spawn().map_err(|e| {
            ctx.logger
                .error(&format!("failed to spawn hook '{}': {e}", self.phase));
            TinPackError::HookFailed {
                phase: self.phase.clone(),
                exit_code: -1,
            }
        })?;

        let stdout_handle = child.stdout.take().map(drain_stream);
        let stderr_handle = child.stderr.take().map(drain_stream);

        let deadline = if self.timeout_sec > 0 {
            Some(Instant::now() + Duration::from_secs(u64::from(self.timeout_sec)))
        } else {
            None
        };

        let status = loop {
            match child.try_wait() {
                Ok(Some(done)) => break Some(done),
                Ok(None) => {
                    if let Some(dl) = deadline
                        && Instant::now() >= dl
                    {
                        ctx.logger.warn(&format!(
                            "hook '{}' timed out after {}s; terminating",
                            self.phase, self.timeout_sec
                        ));
                        if let Err(err) = child.kill() {
                            ctx.logger
                                .warn(&format!("failed to kill timed-out hook: {err}"));
                        }
                        if let Err(err) = child.wait() {
                            ctx.logger
                                .warn(&format!("failed to wait on killed hook: {err}"));
                        }
                        break None;
                    }
                    thread::sleep(Duration::from_millis(25));
                }
                Err(err) => {
                    ctx.logger
                        .error(&format!("error polling hook '{}': {err}", self.phase));
                    break None;
                }
            }
        };

        log_drained_output(ctx, &self.phase, "stdout", stdout_handle, false);
        log_drained_output(ctx, &self.phase, "stderr", stderr_handle, true);

        let Some(exit_status) = status else {
            return self.handle_exit_code(-1, ctx);
        };
        let code = exit_status.code().unwrap_or(-1);
        self.handle_exit_code(code, ctx)
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        Ok(())
    }
}

fn drain_stream<R: Read + Send + 'static>(mut stream: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        if let Err(err) = stream.read_to_end(&mut buf) {
            eprintln!("tinpack hook output read error: {err}");
        }
        buf
    })
}

fn log_drained_output(
    ctx: &ExecutionContext<'_>,
    phase: &str,
    stream_name: &str,
    handle: Option<thread::JoinHandle<Vec<u8>>>,
    is_stderr: bool,
) {
    let Some(h) = handle else {
        return;
    };
    let Ok(bytes) = h.join() else {
        return;
    };
    let text = String::from_utf8_lossy(&bytes);
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let msg = format!("[hook:{phase}:{stream_name}] {trimmed}");
        if is_stderr {
            ctx.logger.warn(&msg);
        } else {
            ctx.logger.info(&msg);
        }
    }
}

fn hive_name(hive: RegHive) -> &'static str {
    match hive {
        RegHive::Hklm => "HKLM",
        RegHive::Hkcu => "HKCU",
    }
}

fn restore_or_delete_value(
    hive: RegHive,
    path: &str,
    name: &str,
    prev: Option<RegValue>,
) -> Result<()> {
    match prev {
        Some(val) => reg_write(hive, path, name, &val),
        None => reg_delete_value(hive, path, name),
    }
}

fn reg_value_to_string(value: &RegValue) -> String {
    match value {
        RegValue::Sz(s) | RegValue::ExpandSz(s) => s.clone(),
        RegValue::Dword(v) => v.to_string(),
        RegValue::MultiSz(items) => items.join(";"),
    }
}

fn wrap_env_value(value: String, expand_sz: bool) -> RegValue {
    if expand_sz {
        RegValue::ExpandSz(value)
    } else {
        RegValue::Sz(value)
    }
}

fn normalize_path_segment(seg: &str) -> String {
    seg.trim()
        .trim_end_matches(['\\', '/'])
        .to_ascii_lowercase()
}

fn path_entries_contains(current: &str, entry: &str) -> bool {
    let target = normalize_path_segment(entry);
    if target.is_empty() {
        return true;
    }
    current
        .split(';')
        .map(normalize_path_segment)
        .any(|item| !item.is_empty() && item == target)
}

fn remove_path_entry(current: &str, entry: &str) -> String {
    let target = normalize_path_segment(entry);
    current
        .split(';')
        .filter(|item| {
            let trimmed = item.trim();
            !trimmed.is_empty() && normalize_path_segment(trimmed) != target
        })
        .collect::<Vec<_>>()
        .join(";")
}

fn backup_slot(backup_dir: &Path, key: &str) -> PathBuf {
    let safe: String = key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    backup_dir.join(safe)
}

fn copy_with_parents(src: &Path, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    fs::copy(src, dest).map_err(|e| TinPackError::io(dest, e))?;
    Ok(())
}

fn write_with_parents(dest: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    fs::write(dest, bytes).map_err(|e| TinPackError::io(dest, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logging::RunLogger;

    fn make_ctx<'a>(
        install_dir: &Path,
        backup_dir: &Path,
        logger: &'a RunLogger,
    ) -> ExecutionContext<'a> {
        ExecutionContext {
            install_dir: install_dir.to_path_buf(),
            backup_dir: backup_dir.to_path_buf(),
            dry_run: false,
            logger,
        }
    }

    #[test]
    fn resolve_hive_handles_explicit_and_auto() {
        assert_eq!(resolve_hive("HKLM", InstallScope::PerUser), RegHive::Hklm);
        assert_eq!(
            resolve_hive("machine", InstallScope::PerUser),
            RegHive::Hklm
        );
        assert_eq!(
            resolve_hive("HKCU", InstallScope::PerMachine),
            RegHive::Hkcu
        );
        assert_eq!(
            resolve_hive("user", InstallScope::PerMachine),
            RegHive::Hkcu
        );
        assert_eq!(
            resolve_hive("auto", InstallScope::PerMachine),
            RegHive::Hklm
        );
        assert_eq!(resolve_hive("auto", InstallScope::PerUser), RegHive::Hkcu);
    }

    #[test]
    fn version_and_path_helpers_work() {
        assert!(version_at_least("8.0.10", "8.0.0"));
        assert!(version_at_least("14.36.32532.0", "14.30"));
        assert!(!version_at_least("14.29.30133.0", "14.30"));
        assert!(version_at_least("8.0.0", "8.0"));
        assert!(!version_at_least("7.0.20", "8.0.0"));

        let cur = r"C:\Windows\System32;C:\Apps\Demo\bin\";
        assert!(path_entries_contains(cur, r"c:\apps\demo\bin"));
        assert!(!path_entries_contains(cur, r"C:\Apps\Other\bin"));
        assert_eq!(
            remove_path_entry(cur, r"C:\Apps\Demo\bin"),
            r"C:\Windows\System32"
        );
    }

    #[test]
    fn build_sign_command_handles_placeholder_and_append() {
        let exe = Path::new(r"C:\Build\Setup.exe");
        assert_eq!(
            build_sign_command("signtool sign /f cert.pfx {file}", exe),
            "signtool sign /f cert.pfx \"C:\\Build\\Setup.exe\""
        );
        assert_eq!(
            build_sign_command("signtool sign /f cert.pfx \"{file}\"", exe),
            "signtool sign /f cert.pfx \"C:\\Build\\Setup.exe\""
        );
        assert_eq!(
            build_sign_command("signtool sign /f cert.pfx", exe),
            "signtool sign /f cert.pfx \"C:\\Build\\Setup.exe\""
        );
    }

    #[test]
    fn render_template_interpolates_preserves_modified_and_rolls_back() {
        let temp = tempfile::tempdir().unwrap();
        let install_dir = temp.path().join("install");
        let backup_dir = temp.path().join("backup");
        fs::create_dir_all(&install_dir).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();

        let tpl_path = temp.path().join("app.conf.tmpl");
        fs::write(&tpl_path, "dir=${install_dir}\nport=${field.port}\n").unwrap();

        let mut ictx = InterpolationContext {
            install_dir: install_dir.to_string_lossy().into_owned(),
            ..InterpolationContext::default()
        };
        ictx.fields.insert("port".to_owned(), "8080".to_owned());

        let logger = RunLogger::silent();
        let mut ctx = make_ctx(&install_dir, &backup_dir, &logger);

        // First render creates target file and rollback removes it.
        let mut action = RenderTemplateAction::new(
            tpl_path.clone(),
            "config/app.conf".to_owned(),
            true,
            ictx.clone(),
        );
        action.preflight(&ctx).unwrap();
        action.execute(&mut ctx).unwrap();
        let dest = install_dir.join("config/app.conf");
        let expected = format!("dir={}\nport=8080\n", install_dir.display());
        assert_eq!(fs::read_to_string(&dest).unwrap(), expected);

        action.rollback(&mut ctx).unwrap();
        assert!(!dest.exists());

        // Re-execute, simulate user edit, then upgrade with preserve_if_modified = true.
        let mut action_init = RenderTemplateAction::new(
            tpl_path.clone(),
            "config/app.conf".to_owned(),
            true,
            ictx.clone(),
        );
        action_init.execute(&mut ctx).unwrap();
        fs::write(&dest, "user-customized=true\n").unwrap();

        ictx.fields.insert("port".to_owned(), "9090".to_owned());
        let mut action_preserve =
            RenderTemplateAction::new(tpl_path, "config/app.conf".to_owned(), true, ictx);
        action_preserve.execute(&mut ctx).unwrap();
        let sidecar = install_dir.join("config/app.conf.new");
        assert_eq!(fs::read_to_string(&dest).unwrap(), "user-customized=true\n");
        assert!(fs::read_to_string(&sidecar).unwrap().contains("port=9090"));

        action_preserve.rollback(&mut ctx).unwrap();
        assert!(!sidecar.exists());
        assert_eq!(fs::read_to_string(&dest).unwrap(), "user-customized=true\n");
    }

    #[test]
    fn prerequisite_check_cmd_satisfied_vs_unsatisfied() {
        let temp = tempfile::tempdir().unwrap();
        let logger = RunLogger::silent();
        let mut ctx = make_ctx(temp.path(), temp.path(), &logger);

        let (prog, ok_args, fail_args) = if cfg!(windows) {
            (
                "cmd".to_owned(),
                vec!["/C".to_owned(), "exit 0".to_owned()],
                vec!["/C".to_owned(), "exit 1".to_owned()],
            )
        } else {
            (
                "sh".to_owned(),
                vec!["-c".to_owned(), "exit 0".to_owned()],
                vec!["-c".to_owned(), "exit 1".to_owned()],
            )
        };

        let satisfied_def = PrerequisiteDef {
            id: "ok".to_owned(),
            name: "Satisfied cmd".to_owned(),
            check_registry: None,
            check_dotnet: None,
            check_file_version: None,
            check_cmd: Some(CheckCmdDef {
                program: prog.clone(),
                args: ok_args,
                expect_exit: 0,
            }),
            bundled_file: String::new(),
            download_url: String::new(),
            sha256: String::new(),
            args: Vec::new(),
            reboot_codes: Vec::new(),
        };
        let mut ok_action = PrerequisiteAction::new(satisfied_def, None);
        let outcome = ok_action.execute(&mut ctx).unwrap();
        assert!(!outcome.reboot_required);

        let unsatisfied_def = PrerequisiteDef {
            id: "missing".to_owned(),
            name: "Unsatisfied cmd".to_owned(),
            check_registry: None,
            check_dotnet: None,
            check_file_version: None,
            check_cmd: Some(CheckCmdDef {
                program: prog,
                args: fail_args,
                expect_exit: 0,
            }),
            bundled_file: String::new(),
            download_url: String::new(),
            sha256: String::new(),
            args: Vec::new(),
            reboot_codes: Vec::new(),
        };
        let mut fail_action = PrerequisiteAction::new(unsatisfied_def, None);
        let err = fail_action.execute(&mut ctx).unwrap_err();
        assert!(matches!(err, TinPackError::PrerequisiteFailed { .. }));
    }

    #[test]
    fn hook_action_handles_success_hard_failure_and_soft_failure() {
        let temp = tempfile::tempdir().unwrap();
        let logger = RunLogger::silent();
        let mut ctx = make_ctx(temp.path(), temp.path(), &logger);

        let (shell, flag_ok, flag_err) = if cfg!(windows) {
            (
                PathBuf::from("cmd"),
                vec!["/C".to_owned(), "exit 0".to_owned()],
                vec!["/C".to_owned(), "exit 7".to_owned()],
            )
        } else {
            (
                PathBuf::from("sh"),
                vec!["-c".to_owned(), "exit 0".to_owned()],
                vec!["-c".to_owned(), "exit 7".to_owned()],
            )
        };

        let mut ok_hook = HookAction::new(
            "post_install".to_owned(),
            shell.clone(),
            flag_ok,
            10,
            true,
            vec![0],
        );
        assert!(ok_hook.execute(&mut ctx).is_ok());

        let mut hard_fail = HookAction::new(
            "post_install".to_owned(),
            shell.clone(),
            flag_err.clone(),
            10,
            true,
            vec![0],
        );
        let err = hard_fail.execute(&mut ctx).unwrap_err();
        assert!(matches!(err, TinPackError::HookFailed { exit_code: 7, .. }));

        let mut soft_fail = HookAction::new(
            "post_install".to_owned(),
            shell,
            flag_err,
            10,
            false,
            vec![0],
        );
        assert!(soft_fail.execute(&mut ctx).is_ok());
    }

    #[test]
    fn shortcut_action_create_rollback_and_uninstall() {
        let temp = tempfile::tempdir().unwrap();
        let install_dir = temp.path().join("install");
        let backup_dir = temp.path().join("backup");
        fs::create_dir_all(&install_dir).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();

        let target = install_dir.join("Demo.exe");
        fs::write(&target, b"MZ").unwrap();
        let lnk = temp.path().join("shortcuts").join("Demo.lnk");

        let logger = RunLogger::silent();
        let mut ctx = make_ctx(&install_dir, &backup_dir, &logger);

        let mut action = ShortcutAction::new(
            lnk.clone(),
            target.clone(),
            "--tray".to_owned(),
            install_dir.clone(),
            Some(target.clone()),
            "Demo Shortcut".to_owned(),
        );
        action.execute(&mut ctx).unwrap();
        assert!(lnk.exists());
        assert_eq!(fs::read(&lnk).unwrap()[0], 0x4C);

        action.rollback(&mut ctx).unwrap();
        assert!(!lnk.exists());

        let mut action2 = ShortcutAction::new(
            lnk.clone(),
            target,
            String::new(),
            install_dir,
            None,
            "Demo Shortcut".to_owned(),
        );
        action2.execute(&mut ctx).unwrap();
        assert!(lnk.exists());
        action2.uninstall(&mut ctx).unwrap();
        assert!(!lnk.exists());
    }

    #[cfg(windows)]
    #[test]
    fn registry_and_env_var_actions_roundtrip_and_idempotency() {
        let subkey = format!(r"Software\TinPackTest_actions_ext_{}", std::process::id());
        if let Err(err) = reg_delete_tree(RegHive::Hkcu, &subkey) {
            eprintln!("pre-test registry cleanup skipped: {err}");
        }

        let temp = tempfile::tempdir().unwrap();
        let logger = RunLogger::silent();
        let mut ctx = make_ctx(temp.path(), temp.path(), &logger);

        // RegistryAction write + rollback + reinstall + uninstall
        let mut reg_act = RegistryAction::new(
            RegHive::Hkcu,
            subkey.clone(),
            "InstallDir".to_owned(),
            RegValue::Sz(r"C:\Apps\Demo".to_owned()),
        );
        reg_act.execute(&mut ctx).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &subkey, "InstallDir").unwrap(),
            Some(RegValue::Sz(r"C:\Apps\Demo".to_owned()))
        );
        reg_act.rollback(&mut ctx).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &subkey, "InstallDir").unwrap(),
            None
        );

        let mut reg_act2 = RegistryAction::new(
            RegHive::Hkcu,
            subkey.clone(),
            "InstallDir".to_owned(),
            RegValue::Sz(r"C:\Apps\Demo2".to_owned()),
        );
        reg_act2.execute(&mut ctx).unwrap();
        reg_act2.uninstall(&mut ctx).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &subkey, "InstallDir").unwrap(),
            None
        );

        // EnvVarAction append_path idempotency + entry-only removal on uninstall
        reg_write(
            RegHive::Hkcu,
            &subkey,
            "PATH",
            &RegValue::ExpandSz(r"C:\Existing\bin".to_owned()),
        )
        .unwrap();

        let mut env_add = EnvVarAction::new(
            RegHive::Hkcu,
            subkey.clone(),
            "PATH".to_owned(),
            "append_path".to_owned(),
            r"C:\Apps\Demo\bin".to_owned(),
        );
        env_add.execute(&mut ctx).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &subkey, "PATH").unwrap(),
            Some(RegValue::ExpandSz(
                r"C:\Existing\bin;C:\Apps\Demo\bin".to_owned()
            ))
        );

        // Running append_path again with different case / trailing slash is a no-op.
        let mut env_dup = EnvVarAction::new(
            RegHive::Hkcu,
            subkey.clone(),
            "PATH".to_owned(),
            "append_path".to_owned(),
            r"c:\apps\demo\bin\".to_owned(),
        );
        env_dup.execute(&mut ctx).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &subkey, "PATH").unwrap(),
            Some(RegValue::ExpandSz(
                r"C:\Existing\bin;C:\Apps\Demo\bin".to_owned()
            ))
        );

        env_add.uninstall(&mut ctx).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &subkey, "PATH").unwrap(),
            Some(RegValue::ExpandSz(r"C:\Existing\bin".to_owned()))
        );

        reg_delete_tree(RegHive::Hkcu, &subkey).unwrap();
    }
}
