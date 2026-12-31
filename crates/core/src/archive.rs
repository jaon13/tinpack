//! Safe Zstd + Tar payload archiving, path traversal blocking, and extraction.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use tar::{Archive, Builder, EntryType, Header};

use crate::container::{ContainerFooter, verify_payload_sha256};
use crate::error::{Result, TinPackError};
use crate::manifest::TinPackManifest;
use crate::receipt::sha256_file;

const MANIFEST_ENTRY_PATH: &str = "manifest.json";
const UNINSTALL_ENTRY_PATH: &str = "internal/uninstall.exe";
const PAYLOAD_META_PATH: &str = "payload-index.json";
const PAYLOAD_PREFIX: &str = "payload/";

/// Allowed top-level archive prefixes for optional auxiliary files.
pub const AUX_PREFIXES: &[&str] = &[
    "templates/",
    "config_updates/",
    "db_migrations/",
    "prereqs/",
    "branding/",
];

/// Reserved Windows device names that must never be created during archive extraction.
const RESERVED_WINDOWS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Input file descriptor supplied when constructing a TinPack payload archive.
#[derive(Debug, Clone)]
pub struct ArchiveFileSpec {
    pub rel_path: String,
    pub disk_path: PathBuf,
    pub component: String,
    pub preserve_if_modified: bool,
}

/// Optional auxiliary file bundled outside component payloads
/// (`templates/`, `config_updates/`, `db_migrations/`, `prereqs/`, `branding/`).
#[derive(Debug, Clone)]
pub struct AuxiliaryFileSpec {
    pub archive_path: String,
    pub disk_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct PayloadIndexEntry {
    archive_path: String,
    rel_path: String,
    component: String,
    preserve_if_modified: bool,
}

/// Summary returned after building a compressed Zstd/Tar payload.
#[derive(Debug, Clone)]
pub struct ArchiveSummary {
    pub file_count: usize,
    pub aux_file_count: usize,
    pub compressed_bytes: u64,
}

/// Extracted file residing inside a session staging directory, ready for deployment.
#[derive(Debug, Clone)]
pub struct StagedFile {
    pub rel_path: String,
    pub staged_path: PathBuf,
    pub component: String,
    pub sha256: String,
    pub preserve_if_modified: bool,
}

/// Output of payload extraction into a staging directory.
#[derive(Debug, Clone)]
pub struct ExtractedPayload {
    pub manifest: TinPackManifest,
    pub files: Vec<StagedFile>,
    pub aux_files: BTreeMap<String, PathBuf>,
    pub uninstall_stub_path: Option<PathBuf>,
}

/// Validate a relative archive path and reject traversal, drive letters, ADS, and reserved names.
pub fn validate_safe_rel_path(raw: &str) -> Result<PathBuf> {
    if raw.is_empty() {
        return Err(TinPackError::UnsafePath("empty path".to_owned()));
    }
    if raw.chars().any(|c| c.is_control()) {
        return Err(TinPackError::UnsafePath(raw.to_owned()));
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return Err(TinPackError::UnsafePath(raw.to_owned()));
    }
    // Reject Windows drive letters and NTFS Alternate Data Streams (`file.txt:stream`).
    if raw.contains(':') {
        return Err(TinPackError::UnsafePath(raw.to_owned()));
    }

    let normalized = raw.replace('\\', "/");
    let mut clean = PathBuf::new();
    for segment in normalized.split('/') {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." {
            return Err(TinPackError::UnsafePath(raw.to_owned()));
        }
        let stem = segment.split('.').next().unwrap_or(segment).trim_end();
        let upper = stem.to_ascii_uppercase();
        if RESERVED_WINDOWS_NAMES.contains(&upper.as_str()) {
            return Err(TinPackError::UnsafePath(raw.to_owned()));
        }
        let seg_path = Path::new(segment);
        if seg_path
            .components()
            .any(|c| !matches!(c, Component::Normal(_)))
        {
            return Err(TinPackError::UnsafePath(raw.to_owned()));
        }
        clean.push(segment);
    }

    if clean.as_os_str().is_empty() {
        return Err(TinPackError::UnsafePath(raw.to_owned()));
    }
    Ok(clean)
}

