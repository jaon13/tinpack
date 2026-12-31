//! `bsdiff+zstd` delta archive creation, full archive packaging, and safe staging extraction.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Cursor, Read, Write};
use std::path::{Path, PathBuf};

use sha2::{Digest, Sha256};
use tar::{Archive, Builder, EntryType, Header};
use tinpack_core::archive::{normalize_rel_key, validate_safe_rel_path};
use tinpack_core::receipt::{RECEIPT_FILENAME, sha256_file as core_sha256_file};

use crate::error::{Result, UpdateError};
use crate::feed::{
    DELTA_ALGO_BSDIFF_ZSTD, DELTA_MANIFEST_FILENAME, DeltaFileOp, DeltaManifest,
    FEED_SCHEMA_VERSION,
};

const ADDED_PREFIX: &str = "added/";
const PATCHES_PREFIX: &str = "patches/";
const UNPACK_TEMP_SUBDIR: &str = ".tinpack-delta-unpack";

/// Compute lowercase hex SHA-256 digest of a byte slice.
#[must_use]
pub fn sha256_bytes(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Compute lowercase hex SHA-256 digest of a file on disk.
pub fn sha256_file(path: &Path) -> Result<String> {
    core_sha256_file(path).map_err(UpdateError::from)
}

/// Recursively collect files under `root`, keyed by normalized forward-slash relative path.
///
/// Skips `install-receipt.json` because receipts are local installation state updated on apply.
pub fn collect_dir_files(root: &Path) -> Result<BTreeMap<String, PathBuf>> {
    if !root.is_dir() {
        return Err(UpdateError::DeltaError(format!(
            "directory does not exist: {}",
            root.display()
        )));
    }
    let mut map = BTreeMap::new();
    walk_dir(root, root, &mut map)?;
    Ok(map)
}

/// Create a `bsdiff+zstd` delta archive transforming `old_dir` into `new_dir`.
///
/// Skips `install-receipt.json` if present in either directory.
pub fn create_delta_archive(
    old_dir: &Path,
    new_dir: &Path,
    from_ver: &str,
    to_ver: &str,
    out_path: &Path,
    zstd_level: i32,
) -> Result<DeltaManifest> {
    let old_files = collect_dir_files(old_dir)?;
    let new_files = collect_dir_files(new_dir)?;

    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| UpdateError::io(parent, e))?;
    }

    let out_file = File::create(out_path).map_err(|e| UpdateError::io(out_path, e))?;
    let level = zstd_level.clamp(1, 19);
    let mut encoder =
        zstd::Encoder::new(out_file, level).map_err(|e| UpdateError::io(out_path, e))?;
    if level >= 6 {
        encoder
            .long_distance_matching(true)
            .map_err(|e| UpdateError::io(out_path, e))?;
        encoder
            .window_log(26)
            .map_err(|e| UpdateError::io(out_path, e))?;
    }
    let mut builder = Builder::new(encoder);

    let mut ops = Vec::new();
    let mut seen_keys = BTreeSet::new();

    for (rel_path, new_path) in &new_files {
        seen_keys.insert(rel_path.as_str());
        let new_bytes = fs::read(new_path).map_err(|e| UpdateError::io(new_path, e))?;
        let new_sha = sha256_bytes(&new_bytes);
        let new_size = new_bytes.len() as u64;

        match old_files.get(rel_path) {
            None => {
                let archive_path = format!("{ADDED_PREFIX}{rel_path}");
                append_bytes(&mut builder, &archive_path, &new_bytes, out_path)?;
                ops.push(DeltaFileOp::Added {
                    rel_path: rel_path.clone(),
                    archive_path,
                    new_sha256: new_sha,
                    size: new_size,
                });
            }
            Some(old_path) => {
                let old_bytes = fs::read(old_path).map_err(|e| UpdateError::io(old_path, e))?;
                let old_sha = sha256_bytes(&old_bytes);
                if old_sha == new_sha {
                    ops.push(DeltaFileOp::Unchanged {
                        rel_path: rel_path.clone(),
                        sha256: new_sha,
                        size: new_size,
                    });
                } else {
                    let mut patch_bytes = Vec::new();
                    bsdiff::diff(&old_bytes, &new_bytes, &mut patch_bytes).map_err(|e| {
                        UpdateError::DeltaError(format!("bsdiff failed for '{rel_path}': {e}"))
                    })?;
                    let patch_path = format!("{PATCHES_PREFIX}{rel_path}.bsdiff");
                    append_bytes(&mut builder, &patch_path, &patch_bytes, out_path)?;
                    ops.push(DeltaFileOp::Patched {
                        rel_path: rel_path.clone(),
                        patch_path,
                        old_sha256: old_sha,
                        new_sha256: new_sha,
                        size: new_size,
                    });
                }
            }
        }
    }

    for (rel_path, old_path) in &old_files {
        if !seen_keys.contains(rel_path.as_str()) {
            let old_sha = sha256_file(old_path)?;
            ops.push(DeltaFileOp::Deleted {
                rel_path: rel_path.clone(),
                old_sha256: old_sha,
            });
        }
    }

    let manifest = DeltaManifest {
        schema_version: FEED_SCHEMA_VERSION,
        from_version: from_ver.to_owned(),
        to_version: to_ver.to_owned(),
        algo: DELTA_ALGO_BSDIFF_ZSTD.to_owned(),
        files: ops,
    };
    let manifest_bytes = serde_json::to_vec_pretty(&manifest)?;
    append_bytes(
        &mut builder,
        DELTA_MANIFEST_FILENAME,
        &manifest_bytes,
        out_path,
    )?;

    let encoder = builder
        .into_inner()
        .map_err(|e| UpdateError::io(out_path, e))?;
    let file = encoder.finish().map_err(|e| UpdateError::io(out_path, e))?;
    file.sync_all().map_err(|e| UpdateError::io(out_path, e))?;

    Ok(manifest)
}

