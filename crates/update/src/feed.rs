//! Static release feed (`releases.json`) and delta archive manifest (`delta-manifest.json`).

use serde::{Deserialize, Serialize};
use tinpack_core::logging::now_unix;

use crate::error::{Result, UpdateError};

/// Current schema version for `releases.json` and `delta-manifest.json`.
pub const FEED_SCHEMA_VERSION: u32 = 1;
/// Canonical feed filename inside a static update directory or URL.
pub const FEED_FILENAME: &str = "releases.json";
/// Canonical detached Ed25519 signature filename paired with [`FEED_FILENAME`].
pub const FEED_SIG_FILENAME: &str = "releases.json.sig";
/// Algorithm identifier for TinPack `bsdiff+zstd` delta archives.
pub const DELTA_ALGO_BSDIFF_ZSTD: &str = "bsdiff+zstd";
/// Internal manifest filename placed at the root of every delta archive.
pub const DELTA_MANIFEST_FILENAME: &str = "delta-manifest.json";

/// Full release archive descriptor inside `releases.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseArtifact {
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Delta patch archive descriptor targeting a specific previous version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeltaArtifact {
    pub from_version: String,
    pub algo: String,
    pub url: String,
    pub sha256: String,
    pub size: u64,
}

/// Signed static release feed matching `SPEC.md §9.1`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseFeed {
    pub schema_version: u32,
    pub app_id: String,
    pub channel: String,
    pub latest_version: String,
    pub published_at_utc: String,
    #[serde(default)]
    pub min_supported_version: String,
    #[serde(default)]
    pub notes_ko: String,
    #[serde(default)]
    pub notes_en: String,
    pub full: ReleaseArtifact,
    #[serde(default)]
    pub deltas: Vec<DeltaArtifact>,
}

impl ReleaseFeed {
    /// Validate required feed metadata and semver formatting.
    pub fn validate(&self) -> Result<()> {
        if self.schema_version != FEED_SCHEMA_VERSION {
            return Err(UpdateError::FeedError(format!(
                "unsupported feed schema_version {}",
                self.schema_version
            )));
        }
        if self.app_id.trim().is_empty() {
            return Err(UpdateError::FeedError(
                "feed app_id must not be empty".to_owned(),
            ));
        }
        semver::Version::parse(&self.latest_version).map_err(|e| UpdateError::InvalidVersion {
            raw: self.latest_version.clone(),
            reason: e.to_string(),
        })?;
        if self.full.url.trim().is_empty() {
            return Err(UpdateError::FeedError(
                "feed full.url must not be empty".to_owned(),
            ));
        }
        if self.full.sha256.trim().is_empty() {
            return Err(UpdateError::FeedError(
                "feed full.sha256 must not be empty".to_owned(),
            ));
        }
        Ok(())
    }

    /// Return a compatible `bsdiff+zstd` delta artifact matching `from_version`, if present.
    #[must_use]
    pub fn find_delta_for(&self, from_version: &str) -> Option<&DeltaArtifact> {
        self.deltas
            .iter()
            .find(|d| d.from_version == from_version && d.algo == DELTA_ALGO_BSDIFF_ZSTD)
    }
}

/// Per-file operation recorded in `delta-manifest.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DeltaFileOp {
    Added {
        rel_path: String,
        archive_path: String,
        new_sha256: String,
        size: u64,
    },
    Patched {
        rel_path: String,
        patch_path: String,
        old_sha256: String,
        new_sha256: String,
        size: u64,
    },
    Deleted {
        rel_path: String,
        old_sha256: String,
    },
    Unchanged {
        rel_path: String,
        sha256: String,
        size: u64,
    },
}

/// Manifest embedded as `delta-manifest.json` inside every TinPack delta archive.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeltaManifest {
    pub schema_version: u32,
    pub from_version: String,
    pub to_version: String,
    pub algo: String,
    pub files: Vec<DeltaFileOp>,
}

/// Format the current UTC Unix timestamp as an ISO-8601 / RFC 3339 string (`YYYY-MM-DDTHH:MM:SSZ`).
#[must_use]
pub fn utc_now_rfc3339() -> String {
    unix_to_rfc3339(now_unix())
}

fn unix_to_rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let sod = secs % 86_400;
    let hour = sod / 3_600;
    let minute = (sod % 3_600) / 60;
    let second = sod % 60;

    // Howard Hinnant's civil_from_days algorithm.
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = (yoe as i64) + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    format!("{year:04}-{m:02}-{d:02}T{hour:02}:{minute:02}:{second:02}Z")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unix_to_rfc3339_formats_epoch_and_known_date() {
        assert_eq!(unix_to_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(unix_to_rfc3339(1_700_000_000), "2023-11-14T22:13:20Z");
    }

    #[test]
    fn parses_spec_release_feed_json() {
        let raw = r#"{
            "schema_version": 1,
            "app_id": "com.example.myproduct",
            "channel": "stable",
            "latest_version": "1.5.0",
            "published_at_utc": "2027-01-10T06:00:00Z",
            "min_supported_version": "1.0.0",
            "notes_ko": "센서 통신 안정화",
            "notes_en": "Improved sensor stability",
            "full": {
                "url": "1.5.0/MyProduct-1.5.0-full.tar.zst",
                "sha256": "abc123",
                "size": 48234496
            },
            "deltas": [
                {
                    "from_version": "1.4.0",
                    "algo": "bsdiff+zstd",
                    "url": "1.5.0/delta-1.4.0-to-1.5.0.tar.zst",
                    "sha256": "def456",
                    "size": 1945600
                }
            ]
        }"#;
        let feed: ReleaseFeed = serde_json::from_str(raw).unwrap();
        feed.validate().unwrap();
        assert!(feed.find_delta_for("1.4.0").is_some());
        assert!(feed.find_delta_for("1.3.0").is_none());
    }
}
