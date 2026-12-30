//! Static update feed transport supporting local paths, `file://`, Windows UNC shares, and HTTP(S).

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use tinpack_core::archive::validate_safe_rel_path;

use crate::crypto::verify_signature;
use crate::error::{Result, UpdateError};
use crate::feed::{FEED_FILENAME, FEED_SIG_FILENAME, ReleaseFeed};

/// Maximum artifact size accepted over HTTP(S) (512 MiB).
const MAX_HTTP_ARTIFACT_BYTES: u64 = 512 * 1024 * 1024;
/// Maximum metadata size (`releases.json` / `.sig`) accepted over HTTP(S) (4 MiB).
const MAX_HTTP_META_BYTES: u64 = 4 * 1024 * 1024;

/// Source location hosting `releases.json`, `releases.json.sig`, and update archives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeedSource {
    LocalDir(PathBuf),
    Http(String),
}

impl FeedSource {
    /// Parse a local directory, Windows `\\UNC\share`, `file://`, or `http(s)://` feed URI.
    pub fn parse(raw: &str) -> Result<Self> {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            return Err(UpdateError::FeedError(
                "feed source must not be empty".to_owned(),
            ));
        }

        let lower = trimmed.to_ascii_lowercase();
        if lower.starts_with("http://") || lower.starts_with("https://") {
            let no_slash = trimmed.trim_end_matches('/');
            let base = strip_feed_filename_suffix(no_slash);
            return Ok(Self::Http(base.to_owned()));
        }

        if lower.starts_with("file://") {
            let path = parse_file_uri(trimmed)?;
            return Ok(Self::LocalDir(normalize_local_base(path)));
        }

        Ok(Self::LocalDir(normalize_local_base(PathBuf::from(trimmed))))
    }
}

/// Fetch `releases.json` and `releases.json.sig`, verify Ed25519 BEFORE parsing JSON, and validate.
pub fn fetch_verified_feed(source: &FeedSource, public_key_b64: &str) -> Result<ReleaseFeed> {
    let feed_bytes = fetch_raw(source, FEED_FILENAME, MAX_HTTP_META_BYTES)?;
    let sig_bytes = fetch_raw(source, FEED_SIG_FILENAME, MAX_HTTP_META_BYTES)?;
    let sig_str = std::str::from_utf8(&sig_bytes).map_err(|e| {
        UpdateError::SignatureInvalid(format!("{FEED_SIG_FILENAME} is not valid UTF-8: {e}"))
    })?;

    // Mandatory security invariant: verify Ed25519 signature BEFORE parsing/trusting JSON.
    verify_signature(public_key_b64, &feed_bytes, sig_str)?;

    let feed: ReleaseFeed = serde_json::from_slice(&feed_bytes)?;
    feed.validate()?;
    Ok(feed)
}

/// Fetch a release artifact (`full.url` or `delta.url`) relative to `source`.
pub fn fetch_artifact_bytes(source: &FeedSource, rel_url: &str) -> Result<Vec<u8>> {
    fetch_raw(source, rel_url, MAX_HTTP_ARTIFACT_BYTES)
}

fn fetch_raw(source: &FeedSource, rel_url: &str, max_bytes: u64) -> Result<Vec<u8>> {
    match source {
        FeedSource::LocalDir(dir) => {
            let safe_rel = validate_safe_rel_path(rel_url)
                .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
            let path = dir.join(safe_rel);
            fs::read(&path).map_err(|e| UpdateError::io(&path, e))
        }
        FeedSource::Http(base_url) => {
            let url = resolve_http_url(base_url, rel_url)?;
            let agent = ureq::Agent::config_builder()
                .timeout_global(Some(Duration::from_secs(120)))
                .build()
                .new_agent();
            let mut response = agent
                .get(&url)
                .call()
                .map_err(|e| UpdateError::Transport(format!("GET {url} failed: {e}")))?;
            response
                .body_mut()
                .with_config()
                .limit(max_bytes)
                .read_to_vec()
                .map_err(|e| UpdateError::Transport(format!("reading {url} failed: {e}")))
        }
    }
}

fn resolve_http_url(base_url: &str, rel_url: &str) -> Result<String> {
    let trimmed = rel_url.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Ok(trimmed.to_owned());
    }
    if trimmed.is_empty() || trimmed.contains("..") {
        return Err(UpdateError::UnsafePath(format!(
            "unsafe artifact URL '{rel_url}'"
        )));
    }
    let clean_base = base_url.trim_end_matches('/');
    let clean_rel = trimmed.trim_start_matches('/');
    Ok(format!("{clean_base}/{clean_rel}"))
}

fn strip_feed_filename_suffix(url: &str) -> &str {
    let lower = url.to_ascii_lowercase();
    let suffix = format!("/{FEED_FILENAME}");
    if lower.ends_with(&suffix) {
        &url[..url.len() - suffix.len()]
    } else {
        url
    }
}

fn normalize_local_base(path: PathBuf) -> PathBuf {
    if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|n| n.eq_ignore_ascii_case(FEED_FILENAME))
        && let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        return parent.to_path_buf();
    }
    path
}