/// Create a Zstd-compressed full release tar archive from `new_dir`.
///
/// Skips `install-receipt.json` if present because receipts are per-installation state.
/// Returns the number of files written to the archive.
pub fn create_full_archive(new_dir: &Path, out_path: &Path, zstd_level: i32) -> Result<usize> {
    let files = collect_dir_files(new_dir)?;
    if let Some(parent) = out_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| UpdateError::io(parent, e))?;
    }

    let out_file = File::create(out_path).map_err(|e| UpdateError::io(out_path, e))?;
    let level = zstd_level.clamp(1, 19);
    let mut encoder =
        zstd::Encoder::new(out_file, level).map_err(|e| UpdateError::io(out_path, e))?;
    if level >= 6 {
        encoder
            .long_distance_matching(true)
            .map_err(|e| UpdateError::io(out_path, e))?;
        encoder
            .window_log(26)
            .map_err(|e| UpdateError::io(out_path, e))?;
    }
    let mut builder = Builder::new(encoder);

    for (rel_path, disk_path) in &files {
        let mut f = File::open(disk_path).map_err(|e| UpdateError::io(disk_path, e))?;
        builder
            .append_file(rel_path, &mut f)
            .map_err(|e| UpdateError::io(out_path, e))?;
    }

    let encoder = builder
        .into_inner()
        .map_err(|e| UpdateError::io(out_path, e))?;
    let file = encoder.finish().map_err(|e| UpdateError::io(out_path, e))?;
    file.sync_all().map_err(|e| UpdateError::io(out_path, e))?;

    Ok(files.len())
}

/// Read only `delta-manifest.json` from a delta archive without applying patches.
pub fn inspect_delta_manifest(delta_archive: &Path) -> Result<DeltaManifest> {
    let file = File::open(delta_archive).map_err(|e| UpdateError::io(delta_archive, e))?;
    let mut decoder = zstd::Decoder::new(file).map_err(|e| UpdateError::io(delta_archive, e))?;
    decoder
        .window_log_max(27)
        .map_err(|e| UpdateError::io(delta_archive, e))?;
    let mut archive = Archive::new(decoder);

    for entry_res in archive
        .entries()
        .map_err(|e| UpdateError::io(delta_archive, e))?
    {
        let mut entry = entry_res.map_err(|e| UpdateError::io(delta_archive, e))?;
        let raw_path = entry
            .path()
            .map_err(|e| UpdateError::io(delta_archive, e))?
            .to_string_lossy()
            .into_owned();
        if raw_path == DELTA_MANIFEST_FILENAME {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| UpdateError::io(delta_archive, e))?;
            let manifest: DeltaManifest = serde_json::from_slice(&buf)?;
            validate_delta_manifest(&manifest)?;
            return Ok(manifest);
        }
    }

    Err(UpdateError::DeltaError(format!(
        "{DELTA_MANIFEST_FILENAME} missing from {}",
        delta_archive.display()
    )))
}