/// Normalize a relative path using forward slashes for deterministic archive and receipt keys.
#[must_use]
pub fn normalize_rel_key(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

/// Validate an auxiliary archive path, ensuring it is safe and under an allowed prefix.
pub fn validate_aux_archive_path(raw: &str) -> Result<(PathBuf, String)> {
    let safe_rel = validate_safe_rel_path(raw)?;
    let key = normalize_rel_key(&safe_rel);
    let valid_prefix = AUX_PREFIXES
        .iter()
        .any(|prefix| key.starts_with(prefix) && key.len() > prefix.len());
    if !valid_prefix {
        return Err(TinPackError::UnsafePath(format!(
            "auxiliary path must reside under one of {}: {raw}",
            AUX_PREFIXES.join(", ")
        )));
    }
    Ok((safe_rel, key))
}

/// Pack `manifest`, optional standalone `uninstall.exe`, and component files into a Zstd-compressed Tar file.
pub fn build_payload_archive(
    manifest: &TinPackManifest,
    files: &[ArchiveFileSpec],
    uninstall_stub_path: Option<&Path>,
    out_zst_path: &Path,
    zstd_level: i32,
) -> Result<ArchiveSummary> {
    build_payload_archive_with_aux(
        manifest,
        files,
        &[],
        uninstall_stub_path,
        out_zst_path,
        zstd_level,
    )
}

/// Pack `manifest`, optional standalone `uninstall.exe`, component files, and optional auxiliary assets.
pub fn build_payload_archive_with_aux(
    manifest: &TinPackManifest,
    files: &[ArchiveFileSpec],
    aux_files: &[AuxiliaryFileSpec],
    uninstall_stub_path: Option<&Path>,
    out_zst_path: &Path,
    zstd_level: i32,
) -> Result<ArchiveSummary> {
    manifest.validate()?;

    // Validate and sort auxiliary paths before creating/truncating `out_zst_path`.
    let mut validated_aux: Vec<(String, &Path)> = Vec::with_capacity(aux_files.len());
    for aux in aux_files {
        let (_, key) = validate_aux_archive_path(&aux.archive_path)?;
        validated_aux.push((key, aux.disk_path.as_path()));
    }
    validated_aux.sort_by(|a, b| a.0.cmp(&b.0));
    let mut seen_aux = BTreeSet::new();
    for (key, _) in &validated_aux {
        if !seen_aux.insert(key.as_str()) {
            return Err(TinPackError::ManifestInvalid(format!(
                "duplicate auxiliary archive path '{key}'"
            )));
        }
    }

    // Validate and sort payload file specs before creating/truncating `out_zst_path`.
    let mut validated_files: Vec<(String, String, String, &Path, bool)> =
        Vec::with_capacity(files.len());
    for spec in files {
        let safe_rel = validate_safe_rel_path(&spec.rel_path)?;
        let rel_key = normalize_rel_key(&safe_rel);
        let safe_comp = validate_safe_rel_path(&spec.component)?;
        let comp_key = normalize_rel_key(&safe_comp);
        let archive_path = format!("{PAYLOAD_PREFIX}{comp_key}/{rel_key}");
        validated_files.push((
            archive_path,
            rel_key,
            comp_key,
            spec.disk_path.as_path(),
            spec.preserve_if_modified,
        ));
    }
    validated_files.sort_by(|a, b| a.2.cmp(&b.2).then(a.1.cmp(&b.1)));

    if let Some(parent) = out_zst_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }

    let out_file = File::create(out_zst_path).map_err(|e| TinPackError::io(out_zst_path, e))?;
    let level = zstd_level.clamp(1, 19);
    let mut encoder =
        zstd::Encoder::new(out_file, level).map_err(|e| TinPackError::io(out_zst_path, e))?;
    if level >= 6 {
        encoder
            .long_distance_matching(true)
            .map_err(|e| TinPackError::io(out_zst_path, e))?;
        encoder
            .window_log(26)
            .map_err(|e| TinPackError::io(out_zst_path, e))?;
    }
    let mut builder = Builder::new(encoder);

    // 1. manifest.json
    let manifest_bytes = serde_json::to_vec_pretty(manifest)?;
    append_bytes(
        &mut builder,
        MANIFEST_ENTRY_PATH,
        &manifest_bytes,
        out_zst_path,
    )?;

    // 2. Optional bare stub embedded for signature-preserving uninstall.exe
    if let Some(stub_path) = uninstall_stub_path {
        let mut f = File::open(stub_path).map_err(|e| TinPackError::io(stub_path, e))?;
        builder
            .append_file(UNINSTALL_ENTRY_PATH, &mut f)
            .map_err(|e| TinPackError::io(out_zst_path, e))?;
    }

    // 3. Optional auxiliary files (templates, config_updates, db_migrations, prereqs, branding)
    for (key, disk_path) in &validated_aux {
        let mut f = File::open(disk_path).map_err(|e| TinPackError::io(*disk_path, e))?;
        builder
            .append_file(key, &mut f)
            .map_err(|e| TinPackError::io(out_zst_path, e))?;
    }

    // 4. Component payload files + index metadata
    let mut index = Vec::with_capacity(validated_files.len());
    for (archive_path, rel_key, comp_key, disk_path, preserve_if_modified) in validated_files {
        let mut f = File::open(disk_path).map_err(|e| TinPackError::io(disk_path, e))?;
        builder
            .append_file(&archive_path, &mut f)
            .map_err(|e| TinPackError::io(out_zst_path, e))?;
        index.push(PayloadIndexEntry {
            archive_path,
            rel_path: rel_key,
            component: comp_key,
            preserve_if_modified,
        });
    }

    let index_bytes = serde_json::to_vec_pretty(&index)?;
    append_bytes(&mut builder, PAYLOAD_META_PATH, &index_bytes, out_zst_path)?;

    let encoder = builder
        .into_inner()
        .map_err(|e| TinPackError::io(out_zst_path, e))?;
    let inner = encoder
        .finish()
        .map_err(|e| TinPackError::io(out_zst_path, e))?;
    inner
        .sync_all()
        .map_err(|e| TinPackError::io(out_zst_path, e))?;
    let compressed_bytes = fs::metadata(out_zst_path)
        .map_err(|e| TinPackError::io(out_zst_path, e))?
        .len();

    Ok(ArchiveSummary {
        file_count: index.len(),
        aux_file_count: validated_aux.len(),
        compressed_bytes,
    })
}

