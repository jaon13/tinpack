//! Win32 integration layer for SCM services, Restart Manager, UAC, shortcuts, and registry.

use std::path::{Path, PathBuf};

use crate::error::{Result, TinPackError};

/// Supported Windows registry root hives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegHive {
    Hklm,
    Hkcu,
}

/// Typed Windows registry value representation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegValue {
    Sz(String),
    ExpandSz(String),
    Dword(u32),
    MultiSz(Vec<String>),
}

/// Desired Windows Service Control Manager (SCM) configuration.
#[derive(Debug, Clone)]
pub struct ServiceConfig {
    pub name: String,
    pub display_name: String,
    pub binary_path: String,
    pub args: Vec<String>,
    pub start_type: String,
    pub stop_timeout_sec: u32,
    pub restart_on_failure: bool,
}

/// Observed state of a Windows service.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ServiceState {
    NotInstalled,
    Stopped,
    Running,
    Pending,
    Unknown(u32),
}

/// Information about a process reported by Windows Restart Manager.
#[derive(Debug, Clone)]
pub struct LockedProcessInfo {
    pub pid: u32,
    pub app_name: String,
    pub service_short_name: String,
}

/// RAII guard for a named Win32 single-instance mutex.
pub struct SingleInstanceGuard {
    #[cfg(windows)]
    _handle: imp::OwnedHandle,
    #[cfg(not(windows))]
    _marker: (),
}

impl SingleInstanceGuard {
    /// Attempt to acquire a named single-instance mutex.
    ///
    /// Returns `Ok(None)` when another instance already owns the mutex,
    /// and `Ok(Some(guard))` when acquired (released automatically on drop).
    pub fn try_acquire(name: &str) -> Result<Option<Self>> {
        imp::try_acquire_mutex(name)
    }
}

/// Read a registry value. Returns `Ok(None)` when the key or value does not exist.
pub fn reg_read(hive: RegHive, path: &str, name: &str) -> Result<Option<RegValue>> {
    imp::reg_read(hive, path, name)
}

/// Create or open a registry key and write a typed value.
pub fn reg_write(hive: RegHive, path: &str, name: &str, value: &RegValue) -> Result<()> {
    imp::reg_write(hive, path, name, value)
}

/// Delete a registry value. Succeeds cleanly if the key or value does not exist.
pub fn reg_delete_value(hive: RegHive, path: &str, name: &str) -> Result<()> {
    imp::reg_delete_value(hive, path, name)
}

/// Delete a registry key and its entire subtree. Succeeds cleanly if already absent.
pub fn reg_delete_tree(hive: RegHive, path: &str) -> Result<()> {
    imp::reg_delete_tree(hive, path)
}

/// Broadcast `WM_SETTINGCHANGE` for `"Environment"` so shells pick up updated env vars.
pub fn broadcast_env_change() -> Result<()> {
    imp::broadcast_env_change()
}

/// Query the current state of a Windows service.
pub fn query_service_state(name: &str) -> Result<ServiceState> {
    imp::query_service_state(name)
}

/// Install a new Windows service or update an existing one.
///
/// Supported `start_type` values: `"auto"`, `"auto_delayed"`, `"manual"`, `"disabled"`.
/// Calls [`configure_service_failure_recovery`] when `cfg.restart_on_failure` is `true`.
pub fn install_or_update_service(cfg: &ServiceConfig) -> Result<()> {
    imp::install_or_update_service(cfg)
}

/// Stop a Windows service and wait up to `timeout_sec` seconds for it to reach `Stopped`.
pub fn stop_service(name: &str, timeout_sec: u32) -> Result<()> {
    imp::stop_service(name, timeout_sec)
}

/// Start a Windows service and wait briefly for it to leave the stopped/pending state.
pub fn start_service(name: &str) -> Result<()> {
    imp::start_service(name)
}

/// Stop (best-effort) and delete a Windows service. Succeeds cleanly if not installed.
pub fn delete_service(name: &str) -> Result<()> {
    imp::delete_service(name)
}

/// Configure standard restart-on-failure recovery actions (5s / 15s / 60s, reset 24h).
pub fn configure_service_failure_recovery(name: &str) -> Result<()> {
    imp::configure_service_failure_recovery(name)
}

/// Add or replace a Windows Firewall rule via `netsh advfirewall` using an argument array.
///
/// Deletes any existing rule with the same `name` first for idempotency.
pub fn add_firewall_rule(
    name: &str,
    direction: &str,
    protocol: &str,
    port: &str,
    program: &str,
    profiles: &[String],
) -> Result<()> {
    let dir = match direction.to_ascii_lowercase().as_str() {
        "inbound" | "in" => "in",
        "outbound" | "out" => "out",
        other => {
            return Err(TinPackError::Win32(format!(
                "unsupported firewall direction '{other}'"
            )));
        }
    };

    remove_firewall_rule(name)?;

    let mut args = vec![
        "advfirewall".to_owned(),
        "firewall".to_owned(),
        "add".to_owned(),
        "rule".to_owned(),
        format!("name={name}"),
        format!("dir={dir}"),
        "action=allow".to_owned(),
    ];

    let proto_lower = protocol.to_ascii_lowercase();
    if !proto_lower.is_empty() {
        args.push(format!("protocol={proto_lower}"));
    }

    if !port.is_empty()
        && !port.eq_ignore_ascii_case("any")
        && (proto_lower == "tcp" || proto_lower == "udp")
    {
        args.push(format!("localport={port}"));
    }

    if !program.is_empty() {
        args.push(format!("program={program}"));
    }

    if !profiles.is_empty() {
        args.push(format!("profile={}", profiles.join(",")));
    }

    let output = run_netsh(&args)?;
    if output.status.success() {
        return Ok(());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    Err(TinPackError::Win32(format!(
        "netsh add rule '{name}' failed (exit {:?}): {} {}",
        output.status.code(),
        stdout.trim(),
        stderr.trim()
    )))
}

/// Remove a Windows Firewall rule by exact name via `netsh advfirewall`.
///
/// Succeeds cleanly when no matching rule exists.
pub fn remove_firewall_rule(name: &str) -> Result<()> {
    let args = vec![
        "advfirewall".to_owned(),
        "firewall".to_owned(),
        "delete".to_owned(),
        "rule".to_owned(),
        format!("name={name}"),
    ];

    let output = run_netsh(&args)?;
    if output.status.success() {
        return Ok(());
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout} {stderr}").to_ascii_lowercase();
    if combined.contains("no rules match") || combined.contains("일치하는 규칙") {
        return Ok(());
    }
    Err(TinPackError::Win32(format!(
        "netsh delete rule '{name}' failed (exit {:?}): {} {}",
        output.status.code(),
        stdout.trim(),
        stderr.trim()
    )))
}

#[cfg(not(windows))]
fn run_netsh(_args: &[String]) -> Result<std::process::Output> {
    Err(TinPackError::Win32(
        "Windows Firewall management is only supported on Windows".to_owned(),
    ))
}

#[cfg(windows)]
fn run_netsh(args: &[String]) -> Result<std::process::Output> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    std::process::Command::new("netsh")
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|err| TinPackError::Win32(format!("failed to invoke netsh: {err}")))
}

/// Write a Windows Shell Link (`.lnk`) file using pure Rust (MS-SHLLINK binary format).
///
/// Avoids COM/STA initialization requirements while producing valid Unicode `.lnk` files
/// readable by Windows Explorer and the Start Menu.
pub fn create_shortcut_lnk(
    lnk_path: &Path,
    target: &Path,
    args: &str,
    working_dir: &Path,
    icon: Option<&Path>,
    description: &str,
) -> Result<()> {
    const HEADER_SIZE: u32 = 0x0000_004C;
    // CLSID_ShellLink: {00021401-0000-0000-C000-000000000046}
    const SHELL_LINK_CLSID: [u8; 16] = [
        0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        0x46,
    ];
    const LINK_FLAG_HAS_LINK_INFO: u32 = 0x0000_0002;
    const LINK_FLAG_HAS_NAME: u32 = 0x0000_0004;
    const LINK_FLAG_HAS_WORKING_DIR: u32 = 0x0000_0010;
    const LINK_FLAG_HAS_ARGUMENTS: u32 = 0x0000_0020;
    const LINK_FLAG_HAS_ICON_LOCATION: u32 = 0x0000_0040;
    const LINK_FLAG_IS_UNICODE: u32 = 0x0000_0080;
    const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x0000_0020;
    const SW_SHOWNORMAL: u32 = 1;

    let target_str = target.to_string_lossy();
    let working_dir_str = working_dir.to_string_lossy();
    let icon_str = icon.map(|p| p.to_string_lossy());

    let mut link_flags = LINK_FLAG_HAS_LINK_INFO | LINK_FLAG_IS_UNICODE;
    if !description.is_empty() {
        link_flags |= LINK_FLAG_HAS_NAME;
    }
    if !working_dir_str.is_empty() {
        link_flags |= LINK_FLAG_HAS_WORKING_DIR;
    }
    if !args.is_empty() {
        link_flags |= LINK_FLAG_HAS_ARGUMENTS;
    }
    if let Some(ref ic) = icon_str
        && !ic.is_empty()
    {
        link_flags |= LINK_FLAG_HAS_ICON_LOCATION;
    }

    let mut buf = Vec::with_capacity(512);

    // ShellLinkHeader (76 bytes).
    buf.extend_from_slice(&HEADER_SIZE.to_le_bytes());
    buf.extend_from_slice(&SHELL_LINK_CLSID);
    buf.extend_from_slice(&link_flags.to_le_bytes());
    buf.extend_from_slice(&FILE_ATTRIBUTE_ARCHIVE.to_le_bytes());
    buf.extend_from_slice(&[0u8; 24]); // CreationTime, AccessTime, WriteTime
    buf.extend_from_slice(&0u32.to_le_bytes()); // FileSize
    buf.extend_from_slice(&0u32.to_le_bytes()); // IconIndex
    buf.extend_from_slice(&SW_SHOWNORMAL.to_le_bytes()); // ShowCommand
    buf.extend_from_slice(&0u16.to_le_bytes()); // HotKey
    buf.extend_from_slice(&[0u8; 10]); // Reserved1 (2), Reserved2 (4), Reserved3 (4)

    // LinkInfo (36-byte header with Unicode offsets for non-ASCII path fidelity).
    let link_info = build_link_info(&target_str)?;
    buf.extend_from_slice(&link_info);

    // StringData (MS-SHLLINK 2.4 ordering: Name, WorkingDir, Arguments, IconLocation).
    if link_flags & LINK_FLAG_HAS_NAME != 0 {
        write_lnk_string_data(&mut buf, description)?;
    }
    if link_flags & LINK_FLAG_HAS_WORKING_DIR != 0 {
        write_lnk_string_data(&mut buf, &working_dir_str)?;
    }
    if link_flags & LINK_FLAG_HAS_ARGUMENTS != 0 {
        write_lnk_string_data(&mut buf, args)?;
    }
    if link_flags & LINK_FLAG_HAS_ICON_LOCATION != 0
        && let Some(ref ic) = icon_str
    {
        write_lnk_string_data(&mut buf, ic)?;
    }

    // TerminalBlock (0x0000_0000).
    buf.extend_from_slice(&0u32.to_le_bytes());

    if let Some(parent) = lnk_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|err| TinPackError::io(parent, err))?;
    }
    std::fs::write(lnk_path, &buf).map_err(|err| TinPackError::io(lnk_path, err))
}