/// Apply a `bsdiff+zstd` delta archive against `install_dir`, writing verified output files into `staging_dir`.
///
/// Returns [`UpdateError::BaseHashMismatch`] when any patched or unchanged base file on disk is missing
/// or does not match its expected pre-update SHA-256 hash, allowing callers to fall back to a full archive.
pub fn apply_delta_to_staging(
    install_dir: &Path,
    delta_archive: &Path,
    staging_dir: &Path,
) -> Result<DeltaManifest> {
    fs::create_dir_all(staging_dir).map_err(|e| UpdateError::io(staging_dir, e))?;
    let unpack_dir = staging_dir.join(UNPACK_TEMP_SUBDIR);
    if unpack_dir.exists() {
        fs::remove_dir_all(&unpack_dir).map_err(|e| UpdateError::io(&unpack_dir, e))?;
    }
    fs::create_dir_all(&unpack_dir).map_err(|e| UpdateError::io(&unpack_dir, e))?;

    let result = (|| {
        extract_tar_zst_safe(delta_archive, &unpack_dir, false)?;

        let manifest_path = unpack_dir.join(DELTA_MANIFEST_FILENAME);
        if !manifest_path.is_file() {
            return Err(UpdateError::DeltaError(format!(
                "{DELTA_MANIFEST_FILENAME} missing from delta archive"
            )));
        }
        let manifest_bytes =
            fs::read(&manifest_path).map_err(|e| UpdateError::io(&manifest_path, e))?;
        let manifest: DeltaManifest = serde_json::from_slice(&manifest_bytes)?;
        validate_delta_manifest(&manifest)?;

        for op in &manifest.files {
            match op {
                DeltaFileOp::Added {
                    rel_path,
                    archive_path,
                    new_sha256,
                    ..
                } => {
                    let safe_rel = validate_safe_rel_path(rel_path)
                        .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                    let safe_arch = validate_safe_rel_path(archive_path)
                        .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                    let src = unpack_dir.join(safe_arch);
                    if !src.is_file() {
                        return Err(UpdateError::DeltaError(format!(
                            "added entry missing from delta archive: {archive_path}"
                        )));
                    }
                    let dest = staging_dir.join(safe_rel);
                    copy_with_parents(&src, &dest)?;
                    let actual = sha256_file(&dest)?;
                    if actual != *new_sha256 {
                        return Err(UpdateError::IntegrityMismatch {
                            context: format!("added file '{rel_path}'"),
                            expected: new_sha256.clone(),
                            actual,
                        });
                    }
                }
                DeltaFileOp::Patched {
                    rel_path,
                    patch_path,
                    old_sha256,
                    new_sha256,
                    ..
                } => {
                    let safe_rel = validate_safe_rel_path(rel_path)
                        .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                    let safe_patch = validate_safe_rel_path(patch_path)
                        .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                    let base_file = install_dir.join(&safe_rel);
                    verify_base_file(&base_file, rel_path, old_sha256)?;

                    let patch_file = unpack_dir.join(safe_patch);
                    if !patch_file.is_file() {
                        return Err(UpdateError::DeltaError(format!(
                            "patch entry missing from delta archive: {patch_path}"
                        )));
                    }
                    let old_bytes =
                        fs::read(&base_file).map_err(|e| UpdateError::io(&base_file, e))?;
                    let patch_bytes =
                        fs::read(&patch_file).map_err(|e| UpdateError::io(&patch_file, e))?;
                    let mut new_bytes = Vec::new();
                    bsdiff::patch(&old_bytes, &mut Cursor::new(&patch_bytes), &mut new_bytes)
                        .map_err(|e| {
                            UpdateError::DeltaError(format!(
                                "bsdiff patch failed for '{rel_path}': {e}"
                            ))
                        })?;
                    let actual = sha256_bytes(&new_bytes);
                    if actual != *new_sha256 {
                        return Err(UpdateError::IntegrityMismatch {
                            context: format!("patched file '{rel_path}'"),
                            expected: new_sha256.clone(),
                            actual,
                        });
                    }
                    let dest = staging_dir.join(safe_rel);
                    write_with_parents(&dest, &new_bytes)?;
                }
                DeltaFileOp::Unchanged {
                    rel_path, sha256, ..
                } => {
                    let safe_rel = validate_safe_rel_path(rel_path)
                        .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                    let base_file = install_dir.join(&safe_rel);
                    verify_base_file(&base_file, rel_path, sha256)?;
                    let dest = staging_dir.join(safe_rel);
                    copy_with_parents(&base_file, &dest)?;
                }
                DeltaFileOp::Deleted { rel_path, .. } => {
                    let _ = validate_safe_rel_path(rel_path)
                        .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                }
            }
        }

        Ok(manifest)
    })();

    if unpack_dir.exists()
        && let Err(err) = fs::remove_dir_all(&unpack_dir)
    {
        eprintln!(
            "tinpack-update warning: failed to remove delta unpack dir {}: {err}",
            unpack_dir.display()
        );
    }

    result
}