/// Manifest and optional branding logo bytes read from a packed EXE header/aux entries.
#[derive(Debug, Clone)]
pub struct PackedUiBundle {
    pub manifest: TinPackManifest,
    pub logo_bytes: Option<Vec<u8>>,
}

/// Read `manifest.json` and optional `branding/<logo>` asset from a packed TinPack EXE
/// in a single streaming pass, stopping before the main `payload/` entries.
pub fn read_ui_bundle_from_packed_exe(
    exe_path: &Path,
    footer: &ContainerFooter,
) -> Result<PackedUiBundle> {
    let mut file = File::open(exe_path).map_err(|e| TinPackError::io(exe_path, e))?;
    file.seek(SeekFrom::Start(footer.payload_offset))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut decoder = zstd::Decoder::new(file.take(footer.payload_len))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    decoder
        .window_log_max(27)
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut archive = Archive::new(decoder);

    let mut manifest: Option<TinPackManifest> = None;
    let mut priority_keys: Vec<String> = Vec::new();
    let mut best_rank: Option<usize> = None;
    let mut logo_bytes: Option<Vec<u8>> = None;

    for entry_res in archive
        .entries()
        .map_err(|e| TinPackError::io(exe_path, e))?
    {
        let mut entry = entry_res.map_err(|e| TinPackError::io(exe_path, e))?;
        let raw_path = entry
            .path()
            .map_err(|e| TinPackError::io(exe_path, e))?
            .to_string_lossy()
            .into_owned();
        let norm_key = match validate_safe_rel_path(&raw_path) {
            Ok(safe) => normalize_rel_key(&safe),
            Err(_) => continue,
        };

        if norm_key == MANIFEST_ENTRY_PATH {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TinPackError::io(exe_path, e))?;
            let m: TinPackManifest = serde_json::from_slice(&buf)?;
            m.validate()?;
            priority_keys = branding_logo_priority_keys(&m);
            manifest = Some(m);
            continue;
        }

        if manifest.is_some()
            && (norm_key.starts_with(PAYLOAD_PREFIX) || norm_key == PAYLOAD_META_PATH)
        {
            break;
        }

        if norm_key.starts_with("branding/")
            && let Some(rank) = priority_keys.iter().position(|k| k == &norm_key)
            && best_rank.is_none_or(|prev| rank < prev)
        {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TinPackError::io(exe_path, e))?;
            best_rank = Some(rank);
            logo_bytes = Some(buf);
        }
    }

    let manifest = manifest.ok_or_else(|| {
        TinPackError::InvalidFooter("manifest.json missing from payload".to_owned())
    })?;
    Ok(PackedUiBundle {
        manifest,
        logo_bytes,
    })
}