fn build_link_info(target_path: &str) -> Result<Vec<u8>> {
    const LINK_INFO_HEADER_SIZE: u32 = 0x24;
    const VOLUME_ID_AND_LOCAL_BASE_PATH: u32 = 0x0000_0001;
    const DRIVE_FIXED: u32 = 3;

    // VolumeID (17 bytes: size + drive_type + serial + label_offset + empty label nul).
    let mut volume_id = Vec::with_capacity(17);
    volume_id.extend_from_slice(&17u32.to_le_bytes());
    volume_id.extend_from_slice(&DRIVE_FIXED.to_le_bytes());
    volume_id.extend_from_slice(&0u32.to_le_bytes());
    volume_id.extend_from_slice(&16u32.to_le_bytes());
    volume_id.push(0u8);

    // ANSI LocalBasePath (replace non-ASCII chars with '?' while preserving full Unicode below).
    let mut ansi_path = Vec::with_capacity(target_path.len() + 1);
    for ch in target_path.chars() {
        ansi_path.push(if ch.is_ascii() { ch as u8 } else { b'?' });
    }
    ansi_path.push(0u8);

    // UTF-16LE LocalBasePathUnicode + null terminator.
    let mut utf16_path = Vec::with_capacity((target_path.len() + 1) * 2);
    for unit in target_path.encode_utf16() {
        utf16_path.extend_from_slice(&unit.to_le_bytes());
    }
    utf16_path.extend_from_slice(&0u16.to_le_bytes());

    let volume_id_offset = LINK_INFO_HEADER_SIZE;
    let local_base_path_offset = volume_id_offset
        + u32::try_from(volume_id.len())
            .map_err(|_| TinPackError::Win32("LinkInfo volume ID overflow".to_owned()))?;
    let common_path_suffix_offset = local_base_path_offset
        + u32::try_from(ansi_path.len())
            .map_err(|_| TinPackError::Win32("LinkInfo path too long".to_owned()))?;
    let local_base_path_unicode_offset = common_path_suffix_offset + 1;
    let common_path_suffix_unicode_offset = local_base_path_unicode_offset
        + u32::try_from(utf16_path.len())
            .map_err(|_| TinPackError::Win32("LinkInfo Unicode path too long".to_owned()))?;
    let total_size = common_path_suffix_unicode_offset + 2;

    let mut out = Vec::with_capacity(total_size as usize);
    out.extend_from_slice(&total_size.to_le_bytes());
    out.extend_from_slice(&LINK_INFO_HEADER_SIZE.to_le_bytes());
    out.extend_from_slice(&VOLUME_ID_AND_LOCAL_BASE_PATH.to_le_bytes());
    out.extend_from_slice(&volume_id_offset.to_le_bytes());
    out.extend_from_slice(&local_base_path_offset.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes()); // CommonNetworkRelativeLinkOffset
    out.extend_from_slice(&common_path_suffix_offset.to_le_bytes());
    out.extend_from_slice(&local_base_path_unicode_offset.to_le_bytes());
    out.extend_from_slice(&common_path_suffix_unicode_offset.to_le_bytes());
    out.extend_from_slice(&volume_id);
    out.extend_from_slice(&ansi_path);
    out.push(0u8); // CommonPathSuffix (empty ANSI)
    out.extend_from_slice(&utf16_path);
    out.extend_from_slice(&0u16.to_le_bytes()); // CommonPathSuffixUnicode (empty UTF-16LE)
    Ok(out)
}

fn write_lnk_string_data(out: &mut Vec<u8>, text: &str) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().collect();
    let count = u16::try_from(units.len()).map_err(|_| {
        TinPackError::Win32("shortcut string field exceeds 65535 UTF-16 units".to_owned())
    })?;
    out.extend_from_slice(&count.to_le_bytes());
    for unit in units {
        out.extend_from_slice(&unit.to_le_bytes());
    }
    Ok(())
}

/// Find processes currently holding locks on any of the provided paths via Restart Manager.
pub fn find_locking_processes(paths: &[PathBuf]) -> Result<Vec<LockedProcessInfo>> {
    imp::find_locking_processes(paths)
}

/// Ask Windows Restart Manager to shut down processes holding locks on the provided paths.
pub fn shutdown_locking_processes(paths: &[PathBuf]) -> Result<()> {
    imp::shutdown_locking_processes(paths)
}

/// Return `true` when the current process runs with an elevated administrator token.
pub fn is_process_elevated() -> bool {
    imp::is_process_elevated()
}

/// Relaunch `exe_path` elevated via `ShellExecuteExW("runas")`, wait for exit, and return its exit code.
pub fn relaunch_elevated(exe_path: &Path, args: &[String]) -> Result<i32> {
    imp::relaunch_elevated(exe_path, args)
}

/// Launch `exe_path` without unnecessary elevation.
///
/// Spawns directly when already non-elevated; when elevated, launches via `explorer.exe`
/// for simple no-argument app launches or falls back to direct spawning.
pub fn launch_de_elevated(exe_path: &Path, args: &[String]) -> Result<()> {
    imp::launch_de_elevated(exe_path, args)
}

/// Copy `target_exe` to a unique temp helper path and spawn it to self-delete `target_exe` after exit.
pub fn spawn_self_delete_helper(target_exe: &Path) -> Result<()> {
    let pid = std::process::id();
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let helper_name = format!("tinpack-selfdel-{pid}-{stamp}.exe");
    let helper_path = std::env::temp_dir().join(helper_name);

    std::fs::copy(target_exe, &helper_path).map_err(|err| TinPackError::io(&helper_path, err))?;

    let mut cmd = std::process::Command::new(&helper_path);
    cmd.arg("--self-delete")
        .arg(target_exe)
        .arg("--wait-pid")
        .arg(pid.to_string());

    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    cmd.spawn()
        .map_err(|err| TinPackError::Win32(format!("failed to spawn self-delete helper: {err}")))?;
    Ok(())
}

/// Wait for `wait_pid` to exit (bounded timeout), retry deleting `target_exe`, and prune empty parent dir.
pub fn run_self_delete_wait(target_exe: &Path, wait_pid: u32) -> Result<()> {
    imp::wait_for_pid_exit(wait_pid, 30_000);

    let mut last_err = None;
    for _ in 0..20 {
        if !target_exe.exists() {
            last_err = None;
            break;
        }
        match std::fs::remove_file(target_exe) {
            Ok(()) => {
                last_err = None;
                break;
            }
            Err(err) => {
                last_err = Some(err);
                std::thread::sleep(std::time::Duration::from_millis(250));
            }
        }
    }

    if let Some(err) = last_err {
        return Err(TinPackError::io(target_exe, err));
    }

    if let Some(parent) = target_exe.parent()
        && parent.exists()
    {
        // Only succeeds when directory is completely empty; ignore non-empty errors.
        if let Err(err) = std::fs::remove_dir(parent)
            && err.kind() != std::io::ErrorKind::DirectoryNotEmpty
            && err.kind() != std::io::ErrorKind::NotFound
        {
            return Err(TinPackError::io(parent, err));
        }
    }
    Ok(())
}

/// Return free bytes available to the caller for `path`, walking up to the nearest existing ancestor.
pub fn get_disk_free_bytes(path: &Path) -> Result<u64> {
    imp::get_disk_free_bytes(path)
}

/// Return the Windows OS build number from `HKLM\...\CurrentVersion`, or `0` on failure/non-Windows.
pub fn get_windows_build_number() -> u32 {
    const VERSION_KEY: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    for value_name in ["CurrentBuildNumber", "CurrentBuild"] {
        if let Ok(Some(RegValue::Sz(raw) | RegValue::ExpandSz(raw))) =
            reg_read(RegHive::Hklm, VERSION_KEY, value_name)
            && let Ok(build) = raw.trim().parse::<u32>()
        {
            return build;
        }
    }
    0
}

/// Logical drive root and available free space in bytes.
#[derive(Debug, Clone)]
pub struct LogicalDriveInfo {
    pub root: String,
    pub free_bytes: u64,
}

/// Primary monitor usable work area in physical pixels (excluding taskbar).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkAreaRect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