/// Safely extract a full release Zstd/Tar archive into `staging_dir` and return `rel_path -> sha256`.
pub fn extract_full_to_staging(
    full_archive: &Path,
    staging_dir: &Path,
) -> Result<BTreeMap<String, String>> {
    fs::create_dir_all(staging_dir).map_err(|e| UpdateError::io(staging_dir, e))?;
    extract_tar_zst_safe(full_archive, staging_dir, true)
}

fn validate_delta_manifest(manifest: &DeltaManifest) -> Result<()> {
    if manifest.schema_version != FEED_SCHEMA_VERSION {
        return Err(UpdateError::DeltaError(format!(
            "unsupported delta schema_version {}",
            manifest.schema_version
        )));
    }
    if manifest.algo != DELTA_ALGO_BSDIFF_ZSTD {
        return Err(UpdateError::DeltaError(format!(
            "unsupported delta algorithm '{}'",
            manifest.algo
        )));
    }
    for op in &manifest.files {
        match op {
            DeltaFileOp::Added {
                rel_path,
                archive_path,
                ..
            } => {
                validate_safe_rel_path(rel_path)
                    .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                validate_safe_rel_path(archive_path)
                    .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
            }
            DeltaFileOp::Patched {
                rel_path,
                patch_path,
                ..
            } => {
                validate_safe_rel_path(rel_path)
                    .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
                validate_safe_rel_path(patch_path)
                    .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
            }
            DeltaFileOp::Deleted { rel_path, .. } | DeltaFileOp::Unchanged { rel_path, .. } => {
                validate_safe_rel_path(rel_path)
                    .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
            }
        }
    }
    Ok(())
}

fn verify_base_file(base_file: &Path, rel_path: &str, expected_sha: &str) -> Result<()> {
    if !base_file.is_file() {
        return Err(UpdateError::BaseHashMismatch {
            rel_path: rel_path.to_owned(),
            expected: expected_sha.to_owned(),
            actual: "<missing>".to_owned(),
        });
    }
    let actual = sha256_file(base_file)?;
    if actual != expected_sha {
        return Err(UpdateError::BaseHashMismatch {
            rel_path: rel_path.to_owned(),
            expected: expected_sha.to_owned(),
            actual,
        });
    }
    Ok(())
}