fn branding_logo_priority_keys(manifest: &TinPackManifest) -> Vec<String> {
    let mut keys = Vec::new();
    let arp_candidate = {
        let trimmed = manifest.install.arp_icon.trim();
        if trimmed.contains("${") { "" } else { trimmed }
    };
    for raw in [
        manifest.branding.logo.trim(),
        manifest.branding.icon.trim(),
        arp_candidate,
    ] {
        if raw.is_empty() {
            continue;
        }
        if let Some(file_name) = Path::new(raw).file_name().and_then(|s| s.to_str()) {
            let key = format!("branding/{file_name}");
            if !keys.contains(&key) {
                keys.push(key);
            }
        }
    }
    keys
}

/// Read `manifest.json` from a packed TinPack EXE without extracting application files.
pub fn read_manifest_from_packed_exe(
    exe_path: &Path,
    footer: &ContainerFooter,
) -> Result<TinPackManifest> {
    let mut file = File::open(exe_path).map_err(|e| TinPackError::io(exe_path, e))?;
    file.seek(SeekFrom::Start(footer.payload_offset))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut decoder = zstd::Decoder::new(file.take(footer.payload_len))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    decoder
        .window_log_max(27)
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut archive = Archive::new(decoder);

    for entry_res in archive
        .entries()
        .map_err(|e| TinPackError::io(exe_path, e))?
    {
        let mut entry = entry_res.map_err(|e| TinPackError::io(exe_path, e))?;
        let path = entry.path().map_err(|e| TinPackError::io(exe_path, e))?;
        if path == Path::new(MANIFEST_ENTRY_PATH) {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TinPackError::io(exe_path, e))?;
            let manifest: TinPackManifest = serde_json::from_slice(&buf)?;
            manifest.validate()?;
            return Ok(manifest);
        }
    }
    Err(TinPackError::InvalidFooter(
        "manifest.json missing from payload".to_owned(),
    ))
}

