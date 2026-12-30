//! Unified error type for `tinpack-core`.

use std::path::PathBuf;

/// Errors produced by TinPack manifest parsing, container reading, archiving, or transactions.
#[derive(Debug, thiserror::Error)]
pub enum TinPackError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("manifest parse error: {0}")]
    ManifestParse(String),

    #[error("manifest validation error: {0}")]
    ManifestInvalid(String),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("invalid PE header: {0}")]
    InvalidPe(String),

    #[error("invalid container footer: {0}")]
    InvalidFooter(String),

    #[error("payload integrity check failed: expected {expected}, got {actual}")]
    IntegrityMismatch { expected: String, actual: String },

    #[error("unsafe archive path rejected: {0}")]
    UnsafePath(String),

    #[error("unsupported archive entry type for {0}")]
    UnsupportedEntry(String),

    #[error("installed version {installed} is newer than package version {target}")]
    HigherVersionInstalled { installed: String, target: String },

    #[error("invalid semver version '{0}': {1}")]
    InvalidVersion(String, String),

    #[error("no install-receipt.json found in {0}")]
    ReceiptNotFound(PathBuf),

    #[error("action '{action_id}' failed: {message}")]
    ActionFailed { action_id: String, message: String },

    #[error("invalid CLI argument: {0}")]
    InvalidArg(String),

    #[error("config merge error: {0}")]
    ConfigMerge(String),

    #[error("database migration error: {0}")]
    DbMigration(String),

    #[error("backup error: {0}")]
    Backup(String),

    #[error("win32 error: {0}")]
    Win32(String),

    #[error("signing error: {0}")]
    Signing(String),

    #[error(
        "insufficient disk space: required {required_bytes} bytes, available {available_bytes} bytes"
    )]
    DiskSpace {
        required_bytes: u64,
        available_bytes: u64,
    },

    #[error("process locking target files: {0}")]
    ProcessLocked(String),

    #[error("hook for phase '{phase}' failed with exit code {exit_code}")]
    HookFailed { phase: String, exit_code: i32 },

    #[error("prerequisite '{id}' failed: {message}")]
    PrerequisiteFailed { id: String, message: String },

    #[error("another installer instance is already running: {0}")]
    AlreadyRunning(String),

    #[error("unsupported OS build: requires {min_build} or newer, current is {current_build}")]
    UnsupportedOs { min_build: u32, current_build: u32 },
}

/// Convenience result alias for TinPack core operations.
pub type Result<T> = std::result::Result<T, TinPackError>;

impl TinPackError {
    /// Wrap a `std::io::Error` with its associated path for clearer diagnostics.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