fn extract_tar_zst_safe(
    archive_path: &Path,
    dest_dir: &Path,
    skip_receipt: bool,
) -> Result<BTreeMap<String, String>> {
    let file = File::open(archive_path).map_err(|e| UpdateError::io(archive_path, e))?;
    let mut decoder = zstd::Decoder::new(file).map_err(|e| UpdateError::io(archive_path, e))?;
    decoder
        .window_log_max(27)
        .map_err(|e| UpdateError::io(archive_path, e))?;
    let mut archive = Archive::new(decoder);
    let mut hashes = BTreeMap::new();

    for entry_res in archive
        .entries()
        .map_err(|e| UpdateError::io(archive_path, e))?
    {
        let mut entry = entry_res.map_err(|e| UpdateError::io(archive_path, e))?;
        let entry_type = entry.header().entry_type();
        let raw_path = entry
            .path()
            .map_err(|e| UpdateError::io(archive_path, e))?
            .to_string_lossy()
            .into_owned();
        if !matches!(entry_type, EntryType::Regular | EntryType::Directory) {
            return Err(UpdateError::UnsafePath(format!(
                "unsupported archive entry type for '{raw_path}'"
            )));
        }
        let safe_rel = validate_safe_rel_path(&raw_path)
            .map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
        let norm_key = normalize_rel_key(&safe_rel);
        if entry_type == EntryType::Directory {
            continue;
        }
        if skip_receipt && norm_key.eq_ignore_ascii_case(RECEIPT_FILENAME) {
            continue;
        }
        let dest = dest_dir.join(&safe_rel);
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| UpdateError::io(parent, e))?;
        }
        let mut out = File::create(&dest).map_err(|e| UpdateError::io(&dest, e))?;
        io::copy(&mut entry, &mut out).map_err(|e| UpdateError::io(&dest, e))?;
        out.sync_all().map_err(|e| UpdateError::io(&dest, e))?;
        let digest = sha256_file(&dest)?;
        hashes.insert(norm_key, digest);
    }

    Ok(hashes)
}

fn walk_dir(root: &Path, current: &Path, out: &mut BTreeMap<String, PathBuf>) -> Result<()> {
    let mut entries: Vec<_> = fs::read_dir(current)
        .map_err(|e| UpdateError::io(current, e))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| UpdateError::io(current, e))?;
    entries.sort_by_key(|e| e.file_name());

    for entry in entries {
        let path = entry.path();
        if path.is_dir() {
            walk_dir(root, &path, out)?;
        } else if path.is_file() {
            let rel = path.strip_prefix(root).map_err(|e| {
                UpdateError::DeltaError(format!("failed to relativize '{}': {e}", path.display()))
            })?;
            let key = normalize_rel_key(rel);
            if key.eq_ignore_ascii_case(RECEIPT_FILENAME) {
                continue;
            }
            validate_safe_rel_path(&key).map_err(|e| UpdateError::UnsafePath(e.to_string()))?;
            out.insert(key, path);
        }
    }
    Ok(())
}

fn append_bytes<W: Write>(
    builder: &mut Builder<W>,
    path: &str,
    bytes: &[u8],
    err_path: &Path,
) -> Result<()> {
    let mut header = Header::new_gnu();
    header.set_size(bytes.len() as u64);
    header.set_mode(0o644);
    header.set_cksum();
    builder
        .append_data(&mut header, path, bytes)
        .map_err(|e| UpdateError::io(err_path, e))
}

fn copy_with_parents(src: &Path, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| UpdateError::io(parent, e))?;
    }
    fs::copy(src, dest).map_err(|e| UpdateError::io(dest, e))?;
    Ok(())
}