/// Verify the payload SHA-256 and safely extract selected components into `staging_dir`.
pub fn extract_payload_to_staging(
    exe_path: &Path,
    footer: &ContainerFooter,
    selected_components: Option<&[String]>,
    staging_dir: &Path,
) -> Result<ExtractedPayload> {
    verify_payload_sha256(exe_path, footer)?;
    fs::create_dir_all(staging_dir).map_err(|e| TinPackError::io(staging_dir, e))?;

    let mut file = File::open(exe_path).map_err(|e| TinPackError::io(exe_path, e))?;
    file.seek(SeekFrom::Start(footer.payload_offset))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut decoder = zstd::Decoder::new(file.take(footer.payload_len))
        .map_err(|e| TinPackError::io(exe_path, e))?;
    decoder
        .window_log_max(27)
        .map_err(|e| TinPackError::io(exe_path, e))?;
    let mut archive = Archive::new(decoder);

    let mut manifest: Option<TinPackManifest> = None;
    let mut index_entries: Option<Vec<PayloadIndexEntry>> = None;
    let mut uninstall_stub_path: Option<PathBuf> = None;
    let mut aux_files: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut extracted_map: Vec<(String, PathBuf)> = Vec::new();

    for entry_res in archive
        .entries()
        .map_err(|e| TinPackError::io(exe_path, e))?
    {
        let mut entry = entry_res.map_err(|e| TinPackError::io(exe_path, e))?;
        let entry_type = entry.header().entry_type();
        let raw_path = entry
            .path()
            .map_err(|e| TinPackError::io(exe_path, e))?
            .to_string_lossy()
            .into_owned();
        if !matches!(entry_type, EntryType::Regular | EntryType::Directory) {
            return Err(TinPackError::UnsupportedEntry(raw_path));
        }
        let safe_rel = validate_safe_rel_path(&raw_path)?;
        let norm_key = normalize_rel_key(&safe_rel);
        if entry_type == EntryType::Directory {
            continue;
        }

        if norm_key == MANIFEST_ENTRY_PATH {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TinPackError::io(exe_path, e))?;
            let m: TinPackManifest = serde_json::from_slice(&buf)?;
            m.validate()?;
            manifest = Some(m);
        } else if norm_key == PAYLOAD_META_PATH {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TinPackError::io(exe_path, e))?;
            let idx: Vec<PayloadIndexEntry> = serde_json::from_slice(&buf)?;
            index_entries = Some(idx);
        } else if norm_key == UNINSTALL_ENTRY_PATH {
            let dest = staging_dir.join("uninstall.exe");
            copy_entry_to_file(&mut entry, &dest)?;
            uninstall_stub_path = Some(dest);
        } else if norm_key.starts_with(PAYLOAD_PREFIX) {
            let dest = staging_dir.join("raw").join(&safe_rel);
            copy_entry_to_file(&mut entry, &dest)?;
            extracted_map.push((norm_key, dest));
        } else if AUX_PREFIXES
            .iter()
            .any(|prefix| norm_key.starts_with(prefix) && norm_key.len() > prefix.len())
        {
            let dest = staging_dir.join("aux").join(&safe_rel);
            copy_entry_to_file(&mut entry, &dest)?;
            aux_files.insert(norm_key, dest);
        }
    }

    let manifest = manifest.ok_or_else(|| {
        TinPackError::InvalidFooter("manifest.json missing from payload".to_owned())
    })?;
    let selected: BTreeSet<String> = match selected_components {
        Some(list) => list.iter().cloned().collect(),
        None => manifest.default_selected_components().into_iter().collect(),
    };
    let required: BTreeSet<String> = manifest
        .components
        .iter()
        .filter(|c| c.required)
        .map(|c| c.id.clone())
        .collect();
    let effective_selected: BTreeSet<String> = selected.union(&required).cloned().collect();

    let meta_list = index_entries.ok_or_else(|| {
        TinPackError::InvalidFooter("payload-index.json missing from payload".to_owned())
    })?;
    let mut path_lookup = std::collections::BTreeMap::new();
    for (k, p) in extracted_map {
        path_lookup.insert(k, p);
    }

    let mut files = Vec::new();
    for meta in meta_list {
        if !effective_selected.contains(&meta.component) {
            continue;
        }
        let safe_rel = validate_safe_rel_path(&meta.rel_path)?;
        let staged_path = path_lookup.remove(&meta.archive_path).ok_or_else(|| {
            TinPackError::InvalidFooter(format!("missing archive entry {}", meta.archive_path))
        })?;
        let sha256 = sha256_file(&staged_path)?;
        files.push(StagedFile {
            rel_path: normalize_rel_key(&safe_rel),
            staged_path,
            component: meta.component,
            sha256,
            preserve_if_modified: meta.preserve_if_modified,
        });
    }

    Ok(ExtractedPayload {
        manifest,
        files,
        aux_files,
        uninstall_stub_path,
    })
}

fn append_bytes<W: io::Write>(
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
        .map_err(|e| TinPackError::io(err_path, e))
}