/// Detect preferred UI locale (`"ko"` or `"en"`) from Windows user settings.
#[must_use]
pub fn detect_ui_locale() -> &'static str {
    if let Ok(Some(RegValue::Sz(name) | RegValue::ExpandSz(name))) =
        reg_read(RegHive::Hkcu, r"Control Panel\International", "LocaleName")
        && name.trim().to_ascii_lowercase().starts_with("ko")
    {
        return "ko";
    }
    "en"
}

/// Enumerate available Windows logical drive roots (`A:\`..`Z:\`) with caller free bytes.
#[must_use]
pub fn list_logical_drives() -> Vec<LogicalDriveInfo> {
    let mut drives = Vec::new();
    for letter in b'A'..=b'Z' {
        let root = format!("{}:\\", letter as char);
        let path = Path::new(&root);
        if path.exists() {
            let free_bytes = get_disk_free_bytes(path).unwrap_or(0);
            drives.push(LogicalDriveInfo { root, free_bytes });
        }
    }
    drives
}

/// Query the primary monitor work area rectangle excluding the taskbar.
#[must_use]
pub fn get_primary_work_area() -> Option<WorkAreaRect> {
    imp::get_primary_work_area()
}

/// Clip a top-level window matching `title` to a rounded rectangle using physical pixels.
///
/// Pass `radius_px = height / 2` for a circular or pill floating Orb.
pub fn apply_rounded_window_region_by_title(title: &str, radius_px: i32) -> bool {
    imp::apply_rounded_window_region_by_title(title, radius_px)
}

/// Center a top-level window matching `title` inside the primary monitor work area.
pub fn center_window_in_work_area_by_title(title: &str) -> bool {
    imp::center_window_in_work_area_by_title(title)
}

/// Temporarily set or clear the `TOPMOST` z-order flag on a window matching `title`.
pub fn set_window_topmost_by_title(title: &str, topmost: bool) -> bool {
    imp::set_window_topmost_by_title(title, topmost)
}

/// Attempt to restore and focus an existing top-level window matching `title`.
pub fn bring_window_to_front_by_title(title: &str) -> bool {
    imp::bring_window_to_front_by_title(title)
}

/// Attach to the parent process console when stdout and stderr are both unattached.
///
/// Leaves redirected pipes/files untouched so CLI callers and automated tests continue to
/// capture stdout and stderr reliably when compiled with `windows_subsystem = "windows"`.
pub fn attach_parent_console_if_needed() {
    imp::attach_parent_console_if_needed();
}