fn write_with_parents(dest: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| UpdateError::io(parent, e))?;
    }
    let mut f = File::create(dest).map_err(|e| UpdateError::io(dest, e))?;
    f.write_all(bytes).map_err(|e| UpdateError::io(dest, e))?;
    f.sync_all().map_err(|e| UpdateError::io(dest, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delta_create_apply_and_base_mismatch_detection() {
        let tmp = tempfile::tempdir().unwrap();
        let old_dir = tmp.path().join("v1");
        let new_dir = tmp.path().join("v2");
        let staging = tmp.path().join("staging");
        let delta_path = tmp.path().join("delta.tar.zst");

        fs::create_dir_all(old_dir.join("sub")).unwrap();
        fs::create_dir_all(new_dir.join("sub")).unwrap();

        let mut base_bin = vec![0x42u8; 4096];
        base_bin[100..120].fill(0xAA);
        let mut next_bin = base_bin.clone();
        next_bin[100..120].fill(0xBB);
        next_bin.extend_from_slice(b"tail-v2");

        fs::write(old_dir.join("app.bin"), &base_bin).unwrap();
        fs::write(new_dir.join("app.bin"), &next_bin).unwrap();
        fs::write(old_dir.join("same.txt"), b"unchanged").unwrap();
        fs::write(new_dir.join("same.txt"), b"unchanged").unwrap();
        fs::write(old_dir.join("old_only.txt"), b"remove-me").unwrap();
        fs::write(new_dir.join("sub/added.txt"), b"hello-v2").unwrap();
        // Receipt files must be ignored automatically.
        fs::write(old_dir.join(RECEIPT_FILENAME), b"{}").unwrap();
        fs::write(new_dir.join(RECEIPT_FILENAME), b"{}").unwrap();

        let manifest =
            create_delta_archive(&old_dir, &new_dir, "1.0.0", "1.1.0", &delta_path, 3).unwrap();
        assert_eq!(manifest.from_version, "1.0.0");
        assert_eq!(manifest.to_version, "1.1.0");
        assert!(manifest.files.iter().any(|op| matches!(
            op,
            DeltaFileOp::Patched { rel_path, .. } if rel_path == "app.bin"
        )));
        assert!(manifest.files.iter().any(|op| matches!(
            op,
            DeltaFileOp::Added { rel_path, .. } if rel_path == "sub/added.txt"
        )));
        assert!(manifest.files.iter().any(|op| matches!(
            op,
            DeltaFileOp::Deleted { rel_path, .. } if rel_path == "old_only.txt"
        )));
        assert!(manifest.files.iter().any(|op| matches!(
            op,
            DeltaFileOp::Unchanged { rel_path, .. } if rel_path == "same.txt"
        )));

        let applied = apply_delta_to_staging(&old_dir, &delta_path, &staging).unwrap();
        assert_eq!(applied.files.len(), 4);
        assert_eq!(fs::read(staging.join("app.bin")).unwrap(), next_bin);
        assert_eq!(fs::read(staging.join("same.txt")).unwrap(), b"unchanged");
        assert_eq!(
            fs::read(staging.join("sub/added.txt")).unwrap(),
            b"hello-v2"
        );
        assert!(!staging.join(UNPACK_TEMP_SUBDIR).exists());

        // Tamper base file to verify BaseHashMismatch triggers cleanly.
        let tampered_dir = tmp.path().join("tampered");
        fs::create_dir_all(&tampered_dir).unwrap();
        fs::write(tampered_dir.join("app.bin"), b"corrupted").unwrap();
        fs::write(tampered_dir.join("same.txt"), b"unchanged").unwrap();
        let err = apply_delta_to_staging(&tampered_dir, &delta_path, &tmp.path().join("staging2"))
            .unwrap_err();
        assert!(matches!(err, UpdateError::BaseHashMismatch { .. }));
    }

    #[test]
    fn full_archive_rejects_path_traversal() {
        let tmp = tempfile::tempdir().unwrap();
        let bad_archive = tmp.path().join("bad.tar.zst");
        {
            // Craft a raw 512-byte ustar header directly because `tar::Builder` refuses `..`.
            let mut tar_buf = Vec::new();
            let mut hdr = [0u8; 512];
            let name = b"../escape.txt";
            hdr[..name.len()].copy_from_slice(name);
            hdr[100..108].copy_from_slice(b"0000644\0");
            hdr[108..116].copy_from_slice(b"0000000\0");
            hdr[116..124].copy_from_slice(b"0000000\0");
            hdr[124..136].copy_from_slice(b"00000000004\0");
            hdr[136..148].copy_from_slice(b"00000000000\0");
            hdr[148..156].copy_from_slice(b"        ");
            hdr[156] = b'0';
            hdr[257..263].copy_from_slice(b"ustar\0");
            hdr[263..265].copy_from_slice(b"00");
            let cksum: u32 = hdr.iter().map(|&b| u32::from(b)).sum();
            let cksum_str = format!("{cksum:06o}\0 ");
            hdr[148..156].copy_from_slice(cksum_str.as_bytes());
            tar_buf.extend_from_slice(&hdr);

            let mut data_block = [0u8; 512];
            data_block[..4].copy_from_slice(b"evil");
            tar_buf.extend_from_slice(&data_block);
            // Two zero blocks terminate the tar stream.
            tar_buf.extend_from_slice(&[0u8; 1024]);

            let file = File::create(&bad_archive).unwrap();
            let mut enc = zstd::Encoder::new(file, 3).unwrap();
            enc.write_all(&tar_buf).unwrap();
            enc.finish().unwrap();
        }
        let err = extract_full_to_staging(&bad_archive, &tmp.path().join("out")).unwrap_err();
        assert!(matches!(err, UpdateError::UnsafePath(_)));
    }
}
