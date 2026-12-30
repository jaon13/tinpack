//! Signed static-feed and `bsdiff+zstd` delta auto-update library for TinPack.

pub mod coordinator;
pub mod crypto;
pub mod delta;
pub mod error;
pub mod feed;
pub mod transport;

pub use coordinator::{
    ApplyOptions, ApplyOutcome, CheckResult, DiffTarget, STAGED_FILES_SUBDIR, STAGED_META_FILENAME,
    STAGING_DIR_NAME, StagedUpdateMeta, apply_update, check_feed, check_installer_exe, diff_update,
    rollback_last, stage_update,
};
pub use crypto::{
    KeypairB64, RELEASE_KEY_FILENAME, RELEASE_PUB_FILENAME, generate_keypair, load_key_b64,
    sign_bytes, verify_signature, write_keypair_files,
};
pub use delta::{
    apply_delta_to_staging, create_delta_archive, create_full_archive, extract_full_to_staging,
    inspect_delta_manifest,
};
pub use error::{Result, UpdateError};
pub use feed::{
    DELTA_ALGO_BSDIFF_ZSTD, DELTA_MANIFEST_FILENAME, DeltaArtifact, DeltaFileOp, DeltaManifest,
    FEED_FILENAME, FEED_SCHEMA_VERSION, FEED_SIG_FILENAME, ReleaseArtifact, ReleaseFeed,
    utc_now_rfc3339,
};
pub use transport::{FeedSource, fetch_artifact_bytes, fetch_verified_feed};