fn copy_entry_to_file<R: Read>(entry: &mut R, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    let mut out = File::create(dest).map_err(|e| TinPackError::io(dest, e))?;
    io::copy(entry, &mut out).map_err(|e| TinPackError::io(dest, e))?;
    out.sync_all().map_err(|e| TinPackError::io(dest, e))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_paths() {
        assert!(validate_safe_rel_path("").is_err());
        assert!(validate_safe_rel_path("../evil.exe").is_err());
        assert!(validate_safe_rel_path("a/../../evil.exe").is_err());
        assert!(validate_safe_rel_path("/abs/path.txt").is_err());
        assert!(validate_safe_rel_path("\\abs\\path.txt").is_err());
        assert!(validate_safe_rel_path("C:\\Windows\\a.dll").is_err());
        assert!(validate_safe_rel_path("config.json:hidden").is_err());
        assert!(validate_safe_rel_path("CON").is_err());
        assert!(validate_safe_rel_path("logs/NUL.txt").is_err());
        assert!(validate_safe_rel_path("sub/app.exe").is_ok());
    }

    #[test]
    fn bundles_and_extracts_auxiliary_files() {
        let dir = tempfile::tempdir().unwrap();
        let app_file = dir.path().join("app.exe");
        let tmpl_file = dir.path().join("app.json.tmpl");
        let mig_file = dir.path().join("0001_init.sql");
        fs::write(&app_file, b"binary").unwrap();
        fs::write(&tmpl_file, b"{}").unwrap();
        fs::write(&mig_file, b"CREATE TABLE t (id INTEGER);").unwrap();

        let manifest = TinPackManifest::from_toml_str(
            r#"
[app]
id = "com.example.aux"
name = "AuxTest"
version = "1.0.0"

[[components]]
id = "core"
source = "dist/core"
"#,
        )
        .unwrap();

        let payload_path = dir.path().join("payload.tar.zst");
        let stub_path = dir.path().join("stub.bin");
        let out_exe = dir.path().join("Setup.exe");
        fs::write(&stub_path, b"MZfake_stub").unwrap();

        let summary = build_payload_archive_with_aux(
            &manifest,
            &[ArchiveFileSpec {
                rel_path: "app.exe".to_owned(),
                disk_path: app_file,
                component: "core".to_owned(),
                preserve_if_modified: false,
            }],
            &[
                AuxiliaryFileSpec {
                    archive_path: "templates/app.json.tmpl".to_owned(),
                    disk_path: tmpl_file.clone(),
                },
                AuxiliaryFileSpec {
                    archive_path: "db_migrations/0001_init.sql".to_owned(),
                    disk_path: mig_file,
                },
            ],
            None,
            &payload_path,
            3,
        )
        .unwrap();
        assert_eq!(summary.file_count, 1);
        assert_eq!(summary.aux_file_count, 2);

        // Invalid prefix and traversal must be rejected.
        assert!(
            build_payload_archive_with_aux(
                &manifest,
                &[],
                &[AuxiliaryFileSpec {
                    archive_path: "unknown/file.txt".to_owned(),
                    disk_path: tmpl_file.clone(),
                }],
                None,
                &payload_path,
                3,
            )
            .is_err()
        );
        assert!(validate_aux_archive_path("templates/../evil.txt").is_err());

        let footer =
            crate::container::pack_single_exe(&stub_path, &payload_path, &out_exe, 0).unwrap();
        let staging = dir.path().join("staging");
        let extracted = extract_payload_to_staging(&out_exe, &footer, None, &staging).unwrap();
        assert_eq!(extracted.files.len(), 1);
        assert_eq!(extracted.aux_files.len(), 2);
        let tmpl_out = extracted.aux_files.get("templates/app.json.tmpl").unwrap();
        assert_eq!(fs::read(tmpl_out).unwrap(), b"{}");
        let mig_out = extracted
            .aux_files
            .get("db_migrations/0001_init.sql")
            .unwrap();
        assert_eq!(fs::read(mig_out).unwrap(), b"CREATE TABLE t (id INTEGER);");
    }

    #[test]
    fn read_ui_bundle_extracts_brand_logo_and_skips_payload() {
        let dir = tempfile::tempdir().unwrap();
        let app_file = dir.path().join("app.exe");
        let logo_file = dir.path().join("logo.png");
        let icon_file = dir.path().join("app.ico");
        fs::write(&app_file, b"payload-binary").unwrap();
        fs::write(&logo_file, b"png-logo-bytes").unwrap();
        fs::write(&icon_file, b"ico-icon-bytes").unwrap();

        let manifest = TinPackManifest::from_toml_str(
            r#"
[app]
id = "com.example.brand"
name = "BrandApp"
version = "1.0.0"

[branding]
icon = "assets/app.ico"
logo = "assets/logo.png"

[[components]]
id = "core"
source = "dist/core"
"#,
        )
        .unwrap();

        let payload_path = dir.path().join("payload.tar.zst");
        let stub_path = dir.path().join("stub.bin");
        let out_exe = dir.path().join("Setup.exe");
        fs::write(&stub_path, b"MZfake_stub").unwrap();

        build_payload_archive_with_aux(
            &manifest,
            &[ArchiveFileSpec {
                rel_path: "app.exe".to_owned(),
                disk_path: app_file,
                component: "core".to_owned(),
                preserve_if_modified: false,
            }],
            &[
                AuxiliaryFileSpec {
                    archive_path: "branding/logo.png".to_owned(),
                    disk_path: logo_file,
                },
                AuxiliaryFileSpec {
                    archive_path: "branding/app.ico".to_owned(),
                    disk_path: icon_file,
                },
            ],
            None,
            &payload_path,
            3,
        )
        .unwrap();

        let footer =
            crate::container::pack_single_exe(&stub_path, &payload_path, &out_exe, 0).unwrap();
        let bundle = read_ui_bundle_from_packed_exe(&out_exe, &footer).unwrap();
        assert_eq!(bundle.manifest.app.name, "BrandApp");
        assert_eq!(
            bundle.logo_bytes.as_deref(),
            Some(b"png-logo-bytes".as_slice())
        );
    }
}
