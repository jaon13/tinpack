//! MSI-compatible exit codes shared by `tinpack-stub.exe` and `tinpack-updater.exe`.

/// Standard Windows Installer (MSI) compatible exit codes.
pub mod exit_code {
    /// Operation completed successfully.
    pub const SUCCESS: i32 = 0;
    /// Operation was cancelled by the user (rollback completed).
    pub const USER_CANCELLED: i32 = 1602;
    /// Fatal error during installation or maintenance (rollback completed).
    pub const FATAL_ERROR: i32 = 1603;
    /// Another installation instance is already running.
    pub const ANOTHER_INSTALL_IN_PROGRESS: i32 = 1618;
    /// A newer version is already installed and downgrades are disallowed.
    pub const HIGHER_VERSION_INSTALLED: i32 = 1638;
    /// Operation succeeded; a system reboot is required to complete changes.
    pub const SUCCESS_REBOOT_REQUIRED: i32 = 3010;
}