#[cfg(windows)]
#[allow(unsafe_code)]
mod imp {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Path, PathBuf};
    use std::time::{Duration, Instant};

    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_ALREADY_EXISTS, ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA,
        ERROR_PATH_NOT_FOUND, ERROR_SERVICE_ALREADY_RUNNING, ERROR_SERVICE_DOES_NOT_EXIST,
        ERROR_SERVICE_NOT_ACTIVE, ERROR_SUCCESS, FALSE, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
        RECT, TRUE, WAIT_OBJECT_0,
    };
    use windows_sys::Win32::Graphics::Gdi::{CreateRoundRectRgn, DeleteObject, SetWindowRgn};
    use windows_sys::Win32::Security::{
        GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation,
    };
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows_sys::Win32::System::Console::{
        ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_OUTPUT_HANDLE,
    };
    use windows_sys::Win32::System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_SET_VALUE, REG_DWORD,
        REG_EXPAND_SZ, REG_MULTI_SZ, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey, RegCreateKeyExW,
        RegDeleteTreeW, RegDeleteValueW, RegOpenKeyExW, RegQueryValueExW, RegSetValueExW,
    };
    use windows_sys::Win32::System::RestartManager::{
        CCH_RM_SESSION_KEY, RM_PROCESS_INFO, RmEndSession, RmForceShutdown, RmGetList,
        RmRegisterResources, RmShutdown, RmStartSession,
    };
    use windows_sys::Win32::System::Services::{
        ChangeServiceConfig2W, ChangeServiceConfigW, CloseServiceHandle, ControlService,
        CreateServiceW, DeleteService, OpenSCManagerW, OpenServiceW, QueryServiceStatusEx,
        SC_ACTION, SC_ACTION_RESTART, SC_HANDLE, SC_MANAGER_CONNECT, SC_MANAGER_CREATE_SERVICE,
        SC_STATUS_PROCESS_INFO, SERVICE_AUTO_START, SERVICE_CHANGE_CONFIG,
        SERVICE_CONFIG_DELAYED_AUTO_START_INFO, SERVICE_CONFIG_FAILURE_ACTIONS,
        SERVICE_CONTINUE_PENDING, SERVICE_CONTROL_STOP, SERVICE_DELAYED_AUTO_START_INFO,
        SERVICE_DEMAND_START, SERVICE_DISABLED, SERVICE_ERROR_NORMAL, SERVICE_FAILURE_ACTIONSW,
        SERVICE_PAUSE_PENDING, SERVICE_QUERY_STATUS, SERVICE_RUNNING, SERVICE_START,
        SERVICE_START_PENDING, SERVICE_START_TYPE, SERVICE_STATUS, SERVICE_STATUS_PROCESS,
        SERVICE_STOP, SERVICE_STOP_PENDING, SERVICE_STOPPED, SERVICE_WIN32_OWN_PROCESS,
        StartServiceW,
    };
    use windows_sys::Win32::System::Threading::{
        CreateMutexW, GetCurrentProcess, GetExitCodeProcess, INFINITE, OpenProcess,
        OpenProcessToken, PROCESS_SYNCHRONIZE, WaitForSingleObject,
    };
    use windows_sys::Win32::UI::Shell::{
        SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SHELLEXECUTEINFOW_0,
        ShellExecuteExW,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetWindowRect, HWND_BROADCAST, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic,
        SMTO_ABORTIFHUNG, SPI_GETWORKAREA, SW_RESTORE, SW_SHOW, SW_SHOWNORMAL, SWP_NOACTIVATE,
        SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SendMessageTimeoutW, SetForegroundWindow,
        SetWindowPos, ShowWindow, SystemParametersInfoW, WM_SETTINGCHANGE,
    };

    use super::{
        LockedProcessInfo, RegHive, RegValue, ServiceConfig, ServiceState, SingleInstanceGuard,
        WorkAreaRect,
    };
    use crate::error::{Result, TinPackError};

    const DELETE_ACCESS: u32 = 0x0001_0000;

    pub(super) struct OwnedHandle(HANDLE);

    impl Drop for OwnedHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is a valid owned Win32 kernel handle acquired by this wrapper
                // and has not been closed yet because `Drop` runs at most once.
                unsafe {
                    CloseHandle(self.0);
                }
            }
        }
    }

    struct OwnedRegKey(HKEY);

    impl Drop for OwnedRegKey {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is a valid owned registry key handle opened by RegOpenKeyExW
                // or RegCreateKeyExW and closed once here.
                unsafe {
                    RegCloseKey(self.0);
                }
            }
        }
    }

    struct OwnedScHandle(SC_HANDLE);

    impl Drop for OwnedScHandle {
        fn drop(&mut self) {
            if !self.0.is_null() {
                // SAFETY: `self.0` is a valid owned SCM/service handle closed once here.
                unsafe {
                    CloseServiceHandle(self.0);
                }
            }
        }
    }

    struct OwnedRmSession(u32);

    impl Drop for OwnedRmSession {
        fn drop(&mut self) {
            // SAFETY: `self.0` is a live Restart Manager session handle returned by RmStartSession.
            unsafe {
                RmEndSession(self.0);
            }
        }
    }

    fn to_wide_null(s: &str) -> Vec<u16> {
        OsStr::new(s)
            .encode_wide()
            .chain(std::iter::once(0))
            .collect()
    }

    fn os_str_to_wide_null(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(std::iter::once(0)).collect()
    }

    fn from_wide_nul(buf: &[u16]) -> String {
        let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..len])
    }

    fn hive_to_hkey(hive: RegHive) -> HKEY {
        match hive {
            RegHive::Hklm => HKEY_LOCAL_MACHINE,
            RegHive::Hkcu => HKEY_CURRENT_USER,
        }
    }

    fn last_error() -> u32 {
        // SAFETY: `GetLastError` takes no pointers and reads the calling thread's error slot.
        unsafe { GetLastError() }
    }

    fn quote_arg_windows(arg: &str) -> String {
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            return arg.to_owned();
        }
        let mut out = String::with_capacity(arg.len() + 2);
        out.push('"');
        let mut backslashes = 0usize;
        for ch in arg.chars() {
            match ch {
                '\\' => backslashes += 1,
                '"' => {
                    for _ in 0..(backslashes * 2 + 1) {
                        out.push('\\');
                    }
                    out.push('"');
                    backslashes = 0;
                }
                _ => {
                    for _ in 0..backslashes {
                        out.push('\\');
                    }
                    backslashes = 0;
                    out.push(ch);
                }
            }
        }
        for _ in 0..(backslashes * 2) {
            out.push('\\');
        }
        out.push('"');
        out
    }

    fn build_service_command_line(binary_path: &str, args: &[String]) -> String {
        let trimmed = binary_path.trim();
        let mut parts = Vec::with_capacity(args.len() + 1);
        if trimmed.starts_with('"') && trimmed.ends_with('"') {
            parts.push(trimmed.to_owned());
        } else {
            parts.push(quote_arg_windows(trimmed));
        }
        for arg in args {
            parts.push(quote_arg_windows(arg));
        }
        parts.join(" ")
    }

    fn parse_start_type(start_type: &str) -> Result<(SERVICE_START_TYPE, bool)> {
        match start_type.to_ascii_lowercase().as_str() {
            "auto" => Ok((SERVICE_AUTO_START, false)),
            "auto_delayed" => Ok((SERVICE_AUTO_START, true)),
            "manual" => Ok((SERVICE_DEMAND_START, false)),
            "disabled" => Ok((SERVICE_DISABLED, false)),
            other => Err(TinPackError::Win32(format!(
                "unsupported service start_type '{other}'"
            ))),
        }
    }

    pub(super) fn reg_read(hive: RegHive, path: &str, name: &str) -> Result<Option<RegValue>> {
        let path_w = to_wide_null(path);
        let name_w = to_wide_null(name);
        let mut raw_key: HKEY = std::ptr::null_mut();

        // SAFETY: `path_w` is a valid null-terminated UTF-16 string and `raw_key` is a valid
        // writable out-pointer.
        let open_err = unsafe {
            RegOpenKeyExW(
                hive_to_hkey(hive),
                path_w.as_ptr(),
                0,
                KEY_READ,
                &mut raw_key,
            )
        };
        if open_err == ERROR_FILE_NOT_FOUND || open_err == ERROR_PATH_NOT_FOUND {
            return Ok(None);
        }
        if open_err != ERROR_SUCCESS {
            return Err(TinPackError::Win32(format!(
                "RegOpenKeyExW('{path}') failed with error {open_err}"
            )));
        }
        let key = OwnedRegKey(raw_key);

        let mut value_type: u32 = 0;
        let mut byte_len: u32 = 0;
        // SAFETY: `key.0` is a valid open registry handle, `name_w` is null-terminated UTF-16,
        // `value_type` and `byte_len` are valid out-pointers, and null `lpdata` queries size only.
        let query_err = unsafe {
            RegQueryValueExW(
                key.0,
                name_w.as_ptr(),
                std::ptr::null(),
                &mut value_type,
                std::ptr::null_mut(),
                &mut byte_len,
            )
        };
        if query_err == ERROR_FILE_NOT_FOUND {
            return Ok(None);
        }
        if query_err != ERROR_SUCCESS && query_err != ERROR_MORE_DATA {
            return Err(TinPackError::Win32(format!(
                "RegQueryValueExW('{path}\\{name}') size query failed with error {query_err}"
            )));
        }

        let mut data = vec![0u8; byte_len as usize];
        for _ in 0..4 {
            let mut actual_len = u32::try_from(data.len())
                .map_err(|_| TinPackError::Win32("registry value exceeds u32 size".to_owned()))?;
            let data_ptr = if data.is_empty() {
                std::ptr::null_mut()
            } else {
                data.as_mut_ptr()
            };
            // SAFETY: `key.0` and `name_w` are valid; `data_ptr` points to a writable buffer of
            // exactly `actual_len` bytes (or null when `actual_len == 0`).
            let err = unsafe {
                RegQueryValueExW(
                    key.0,
                    name_w.as_ptr(),
                    std::ptr::null(),
                    &mut value_type,
                    data_ptr,
                    &mut actual_len,
                )
            };
            if err == ERROR_MORE_DATA {
                data.resize(actual_len as usize, 0);
                continue;
            }
            if err == ERROR_FILE_NOT_FOUND {
                return Ok(None);
            }
            if err != ERROR_SUCCESS {
                return Err(TinPackError::Win32(format!(
                    "RegQueryValueExW('{path}\\{name}') failed with error {err}"
                )));
            }
            data.truncate(actual_len as usize);
            return decode_reg_value(value_type, &data).map(Some);
        }

        Err(TinPackError::Win32(format!(
            "registry value '{path}\\{name}' kept changing size during read"
        )))
    }

    fn decode_reg_value(value_type: u32, bytes: &[u8]) -> Result<RegValue> {
        match value_type {
            REG_SZ => Ok(RegValue::Sz(decode_utf16_single(bytes))),
            REG_EXPAND_SZ => Ok(RegValue::ExpandSz(decode_utf16_single(bytes))),
            REG_DWORD => {
                if bytes.len() < 4 {
                    return Err(TinPackError::Win32(
                        "REG_DWORD data shorter than 4 bytes".to_owned(),
                    ));
                }
                let raw = [bytes[0], bytes[1], bytes[2], bytes[3]];
                Ok(RegValue::Dword(u32::from_le_bytes(raw)))
            }
            REG_MULTI_SZ => {
                let units = bytes_to_u16_le(bytes);
                let mut items = Vec::new();
                let mut start = 0usize;
                let mut terminated = false;
                for (idx, &unit) in units.iter().enumerate() {
                    if unit == 0 {
                        if idx == start {
                            terminated = true;
                            break;
                        }
                        items.push(String::from_utf16_lossy(&units[start..idx]));
                        start = idx + 1;
                    }
                }
                if !terminated && start < units.len() {
                    items.push(String::from_utf16_lossy(&units[start..]));
                }
                Ok(RegValue::MultiSz(items))
            }
            other => Err(TinPackError::Win32(format!(
                "unsupported registry value type {other}"
            ))),
        }
    }

    fn bytes_to_u16_le(bytes: &[u8]) -> Vec<u16> {
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|&c| u16::from_le_bytes(c))
            .collect()
    }

    fn decode_utf16_single(bytes: &[u8]) -> String {
        let units = bytes_to_u16_le(bytes);
        from_wide_nul(&units)
    }

    pub(super) fn reg_write(hive: RegHive, path: &str, name: &str, value: &RegValue) -> Result<()> {
        let path_w = to_wide_null(path);
        let name_w = to_wide_null(name);
        let mut raw_key: HKEY = std::ptr::null_mut();

        // SAFETY: `path_w` is null-terminated UTF-16 and `raw_key` is a valid writable out-pointer.
        let create_err = unsafe {
            RegCreateKeyExW(
                hive_to_hkey(hive),
                path_w.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_SET_VALUE,
                std::ptr::null(),
                &mut raw_key,
                std::ptr::null_mut(),
            )
        };
        if create_err != ERROR_SUCCESS {
            return Err(TinPackError::Win32(format!(
                "RegCreateKeyExW('{path}') failed with error {create_err}"
            )));
        }
        let key = OwnedRegKey(raw_key);

        let (value_type, bytes) = encode_reg_value(value);
        let byte_len = u32::try_from(bytes.len())
            .map_err(|_| TinPackError::Win32("registry value exceeds u32 size".to_owned()))?;

        // SAFETY: `key.0` and `name_w` are valid; `bytes.as_ptr()` points to `byte_len` readable bytes.
        let set_err = unsafe {
            RegSetValueExW(
                key.0,
                name_w.as_ptr(),
                0,
                value_type,
                bytes.as_ptr(),
                byte_len,
            )
        };
        if set_err != ERROR_SUCCESS {
            return Err(TinPackError::Win32(format!(
                "RegSetValueExW('{path}\\{name}') failed with error {set_err}"
            )));
        }
        Ok(())
    }

    fn encode_reg_value(value: &RegValue) -> (u32, Vec<u8>) {
        match value {
            RegValue::Sz(s) => (REG_SZ, encode_utf16_bytes(s)),
            RegValue::ExpandSz(s) => (REG_EXPAND_SZ, encode_utf16_bytes(s)),
            RegValue::Dword(v) => (REG_DWORD, v.to_le_bytes().to_vec()),
            RegValue::MultiSz(items) => {
                let mut out = Vec::new();
                for item in items {
                    for unit in item.encode_utf16() {
                        out.extend_from_slice(&unit.to_le_bytes());
                    }
                    out.extend_from_slice(&0u16.to_le_bytes());
                }
                if items.is_empty() {
                    out.extend_from_slice(&0u16.to_le_bytes());
                }
                out.extend_from_slice(&0u16.to_le_bytes());
                (REG_MULTI_SZ, out)
            }
        }
    }

    fn encode_utf16_bytes(s: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity((s.len() + 1) * 2);
        for unit in s.encode_utf16() {
            out.extend_from_slice(&unit.to_le_bytes());
        }
        out.extend_from_slice(&0u16.to_le_bytes());
        out
    }

    pub(super) fn reg_delete_value(hive: RegHive, path: &str, name: &str) -> Result<()> {
        let path_w = to_wide_null(path);
        let name_w = to_wide_null(name);
        let mut raw_key: HKEY = std::ptr::null_mut();

        // SAFETY: `path_w` is null-terminated UTF-16 and `raw_key` is a valid out-pointer.
        let open_err = unsafe {
            RegOpenKeyExW(
                hive_to_hkey(hive),
                path_w.as_ptr(),
                0,
                KEY_SET_VALUE,
                &mut raw_key,
            )
        };
        if open_err == ERROR_FILE_NOT_FOUND || open_err == ERROR_PATH_NOT_FOUND {
            return Ok(());
        }
        if open_err != ERROR_SUCCESS {
            return Err(TinPackError::Win32(format!(
                "RegOpenKeyExW('{path}') for delete failed with error {open_err}"
            )));
        }
        let key = OwnedRegKey(raw_key);

        // SAFETY: `key.0` is an open handle with KEY_SET_VALUE and `name_w` is null-terminated UTF-16.
        let del_err = unsafe { RegDeleteValueW(key.0, name_w.as_ptr()) };
        if del_err == ERROR_SUCCESS || del_err == ERROR_FILE_NOT_FOUND {
            return Ok(());
        }
        Err(TinPackError::Win32(format!(
            "RegDeleteValueW('{path}\\{name}') failed with error {del_err}"
        )))
    }

    pub(super) fn reg_delete_tree(hive: RegHive, path: &str) -> Result<()> {
        let path_w = to_wide_null(path);
        // SAFETY: `path_w` is a valid null-terminated UTF-16 subkey path under a predefined hive handle.
        let err = unsafe { RegDeleteTreeW(hive_to_hkey(hive), path_w.as_ptr()) };
        if err == ERROR_SUCCESS || err == ERROR_FILE_NOT_FOUND || err == ERROR_PATH_NOT_FOUND {
            return Ok(());
        }
        Err(TinPackError::Win32(format!(
            "RegDeleteTreeW('{path}') failed with error {err}"
        )))
    }

    pub(super) fn broadcast_env_change() -> Result<()> {
        let env_w = to_wide_null("Environment");
        let mut result: usize = 0;
        // SAFETY: `env_w` is a valid null-terminated UTF-16 string kept alive for the synchronous
        // duration of `SendMessageTimeoutW`, and `result` is a valid writable out-pointer.
        let sent = unsafe {
            SendMessageTimeoutW(
                HWND_BROADCAST,
                WM_SETTINGCHANGE,
                0,
                env_w.as_ptr() as isize,
                SMTO_ABORTIFHUNG,
                3000,
                &mut result,
            )
        };
        if sent == 0 {
            return Err(TinPackError::Win32(format!(
                "SendMessageTimeoutW(WM_SETTINGCHANGE) failed with error {}",
                last_error()
            )));
        }
        Ok(())
    }

    fn open_scm(desired_access: u32) -> Result<OwnedScHandle> {
        // SAFETY: Null machine/database names select the local active SCM database.
        let raw = unsafe { OpenSCManagerW(std::ptr::null(), std::ptr::null(), desired_access) };
        if raw.is_null() {
            return Err(TinPackError::Win32(format!(
                "OpenSCManagerW failed with error {}",
                last_error()
            )));
        }
        Ok(OwnedScHandle(raw))
    }

    fn query_status_process(svc: SC_HANDLE) -> Result<SERVICE_STATUS_PROCESS> {
        let mut status = SERVICE_STATUS_PROCESS {
            dwServiceType: 0,
            dwCurrentState: 0,
            dwControlsAccepted: 0,
            dwWin32ExitCode: 0,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: 0,
            dwProcessId: 0,
            dwServiceFlags: 0,
        };
        let mut bytes_needed: u32 = 0;
        let buf_len = u32::try_from(std::mem::size_of::<SERVICE_STATUS_PROCESS>())
            .map_err(|_| TinPackError::Win32("SERVICE_STATUS_PROCESS size overflow".to_owned()))?;
        // SAFETY: `svc` is a valid service handle with SERVICE_QUERY_STATUS; `status` is writable
        // with exact byte size `buf_len` and `bytes_needed` is a valid out-pointer.
        let ok = unsafe {
            QueryServiceStatusEx(
                svc,
                SC_STATUS_PROCESS_INFO,
                (&mut status as *mut SERVICE_STATUS_PROCESS).cast::<u8>(),
                buf_len,
                &mut bytes_needed,
            )
        };
        if ok == 0 {
            return Err(TinPackError::Win32(format!(
                "QueryServiceStatusEx failed with error {}",
                last_error()
            )));
        }
        Ok(status)
    }

    fn map_service_state(raw_state: u32) -> ServiceState {
        match raw_state {
            SERVICE_STOPPED => ServiceState::Stopped,
            SERVICE_RUNNING => ServiceState::Running,
            SERVICE_START_PENDING
            | SERVICE_STOP_PENDING
            | SERVICE_CONTINUE_PENDING
            | SERVICE_PAUSE_PENDING => ServiceState::Pending,
            other => ServiceState::Unknown(other),
        }
    }

    pub(super) fn query_service_state(name: &str) -> Result<ServiceState> {
        let scm = open_scm(SC_MANAGER_CONNECT)?;
        let name_w = to_wide_null(name);
        // SAFETY: `scm.0` is a valid SCM handle and `name_w` is null-terminated UTF-16.
        let raw_svc = unsafe { OpenServiceW(scm.0, name_w.as_ptr(), SERVICE_QUERY_STATUS) };
        if raw_svc.is_null() {
            let err = last_error();
            if err == ERROR_SERVICE_DOES_NOT_EXIST {
                return Ok(ServiceState::NotInstalled);
            }
            return Err(TinPackError::Win32(format!(
                "OpenServiceW('{name}') failed with error {err}"
            )));
        }
        let svc = OwnedScHandle(raw_svc);
        let status = query_status_process(svc.0)?;
        Ok(map_service_state(status.dwCurrentState))
    }

    pub(super) fn install_or_update_service(cfg: &ServiceConfig) -> Result<()> {
        let (start_type_val, delayed) = parse_start_type(&cfg.start_type)?;
        let scm = open_scm(SC_MANAGER_CONNECT | SC_MANAGER_CREATE_SERVICE)?;
        let name_w = to_wide_null(&cfg.name);
        let display_w = to_wide_null(&cfg.display_name);
        let cmdline = build_service_command_line(&cfg.binary_path, &cfg.args);
        let cmdline_w = to_wide_null(&cmdline);

        // SAFETY: `scm.0` is a valid SCM handle and `name_w` is null-terminated UTF-16.
        let existing = unsafe { OpenServiceW(scm.0, name_w.as_ptr(), SERVICE_CHANGE_CONFIG) };
        let svc = if !existing.is_null() {
            let handle = OwnedScHandle(existing);
            // SAFETY: `handle.0` is a valid service handle with SERVICE_CHANGE_CONFIG; `cmdline_w`
            // and `display_w` are null-terminated UTF-16 strings kept alive across this call.
            let ok = unsafe {
                ChangeServiceConfigW(
                    handle.0,
                    SERVICE_WIN32_OWN_PROCESS,
                    start_type_val,
                    SERVICE_ERROR_NORMAL,
                    cmdline_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                    display_w.as_ptr(),
                )
            };
            if ok == 0 {
                return Err(TinPackError::Win32(format!(
                    "ChangeServiceConfigW('{}') failed with error {}",
                    cfg.name,
                    last_error()
                )));
            }
            handle
        } else {
            let err = last_error();
            if err != ERROR_SERVICE_DOES_NOT_EXIST {
                return Err(TinPackError::Win32(format!(
                    "OpenServiceW('{}') failed with error {err}",
                    cfg.name
                )));
            }
            // SAFETY: `scm.0` has SC_MANAGER_CREATE_SERVICE; all non-null strings are null-terminated
            // UTF-16 buffers valid for the duration of `CreateServiceW`.
            let created = unsafe {
                CreateServiceW(
                    scm.0,
                    name_w.as_ptr(),
                    display_w.as_ptr(),
                    SERVICE_CHANGE_CONFIG | SERVICE_QUERY_STATUS | SERVICE_START | SERVICE_STOP,
                    SERVICE_WIN32_OWN_PROCESS,
                    start_type_val,
                    SERVICE_ERROR_NORMAL,
                    cmdline_w.as_ptr(),
                    std::ptr::null(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    std::ptr::null(),
                    std::ptr::null(),
                )
            };
            if created.is_null() {
                return Err(TinPackError::Win32(format!(
                    "CreateServiceW('{}') failed with error {}",
                    cfg.name,
                    last_error()
                )));
            }
            OwnedScHandle(created)
        };

        let delayed_info = SERVICE_DELAYED_AUTO_START_INFO {
            fDelayedAutostart: if delayed { TRUE } else { FALSE },
        };
        // SAFETY: `svc.0` has SERVICE_CHANGE_CONFIG and `delayed_info` matches the layout
        // expected for `SERVICE_CONFIG_DELAYED_AUTO_START_INFO`.
        let delayed_ok = unsafe {
            ChangeServiceConfig2W(
                svc.0,
                SERVICE_CONFIG_DELAYED_AUTO_START_INFO,
                (&delayed_info as *const SERVICE_DELAYED_AUTO_START_INFO).cast(),
            )
        };
        if delayed_ok == 0 {
            return Err(TinPackError::Win32(format!(
                "ChangeServiceConfig2W(delayed_auto_start) for '{}' failed with error {}",
                cfg.name,
                last_error()
            )));
        }

        if cfg.restart_on_failure {
            configure_service_failure_recovery(&cfg.name)?;
        }
        Ok(())
    }

    pub(super) fn configure_service_failure_recovery(name: &str) -> Result<()> {
        let scm = open_scm(SC_MANAGER_CONNECT)?;
        let name_w = to_wide_null(name);
        // SAFETY: `scm.0` is a valid SCM handle and `name_w` is null-terminated UTF-16.
        let raw_svc = unsafe {
            OpenServiceW(
                scm.0,
                name_w.as_ptr(),
                SERVICE_CHANGE_CONFIG | SERVICE_START,
            )
        };
        if raw_svc.is_null() {
            return Err(TinPackError::Win32(format!(
                "OpenServiceW('{name}') for failure actions failed with error {}",
                last_error()
            )));
        }
        let svc = OwnedScHandle(raw_svc);

        let mut actions = [
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 5_000,
            },
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 15_000,
            },
            SC_ACTION {
                Type: SC_ACTION_RESTART,
                Delay: 60_000,
            },
        ];
        let failure_actions = SERVICE_FAILURE_ACTIONSW {
            dwResetPeriod: 86_400,
            lpRebootMsg: std::ptr::null_mut(),
            lpCommand: std::ptr::null_mut(),
            cActions: u32::try_from(actions.len())
                .map_err(|_| TinPackError::Win32("action count overflow".to_owned()))?,
            lpsaActions: actions.as_mut_ptr(),
        };

        // SAFETY: `svc.0` has SERVICE_CHANGE_CONFIG | SERVICE_START; `failure_actions` and the
        // `actions` array remain valid and pinned on the stack for the duration of the call.
        let ok = unsafe {
            ChangeServiceConfig2W(
                svc.0,
                SERVICE_CONFIG_FAILURE_ACTIONS,
                (&failure_actions as *const SERVICE_FAILURE_ACTIONSW).cast(),
            )
        };
        if ok == 0 {
            return Err(TinPackError::Win32(format!(
                "ChangeServiceConfig2W(failure_actions) for '{name}' failed with error {}",
                last_error()
            )));
        }
        Ok(())
    }

    pub(super) fn stop_service(name: &str, timeout_sec: u32) -> Result<()> {
        let scm = open_scm(SC_MANAGER_CONNECT)?;
        let name_w = to_wide_null(name);
        // SAFETY: `scm.0` is valid and `name_w` is null-terminated UTF-16.
        let raw_svc =
            unsafe { OpenServiceW(scm.0, name_w.as_ptr(), SERVICE_STOP | SERVICE_QUERY_STATUS) };
        if raw_svc.is_null() {
            let err = last_error();
            if err == ERROR_SERVICE_DOES_NOT_EXIST {
                return Ok(());
            }
            return Err(TinPackError::Win32(format!(
                "OpenServiceW('{name}') for stop failed with error {err}"
            )));
        }
        let svc = OwnedScHandle(raw_svc);

        if query_status_process(svc.0)?.dwCurrentState == SERVICE_STOPPED {
            return Ok(());
        }

        let mut control_status = SERVICE_STATUS {
            dwServiceType: 0,
            dwCurrentState: 0,
            dwControlsAccepted: 0,
            dwWin32ExitCode: 0,
            dwServiceSpecificExitCode: 0,
            dwCheckPoint: 0,
            dwWaitHint: 0,
        };
        // SAFETY: `svc.0` has SERVICE_STOP and `control_status` is a valid writable out-struct.
        let sent = unsafe { ControlService(svc.0, SERVICE_CONTROL_STOP, &mut control_status) };
        if sent == 0 {
            let err = last_error();
            if err == ERROR_SERVICE_NOT_ACTIVE {
                return Ok(());
            }
            return Err(TinPackError::Win32(format!(
                "ControlService(STOP) for '{name}' failed with error {err}"
            )));
        }

        let deadline = Instant::now() + Duration::from_secs(u64::from(timeout_sec));
        while Instant::now() < deadline {
            if query_status_process(svc.0)?.dwCurrentState == SERVICE_STOPPED {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(250));
        }

        Err(TinPackError::Win32(format!(
            "timed out waiting {timeout_sec}s for service '{name}' to stop"
        )))
    }

    pub(super) fn start_service(name: &str) -> Result<()> {
        let scm = open_scm(SC_MANAGER_CONNECT)?;
        let name_w = to_wide_null(name);
        // SAFETY: `scm.0` is valid and `name_w` is null-terminated UTF-16.
        let raw_svc =
            unsafe { OpenServiceW(scm.0, name_w.as_ptr(), SERVICE_START | SERVICE_QUERY_STATUS) };
        if raw_svc.is_null() {
            return Err(TinPackError::Win32(format!(
                "OpenServiceW('{name}') for start failed with error {}",
                last_error()
            )));
        }
        let svc = OwnedScHandle(raw_svc);

        // SAFETY: `svc.0` has SERVICE_START and zero arguments are passed with a null vector pointer.
        let ok = unsafe { StartServiceW(svc.0, 0, std::ptr::null()) };
        if ok == 0 {
            let err = last_error();
            if err == ERROR_SERVICE_ALREADY_RUNNING {
                return Ok(());
            }
            return Err(TinPackError::Win32(format!(
                "StartServiceW('{name}') failed with error {err}"
            )));
        }

        let deadline = Instant::now() + Duration::from_secs(30);
        while Instant::now() < deadline {
            let state = query_status_process(svc.0)?.dwCurrentState;
            if state == SERVICE_RUNNING {
                return Ok(());
            }
            if state == SERVICE_STOPPED {
                return Err(TinPackError::Win32(format!(
                    "service '{name}' stopped unexpectedly while starting"
                )));
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        Ok(())
    }

    pub(super) fn delete_service(name: &str) -> Result<()> {
        // Best-effort stop before marking the service for deletion; OpenServiceW/DeleteService
        // below will surface any real permission or SCM errors.
        if stop_service(name, 30).is_err() {
            // Proceed to DeleteService so pending-stop or non-stoppable services are marked deleted.
        }
        let scm = open_scm(SC_MANAGER_CONNECT)?;
        let name_w = to_wide_null(name);
        // SAFETY: `scm.0` is valid and `name_w` is null-terminated UTF-16.
        let raw_svc = unsafe { OpenServiceW(scm.0, name_w.as_ptr(), DELETE_ACCESS) };
        if raw_svc.is_null() {
            let err = last_error();
            if err == ERROR_SERVICE_DOES_NOT_EXIST {
                return Ok(());
            }
            return Err(TinPackError::Win32(format!(
                "OpenServiceW('{name}') for delete failed with error {err}"
            )));
        }
        let svc = OwnedScHandle(raw_svc);

        // SAFETY: `svc.0` is a valid service handle opened with DELETE access.
        let ok = unsafe { DeleteService(svc.0) };
        if ok == 0 {
            return Err(TinPackError::Win32(format!(
                "DeleteService('{name}') failed with error {}",
                last_error()
            )));
        }
        Ok(())
    }

    fn start_rm_session() -> Result<OwnedRmSession> {
        let mut session_handle: u32 = 0;
        let mut session_key = [0u16; (CCH_RM_SESSION_KEY as usize) + 1];
        // SAFETY: `session_handle` is a valid out-pointer and `session_key` has `CCH_RM_SESSION_KEY + 1`
        // UTF-16 code units as required by `RmStartSession`.
        let err = unsafe { RmStartSession(&mut session_handle, 0, session_key.as_mut_ptr()) };
        if err != ERROR_SUCCESS {
            return Err(TinPackError::Win32(format!(
                "RmStartSession failed with error {err}"
            )));
        }
        Ok(OwnedRmSession(session_handle))
    }

    fn register_rm_paths(session: u32, paths: &[PathBuf]) -> Result<()> {
        let wide_paths: Vec<Vec<u16>> = paths
            .iter()
            .map(|p| os_str_to_wide_null(p.as_os_str()))
            .collect();
        let ptrs: Vec<*const u16> = wide_paths.iter().map(|w| w.as_ptr()).collect();
        let file_count = u32::try_from(ptrs.len())
            .map_err(|_| TinPackError::Win32("too many paths for Restart Manager".to_owned()))?;
        // SAFETY: `session` is an active RM session; `ptrs` holds `file_count` pointers to
        // null-terminated UTF-16 buffers kept alive in `wide_paths` across this call.
        let err = unsafe {
            RmRegisterResources(
                session,
                file_count,
                ptrs.as_ptr(),
                0,
                std::ptr::null(),
                0,
                std::ptr::null(),
            )
        };
        if err != ERROR_SUCCESS {
            return Err(TinPackError::Win32(format!(
                "RmRegisterResources failed with error {err}"
            )));
        }
        Ok(())
    }

    pub(super) fn find_locking_processes(paths: &[PathBuf]) -> Result<Vec<LockedProcessInfo>> {
        if paths.is_empty() {
            return Ok(Vec::new());
        }
        let session = start_rm_session()?;
        register_rm_paths(session.0, paths)?;

        let mut needed: u32 = 0;
        let mut count: u32 = 0;
        let mut reboot_reasons: u32 = 0;
        let mut infos: Vec<RM_PROCESS_INFO> = Vec::new();

        for _ in 0..4 {
            let infos_ptr = if infos.is_empty() {
                std::ptr::null_mut()
            } else {
                infos.as_mut_ptr()
            };
            // SAFETY: `session.0` is valid; `needed`, `count`, and `reboot_reasons` are valid
            // out-pointers; `infos_ptr` points to `count` writable `RM_PROCESS_INFO` elements
            // (or null when `count == 0`).
            let err = unsafe {
                RmGetList(
                    session.0,
                    &mut needed,
                    &mut count,
                    infos_ptr,
                    &mut reboot_reasons,
                )
            };
            if err == ERROR_SUCCESS {
                let mut result = Vec::with_capacity(count as usize);
                for info in infos.iter().take(count as usize) {
                    result.push(LockedProcessInfo {
                        pid: info.Process.dwProcessId,
                        app_name: from_wide_nul(&info.strAppName),
                        service_short_name: from_wide_nul(&info.strServiceShortName),
                    });
                }
                return Ok(result);
            }
            if err == ERROR_MORE_DATA {
                // SAFETY: `RM_PROCESS_INFO` is a plain C POD struct of integers and fixed arrays,
                // so an all-zero bit pattern is valid.
                let zeroed: RM_PROCESS_INFO = unsafe { std::mem::zeroed() };
                infos = vec![zeroed; needed as usize];
                count = needed;
                continue;
            }
            return Err(TinPackError::Win32(format!(
                "RmGetList failed with error {err}"
            )));
        }

        Err(TinPackError::Win32(
            "RmGetList did not stabilize after 4 retries".to_owned(),
        ))
    }

    pub(super) fn shutdown_locking_processes(paths: &[PathBuf]) -> Result<()> {
        if paths.is_empty() {
            return Ok(());
        }
        let session = start_rm_session()?;
        register_rm_paths(session.0, paths)?;

        // Try graceful shutdown first, then fall back to forced shutdown.
        // SAFETY: `session.0` is a live Restart Manager session with registered resources.
        let graceful = unsafe { RmShutdown(session.0, 0, None) };
        if graceful == ERROR_SUCCESS {
            return Ok(());
        }
        // SAFETY: `session.0` is still valid; `RmForceShutdown` requests forced termination of
        // remaining registered locking processes.
        let forced = unsafe { RmShutdown(session.0, RmForceShutdown as u32, None) };
        if forced == ERROR_SUCCESS {
            return Ok(());
        }
        Err(TinPackError::Win32(format!(
            "RmShutdown failed (graceful={graceful}, forced={forced})"
        )))
    }

    pub(super) fn is_process_elevated() -> bool {
        let mut raw_token: HANDLE = std::ptr::null_mut();
        // SAFETY: `GetCurrentProcess()` returns the current process pseudo-handle; `raw_token` is
        // a valid writable out-pointer.
        let opened = unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut raw_token) };
        if opened == 0 || raw_token.is_null() {
            return false;
        }
        let token = OwnedHandle(raw_token);

        let mut elevation = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut return_len: u32 = 0;
        let Ok(info_len) = u32::try_from(std::mem::size_of::<TOKEN_ELEVATION>()) else {
            return false;
        };
        // SAFETY: `token.0` is a valid token handle with TOKEN_QUERY; `elevation` is writable
        // with exact size `info_len`, and `return_len` is a valid out-pointer.
        let ok = unsafe {
            GetTokenInformation(
                token.0,
                TokenElevation,
                (&mut elevation as *mut TOKEN_ELEVATION).cast(),
                info_len,
                &mut return_len,
            )
        };
        ok != 0 && elevation.TokenIsElevated != 0
    }

    pub(super) fn relaunch_elevated(exe_path: &Path, args: &[String]) -> Result<i32> {
        let verb_w = to_wide_null("runas");
        let file_w = os_str_to_wide_null(exe_path.as_os_str());
        let params_str = args
            .iter()
            .map(|a| quote_arg_windows(a))
            .collect::<Vec<_>>()
            .join(" ");
        let params_w = to_wide_null(&params_str);
        let cb_size = u32::try_from(std::mem::size_of::<SHELLEXECUTEINFOW>())
            .map_err(|_| TinPackError::Win32("SHELLEXECUTEINFOW size overflow".to_owned()))?;

        let mut info = SHELLEXECUTEINFOW {
            cbSize: cb_size,
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
            hwnd: std::ptr::null_mut(),
            lpVerb: verb_w.as_ptr(),
            lpFile: file_w.as_ptr(),
            lpParameters: if args.is_empty() {
                std::ptr::null()
            } else {
                params_w.as_ptr()
            },
            lpDirectory: std::ptr::null(),
            nShow: SW_SHOWNORMAL,
            hInstApp: std::ptr::null_mut(),
            lpIDList: std::ptr::null_mut(),
            lpClass: std::ptr::null(),
            hkeyClass: std::ptr::null_mut(),
            dwHotKey: 0,
            Anonymous: SHELLEXECUTEINFOW_0 {
                hIcon: std::ptr::null_mut(),
            },
            hProcess: std::ptr::null_mut(),
        };

        // SAFETY: All non-null string pointers in `info` point to null-terminated UTF-16 buffers
        // kept alive across `ShellExecuteExW`, and `cbSize` equals `size_of::<SHELLEXECUTEINFOW>()`.
        let ok = unsafe { ShellExecuteExW(&mut info) };
        if ok == 0 {
            return Err(TinPackError::Win32(format!(
                "ShellExecuteExW(runas) failed with error {}",
                last_error()
            )));
        }
        if info.hProcess.is_null() {
            return Err(TinPackError::Win32(
                "ShellExecuteExW(runas) did not return a process handle".to_owned(),
            ));
        }
        let proc_handle = OwnedHandle(info.hProcess);

        // SAFETY: `proc_handle.0` is a valid process handle returned by `ShellExecuteExW`.
        let wait_res = unsafe { WaitForSingleObject(proc_handle.0, INFINITE) };
        if wait_res != WAIT_OBJECT_0 {
            return Err(TinPackError::Win32(format!(
                "WaitForSingleObject on elevated process returned {wait_res} (error {})",
                last_error()
            )));
        }

        let mut exit_code: u32 = 0;
        // SAFETY: `proc_handle.0` is a valid signaled process handle and `exit_code` is writable.
        let got_code = unsafe { GetExitCodeProcess(proc_handle.0, &mut exit_code) };
        if got_code == 0 {
            return Err(TinPackError::Win32(format!(
                "GetExitCodeProcess failed with error {}",
                last_error()
            )));
        }
        Ok(exit_code as i32)
    }

    pub(super) fn launch_de_elevated(exe_path: &Path, args: &[String]) -> Result<()> {
        if is_process_elevated() && args.is_empty() {
            std::process::Command::new("explorer.exe")
                .arg(exe_path)
                .spawn()
                .map_err(|err| {
                    TinPackError::Win32(format!(
                        "failed to launch '{}' via explorer.exe: {err}",
                        exe_path.display()
                    ))
                })?;
            return Ok(());
        }
        std::process::Command::new(exe_path)
            .args(args)
            .spawn()
            .map_err(|err| {
                TinPackError::Win32(format!("failed to launch '{}': {err}", exe_path.display()))
            })?;
        Ok(())
    }

    pub(super) fn wait_for_pid_exit(pid: u32, timeout_ms: u32) {
        // SAFETY: `OpenProcess` takes only integer flags and a PID.
        let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, FALSE, pid) };
        if raw.is_null() {
            return;
        }
        let handle = OwnedHandle(raw);
        // SAFETY: `handle.0` is a valid process handle opened with PROCESS_SYNCHRONIZE.
        unsafe {
            WaitForSingleObject(handle.0, timeout_ms);
        }
    }

    pub(super) fn get_disk_free_bytes(path: &Path) -> Result<u64> {
        let mut candidate = path;
        while !candidate.exists() {
            match candidate.parent() {
                Some(parent) if !parent.as_os_str().is_empty() => candidate = parent,
                _ => {
                    return Err(TinPackError::Win32(format!(
                        "no existing ancestor directory found for '{}'",
                        path.display()
                    )));
                }
            }
        }
        let wide = os_str_to_wide_null(candidate.as_os_str());
        let mut free_bytes_to_caller: u64 = 0;
        // SAFETY: `wide` is a valid null-terminated UTF-16 directory path and
        // `free_bytes_to_caller` is a valid writable out-pointer.
        let ok = unsafe {
            GetDiskFreeSpaceExW(
                wide.as_ptr(),
                &mut free_bytes_to_caller,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        if ok == 0 {
            return Err(TinPackError::Win32(format!(
                "GetDiskFreeSpaceExW('{}') failed with error {}",
                candidate.display(),
                last_error()
            )));
        }
        Ok(free_bytes_to_caller)
    }

    pub(super) fn try_acquire_mutex(name: &str) -> Result<Option<SingleInstanceGuard>> {
        let wide = to_wide_null(name);
        // SAFETY: `wide` is a valid null-terminated UTF-16 mutex name; null security attributes
        // select default descriptor.
        let raw = unsafe { CreateMutexW(std::ptr::null(), FALSE, wide.as_ptr()) };
        let err = last_error();
        if raw.is_null() {
            return Err(TinPackError::Win32(format!(
                "CreateMutexW('{name}') failed with error {err}"
            )));
        }
        let handle = OwnedHandle(raw);
        if err == ERROR_ALREADY_EXISTS {
            return Ok(None);
        }
        Ok(Some(SingleInstanceGuard { _handle: handle }))
    }

    pub(super) fn get_primary_work_area() -> Option<WorkAreaRect> {
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `rect` is a valid writable `RECT` out-buffer for `SPI_GETWORKAREA`.
        let ok = unsafe {
            SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut rect as *mut RECT).cast(), 0)
        };
        if ok != 0 && rect.right > rect.left && rect.bottom > rect.top {
            Some(WorkAreaRect {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
            })
        } else {
            None
        }
    }

    pub(super) fn apply_rounded_window_region_by_title(title: &str, radius_px: i32) -> bool {
        let wide = to_wide_null(title);
        // SAFETY: Null class matches any window class; `wide` is null-terminated UTF-16.
        let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        if hwnd.is_null() {
            return false;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `hwnd` is a valid non-null window handle and `rect` is writable.
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            return false;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        if w <= 0 || h <= 0 {
            return false;
        }
        let r = radius_px.clamp(0, w.min(h) / 2);
        // SAFETY: Dimensions are positive; `CreateRoundRectRgn` returns null on failure.
        let hrgn = unsafe { CreateRoundRectRgn(0, 0, w + 1, h + 1, r * 2, r * 2) };
        if hrgn.is_null() {
            return false;
        }
        // SAFETY: `hwnd` and `hrgn` are valid; Windows owns `hrgn` only when `SetWindowRgn` succeeds.
        let applied = unsafe { SetWindowRgn(hwnd, hrgn, 1) };
        if applied == 0 {
            // SAFETY: `SetWindowRgn` failed so ownership of `hrgn` remains with us.
            unsafe {
                DeleteObject(hrgn);
            }
            return false;
        }
        true
    }

    pub(super) fn center_window_in_work_area_by_title(title: &str) -> bool {
        let Some(area) = get_primary_work_area() else {
            return false;
        };
        let wide = to_wide_null(title);
        // SAFETY: Null class matches any window class; `wide` is null-terminated UTF-16.
        let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        if hwnd.is_null() {
            return false;
        }
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        // SAFETY: `hwnd` is a valid non-null window handle and `rect` is writable.
        if unsafe { GetWindowRect(hwnd, &mut rect) } == 0 {
            return false;
        }
        let w = rect.right - rect.left;
        let h = rect.bottom - rect.top;
        let area_w = area.right - area.left;
        let area_h = area.bottom - area.top;
        let cx = area.left + (area_w - w) / 2;
        let cy = area.top + (area_h - h) / 2;
        // SAFETY: `hwnd` is valid; `SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE` ignores size/z-order.
        unsafe {
            SetWindowPos(
                hwnd,
                std::ptr::null_mut(),
                cx,
                cy,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            ) != 0
        }
    }

    pub(super) fn set_window_topmost_by_title(title: &str, topmost: bool) -> bool {
        let wide = to_wide_null(title);
        // SAFETY: Null class matches any window class; `wide` is null-terminated UTF-16.
        let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        if hwnd.is_null() {
            return false;
        }
        let insert_after = if topmost {
            HWND_TOPMOST
        } else {
            HWND_NOTOPMOST
        };
        // SAFETY: `hwnd` is valid; `SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE` ignores pos/size.
        unsafe {
            SetWindowPos(
                hwnd,
                insert_after,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            ) != 0
        }
    }

    pub(super) fn bring_window_to_front_by_title(title: &str) -> bool {
        let wide = to_wide_null(title);
        // SAFETY: Null class matches any window class; `wide` is null-terminated UTF-16.
        let hwnd = unsafe { FindWindowW(std::ptr::null(), wide.as_ptr()) };
        if hwnd.is_null() {
            return false;
        }
        // SAFETY: `hwnd` is a valid non-null window handle returned by `FindWindowW`.
        unsafe {
            if IsIconic(hwnd) != 0 {
                ShowWindow(hwnd, SW_RESTORE);
            } else {
                ShowWindow(hwnd, SW_SHOW);
            }
            SetForegroundWindow(hwnd) != 0
        }
    }

    pub(super) fn attach_parent_console_if_needed() {
        // SAFETY: `GetStdHandle` takes a standard handle selector constant and has no memory
        // preconditions; returned handles are inspected for null / INVALID_HANDLE_VALUE only.
        let (out_h, err_h) = unsafe {
            (
                GetStdHandle(STD_OUTPUT_HANDLE),
                GetStdHandle(STD_ERROR_HANDLE),
            )
        };
        let out_missing = out_h.is_null() || out_h == INVALID_HANDLE_VALUE;
        let err_missing = err_h.is_null() || err_h == INVALID_HANDLE_VALUE;
        if out_missing && err_missing {
            // SAFETY: Attaching to the parent console is safe when neither stdout nor stderr is
            // already bound to a pipe/file handle; failure simply means no parent console exists.
            let _attached = unsafe { AttachConsole(ATTACH_PARENT_PROCESS) };
        }
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    use super::{
        LockedProcessInfo, RegHive, RegValue, ServiceConfig, ServiceState, SingleInstanceGuard,
        WorkAreaRect,
    };
    use crate::error::{Result, TinPackError};

    fn unsupported(op: &str) -> TinPackError {
        TinPackError::Win32(format!("{op} is only supported on Windows"))
    }

    pub(super) fn reg_read(_hive: RegHive, _path: &str, _name: &str) -> Result<Option<RegValue>> {
        Err(unsupported("reg_read"))
    }

    pub(super) fn reg_write(
        _hive: RegHive,
        _path: &str,
        _name: &str,
        _value: &RegValue,
    ) -> Result<()> {
        Err(unsupported("reg_write"))
    }

    pub(super) fn reg_delete_value(_hive: RegHive, _path: &str, _name: &str) -> Result<()> {
        Err(unsupported("reg_delete_value"))
    }

    pub(super) fn reg_delete_tree(_hive: RegHive, _path: &str) -> Result<()> {
        Err(unsupported("reg_delete_tree"))
    }

    pub(super) fn broadcast_env_change() -> Result<()> {
        Err(unsupported("broadcast_env_change"))
    }

    pub(super) fn query_service_state(_name: &str) -> Result<ServiceState> {
        Err(unsupported("query_service_state"))
    }

    pub(super) fn install_or_update_service(_cfg: &ServiceConfig) -> Result<()> {
        Err(unsupported("install_or_update_service"))
    }

    pub(super) fn configure_service_failure_recovery(_name: &str) -> Result<()> {
        Err(unsupported("configure_service_failure_recovery"))
    }

    pub(super) fn stop_service(_name: &str, _timeout_sec: u32) -> Result<()> {
        Err(unsupported("stop_service"))
    }

    pub(super) fn start_service(_name: &str) -> Result<()> {
        Err(unsupported("start_service"))
    }

    pub(super) fn delete_service(_name: &str) -> Result<()> {
        Err(unsupported("delete_service"))
    }

    pub(super) fn find_locking_processes(_paths: &[PathBuf]) -> Result<Vec<LockedProcessInfo>> {
        Err(unsupported("find_locking_processes"))
    }

    pub(super) fn shutdown_locking_processes(_paths: &[PathBuf]) -> Result<()> {
        Err(unsupported("shutdown_locking_processes"))
    }

    pub(super) fn is_process_elevated() -> bool {
        false
    }

    pub(super) fn relaunch_elevated(_exe_path: &Path, _args: &[String]) -> Result<i32> {
        Err(unsupported("relaunch_elevated"))
    }

    pub(super) fn launch_de_elevated(_exe_path: &Path, _args: &[String]) -> Result<()> {
        Err(unsupported("launch_de_elevated"))
    }

    pub(super) fn wait_for_pid_exit(_pid: u32, _timeout_ms: u32) {}

    pub(super) fn get_disk_free_bytes(_path: &Path) -> Result<u64> {
        Err(unsupported("get_disk_free_bytes"))
    }

    pub(super) fn try_acquire_mutex(_name: &str) -> Result<Option<SingleInstanceGuard>> {
        Ok(Some(SingleInstanceGuard { _marker: () }))
    }

    pub(super) fn get_primary_work_area() -> Option<WorkAreaRect> {
        None
    }

    pub(super) fn apply_rounded_window_region_by_title(_title: &str, _radius_px: i32) -> bool {
        false
    }

    pub(super) fn center_window_in_work_area_by_title(_title: &str) -> bool {
        false
    }

    pub(super) fn set_window_topmost_by_title(_title: &str, _topmost: bool) -> bool {
        false
    }

    pub(super) fn bring_window_to_front_by_title(_title: &str) -> bool {
        false
    }

    pub(super) fn attach_parent_console_if_needed() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn create_shortcut_lnk_writes_valid_header_and_clsid() {
        let dir = tempfile::tempdir().unwrap();
        let lnk_path = dir.path().join("sub").join("TinPack Test.lnk");
        let target = Path::new(r"C:\Program Files\Example\App.exe");
        let working_dir = Path::new(r"C:\Program Files\Example");

        create_shortcut_lnk(
            &lnk_path,
            target,
            "--mode test",
            working_dir,
            Some(target),
            "TinPack shortcut 한글 설명",
        )
        .unwrap();

        let bytes = std::fs::read(&lnk_path).unwrap();
        assert!(bytes.len() > 76);
        assert_eq!(bytes[0], 0x4C);
        assert_eq!(&bytes[0..4], &0x4Cu32.to_le_bytes());
        assert_eq!(
            &bytes[4..20],
            &[
                0x01, 0x14, 0x02, 0x00, 0x00, 0x00, 0x00, 0x00, 0xC0, 0x00, 0x00, 0x00, 0x00, 0x00,
                0x00, 0x46,
            ]
        );
        // TerminalBlock at the end is 4 zero bytes.
        assert_eq!(&bytes[bytes.len() - 4..], &[0, 0, 0, 0]);
    }

    #[cfg(windows)]
    #[test]
    fn registry_roundtrip_sz_dword_multisz_and_delete_tree() {
        let pid = std::process::id();
        let key_path = format!(r"Software\TinPackTest_win32_{pid}");

        // Clean up any leftover state from a previous aborted run.
        reg_delete_tree(RegHive::Hkcu, &key_path).unwrap();

        let sz = RegValue::Sz("hello 한글".to_owned());
        reg_write(RegHive::Hkcu, &key_path, "TestSz", &sz).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &key_path, "TestSz").unwrap(),
            Some(sz)
        );

        let expand = RegValue::ExpandSz(r"%SystemRoot%\System32".to_owned());
        reg_write(RegHive::Hkcu, &key_path, "TestExpand", &expand).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &key_path, "TestExpand").unwrap(),
            Some(expand)
        );

        let dword = RegValue::Dword(0x1234_5678);
        reg_write(RegHive::Hkcu, &key_path, "TestDword", &dword).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &key_path, "TestDword").unwrap(),
            Some(dword)
        );

        let multi = RegValue::MultiSz(vec![
            "alpha".to_owned(),
            "beta".to_owned(),
            "감마".to_owned(),
        ]);
        reg_write(RegHive::Hkcu, &key_path, "TestMulti", &multi).unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &key_path, "TestMulti").unwrap(),
            Some(multi)
        );

        reg_delete_value(RegHive::Hkcu, &key_path, "TestDword").unwrap();
        assert_eq!(
            reg_read(RegHive::Hkcu, &key_path, "TestDword").unwrap(),
            None
        );
        // Deleting missing value is idempotent.
        reg_delete_value(RegHive::Hkcu, &key_path, "TestDword").unwrap();

        reg_delete_tree(RegHive::Hkcu, &key_path).unwrap();
        assert_eq!(reg_read(RegHive::Hkcu, &key_path, "TestSz").unwrap(), None);
        // Deleting missing tree is idempotent.
        reg_delete_tree(RegHive::Hkcu, &key_path).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn get_disk_free_bytes_positive_for_temp_and_nonexistent_child() {
        let temp = std::env::temp_dir();
        assert!(get_disk_free_bytes(&temp).unwrap() > 0);
        let nested = temp
            .join("tinpack_nonexistent_a")
            .join("tinpack_nonexistent_b");
        assert!(get_disk_free_bytes(&nested).unwrap() > 0);
    }

    #[cfg(windows)]
    #[test]
    fn windows_build_number_is_positive() {
        assert!(get_windows_build_number() > 0);
    }

    #[cfg(windows)]
    #[test]
    fn single_instance_guard_blocks_duplicate_and_releases_on_drop() {
        let mutex_name = format!(r"Local\TinPackUnitTest_{}", std::process::id());
        let first = SingleInstanceGuard::try_acquire(&mutex_name).unwrap();
        assert!(first.is_some());

        let second = SingleInstanceGuard::try_acquire(&mutex_name).unwrap();
        assert!(second.is_none());

        drop(first);

        let third = SingleInstanceGuard::try_acquire(&mutex_name).unwrap();
        assert!(third.is_some());
    }

    #[cfg(windows)]
    #[test]
    fn find_locking_processes_on_fresh_temp_file_succeeds() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("unlocked.txt");
        std::fs::write(&file, b"hello").unwrap();
        let locked = find_locking_processes(&[file]).unwrap();
        assert!(locked.is_empty());
    }
}
