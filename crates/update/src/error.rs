//! Unified error type for `tinpack-update`.

use std::path::PathBuf;

/// Errors produced by Ed25519 verification, feed transport, delta patching, or update application.
#[derive(Debug, thiserror::Error)]
pub enum UpdateError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },

    #[error("core error: {0}")]
    Core(#[from] tinpack_core::TinPackError),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Ed25519 signature verification failed: {0}")]
    SignatureInvalid(String),

    #[error("invalid Ed25519 key material: {0}")]
    KeyInvalid(String),

    #[error("base file hash mismatch for '{rel_path}': expected {expected}, got {actual}")]
    BaseHashMismatch {
        rel_path: String,
        expected: String,
        actual: String,
    },

    #[error("integrity mismatch ({context}): expected {expected}, got {actual}")]
    IntegrityMismatch {
        context: String,
        expected: String,
        actual: String,
    },

    #[error("app_id mismatch: installed '{expected}', update '{actual}'")]
    AppIdMismatch { expected: String, actual: String },

    #[error("downgrade refused: installed {current} is newer than target {target}")]
    DowngradeRefused { current: String, target: String },

    #[error("invalid semver version '{raw}': {reason}")]
    InvalidVersion { raw: String, reason: String },

    #[error("feed error: {0}")]
    FeedError(String),

    #[error("delta archive error: {0}")]
    DeltaError(String),

    #[error("unsafe path rejected: {0}")]
    UnsafePath(String),

    #[error("no install-receipt.json found in {0}")]
    ReceiptNotFound(PathBuf),

    #[error("missing update configuration: {0}")]
    MissingConfig(String),

    #[error("staged update metadata not found at {0}")]
    StagedNotFound(PathBuf),

    #[error("process locking target files: {0}")]
    ProcessLocked(String),

    #[error("no backup snapshot available in {0}")]
    NoBackupAvailable(PathBuf),

    #[error("transport error: {0}")]
    Transport(String),
}

/// Convenience result alias for `tinpack-update`.
pub type Result<T> = std::result::Result<T, UpdateError>;

impl UpdateError {
    /// Wrap a `std::io::Error` with its associated path for clearer diagnostics.
    pub fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