fn parse_file_uri(uri: &str) -> Result<PathBuf> {
    // Handle `file:///C:/path`, `file:///tmp/path`, and `file://server/share/path`.
    let rest = uri
        .get(7..)
        .ok_or_else(|| UpdateError::FeedError(format!("invalid file URI '{uri}'")))?;
    let decoded = percent_decode(rest)?;

    if let Some(local) = decoded.strip_prefix('/') {
        // Windows drive letter form: `/C:/dir/...`
        let bytes = local.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Ok(PathBuf::from(local.replace('/', "\\")));
        }
        // Unix absolute path form: `/tmp/...`
        return Ok(PathBuf::from(decoded));
    }

    // Authority present: `file://localhost/C:/dir` or `file://server/share/dir`.
    if let Some(after_local) = decoded
        .strip_prefix("localhost/")
        .or_else(|| decoded.strip_prefix("LOCALHOST/"))
    {
        let bytes = after_local.as_bytes();
        if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
            return Ok(PathBuf::from(after_local.replace('/', "\\")));
        }
        return Ok(PathBuf::from(format!("/{after_local}")));
    }

    // UNC share: `file://server/share/dir` -> `\\server\share\dir`
    let unc = format!(r"\\{}", decoded.replace('/', "\\"));
    Ok(PathBuf::from(unc))
}

fn percent_decode(input: &str) -> Result<String> {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            if i + 2 >= bytes.len() {
                return Err(UpdateError::FeedError(format!(
                    "truncated percent-encoding in URI '{input}'"
                )));
            }
            let hex_pair = std::str::from_utf8(&bytes[i + 1..i + 3]).map_err(|_| {
                UpdateError::FeedError(format!("invalid percent-encoding in URI '{input}'"))
            })?;
            let byte = u8::from_str_radix(hex_pair, 16).map_err(|_| {
                UpdateError::FeedError(format!("invalid hex escape '%{hex_pair}' in URI"))
            })?;
            out.push(byte);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out)
        .map_err(|e| UpdateError::FeedError(format!("non-UTF-8 file URI path: {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::{sign_bytes, write_keypair_files};
    use crate::feed::{FEED_SCHEMA_VERSION, ReleaseArtifact};

    #[test]
    fn parses_various_feed_source_forms() {
        assert_eq!(
            FeedSource::parse("https://updates.example.com/app/releases.json").unwrap(),
            FeedSource::Http("https://updates.example.com/app".to_owned())
        );
        assert_eq!(
            FeedSource::parse("file:///E:/updates/my%20app").unwrap(),
            FeedSource::LocalDir(PathBuf::from(r"E:\updates\my app"))
        );
        assert_eq!(
            FeedSource::parse("file://nas/share/updates").unwrap(),
            FeedSource::LocalDir(PathBuf::from(r"\\nas\share\updates"))
        );
        assert_eq!(
            FeedSource::parse(r"\\nas\share\updates").unwrap(),
            FeedSource::LocalDir(PathBuf::from(r"\\nas\share\updates"))
        );
    }

    #[test]
    fn fetches_verified_feed_and_rejects_tampered_json() {
        let tmp = tempfile::tempdir().unwrap();
        let feed_dir = tmp.path().join("feed");
        fs::create_dir_all(&feed_dir).unwrap();
        let (pair, _, _) = write_keypair_files(&tmp.path().join("keys")).unwrap();

        let feed = ReleaseFeed {
            schema_version: FEED_SCHEMA_VERSION,
            app_id: "com.example.demo".to_owned(),
            channel: "stable".to_owned(),
            latest_version: "1.2.0".to_owned(),
            published_at_utc: "2027-01-10T06:00:00Z".to_owned(),
            min_supported_version: "1.0.0".to_owned(),
            notes_ko: "개선".to_owned(),
            notes_en: "Improvements".to_owned(),
            full: ReleaseArtifact {
                url: "1.2.0/full.tar.zst".to_owned(),
                sha256: "abc".to_owned(),
                size: 12,
            },
            deltas: Vec::new(),
        };
        let feed_bytes = serde_json::to_vec_pretty(&feed).unwrap();
        let sig = sign_bytes(&pair.secret_b64, &feed_bytes).unwrap();
        fs::write(feed_dir.join(FEED_FILENAME), &feed_bytes).unwrap();
        fs::write(feed_dir.join(FEED_SIG_FILENAME), &sig).unwrap();

        // Works via raw path and via file:// URI.
        let src_dir = FeedSource::parse(&feed_dir.to_string_lossy()).unwrap();
        let fetched = fetch_verified_feed(&src_dir, &pair.public_b64).unwrap();
        assert_eq!(fetched.latest_version, "1.2.0");

        let file_uri = format!(
            "file:///{}",
            feed_dir
                .to_string_lossy()
                .replace('\\', "/")
                .replace(' ', "%20")
        );
        let src_uri = FeedSource::parse(&file_uri).unwrap();
        let fetched_uri = fetch_verified_feed(&src_uri, &pair.public_b64).unwrap();
        assert_eq!(fetched_uri.app_id, "com.example.demo");

        // Tamper JSON bytes (even invalid JSON!) -> signature MUST fail BEFORE JSON parse.
        fs::write(feed_dir.join(FEED_FILENAME), b"not-even-json").unwrap();
        let err = fetch_verified_feed(&src_dir, &pair.public_b64).unwrap_err();
        assert!(matches!(err, UpdateError::SignatureInvalid(_)));
    }
}
