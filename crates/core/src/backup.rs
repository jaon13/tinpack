//! Equipment snapshot backup and time-machine restore engine (`.tpbak`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tar::{Archive, Builder, EntryType, Header};

use crate::actions::DeployFileAction;
use crate::archive::{normalize_rel_key, validate_safe_rel_path};
use crate::db_migrate::backup_sqlite_safe;
use crate::error::{Result, TinPackError};
use crate::journal::{Action, ActionJournal, ActionOutcome, ExecutionContext};
use crate::logging::{RunLogger, now_unix};
use crate::receipt::{InstallReceipt, RECEIPT_FILENAME, sha256_file};

/// File extension used for TinPack snapshot archives.
pub const BACKUP_EXT: &str = "tpbak";
/// Internal manifest filename stored at the root of every `.tpbak` archive.
pub const SNAPSHOT_MANIFEST_FILE: &str = "snapshot.json";

const SNAPSHOT_SCHEMA_VERSION: u32 = 1;
const META_SUFFIX: &str = ".meta.json";
const FILES_PREFIX: &str = "files/";
const INCLUDE_PREFIX: &str = "include/";
const DB_PREFIX: &str = "db/";
const REGISTRY_META_ARCHIVE_PATH: &str = "meta/registry.json";
const SERVICE_META_ARCHIVE_PATH: &str = "meta/services.json";

static SNAPSHOT_SEQ: AtomicU64 = AtomicU64::new(0);

/// Classification of an entry stored inside a `.tpbak` snapshot archive.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SnapshotEntryKind {
    ReceiptFile,
    Receipt,
    IncludePath,
    Database,
    RegistryMeta,
    ServiceMeta,
}

/// Integrity and origin metadata for a single archived file inside a snapshot.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotFileEntry {
    pub archive_path: String,
    pub rel_path: String,
    pub kind: SnapshotEntryKind,
    pub sha256: String,
    pub size_bytes: u64,
}

/// Lightweight snapshot metadata persisted both inside `snapshot.json` and in `<id>.meta.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub id: String,
    pub app_id: String,
    pub version: String,
    pub tag: String,
    pub created_at_unix: u64,
    pub locked: bool,
    pub has_db: bool,
    pub file_count: usize,
    pub archive_size_bytes: u64,
    pub archive_sha256: String,
}

/// Full manifest embedded as `snapshot.json` inside every `.tpbak` archive.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotManifest {
    pub schema_version: u32,
    pub meta: SnapshotMeta,
    pub install_dir: String,
    pub files: Vec<SnapshotFileEntry>,
    pub registry_meta: Option<serde_json::Value>,
    pub service_meta: Option<serde_json::Value>,
}

/// Parameters controlling snapshot creation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotRequest {
    pub install_dir: PathBuf,
    pub store_dir: PathBuf,
    pub tag: String,
    pub locked: bool,
    pub include_paths: Vec<String>,
    pub exclude_globs: Vec<String>,
    pub include_db: bool,
    pub db_paths: Vec<PathBuf>,
    pub include_registry: bool,
    pub include_service_config: bool,
    pub compression_level: i32,
    pub max_snapshots: usize,
    pub registry_meta: Option<serde_json::Value>,
    pub service_meta: Option<serde_json::Value>,
}

impl Default for SnapshotRequest {
    fn default() -> Self {
        Self {
            install_dir: PathBuf::new(),
            store_dir: PathBuf::new(),
            tag: String::new(),
            locked: false,
            include_paths: Vec::new(),
            exclude_globs: Vec::new(),
            include_db: false,
            db_paths: Vec::new(),
            include_registry: false,
            include_service_config: false,
            compression_level: 3,
            max_snapshots: 5,
            registry_meta: None,
            service_meta: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlobToken {
    DoubleStarSlash,
    DoubleStar,
    Star,
    Question,
    Lit(char),
}

struct TempWorkDir {
    path: PathBuf,
}

impl TempWorkDir {
    fn new(prefix: &str) -> Result<Self> {
        let seq = SNAPSHOT_SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "tinpack-{prefix}-{}-{}-{seq}",
            std::process::id(),
            now_unix()
        ));
        fs::create_dir_all(&dir).map_err(|e| TinPackError::io(&dir, e))?;
        Ok(Self { path: dir })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempWorkDir {
    fn drop(&mut self) {
        if self.path.exists()
            && let Err(err) = fs::remove_dir_all(&self.path)
        {
            eprintln!(
                "tinpack warning: failed to remove temp dir {}: {err}",
                self.path.display()
            );
        }
    }
}

enum CollectedSource {
    Disk(PathBuf),
    Bytes(Vec<u8>),
}

struct CollectedEntry {
    source: CollectedSource,
    entry: SnapshotFileEntry,
}

/// Restores a database file (or external target) with rollback backup and SQLite WAL/SHM cleanup.
struct RestoreDatabaseAction {
    id: String,
    rel_path: String,
    staged_path: PathBuf,
    dest_path: PathBuf,
    backup_path: Option<PathBuf>,
    wal_backup: Option<(PathBuf, PathBuf)>,
    shm_backup: Option<(PathBuf, PathBuf)>,
    created_new: bool,
}

impl RestoreDatabaseAction {
    fn new(rel_path: String, staged_path: PathBuf, dest_path: PathBuf) -> Self {
        Self {
            id: format!("restore-db:{rel_path}"),
            rel_path,
            staged_path,
            dest_path,
            backup_path: None,
            wal_backup: None,
            shm_backup: None,
            created_new: false,
        }
    }
}

impl Action for RestoreDatabaseAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!(
            "restore database {} -> {}",
            self.rel_path,
            self.dest_path.display()
        )
    }

    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        if !self.staged_path.exists() {
            return Err(TinPackError::Backup(format!(
                "staged database missing: {}",
                self.staged_path.display()
            )));
        }
        Ok(())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        if self.dest_path.exists() {
            let bak = backup_slot(&ctx.backup_dir, &format!("db_{}", self.rel_path));
            copy_with_parents(&self.dest_path, &bak)?;
            self.backup_path = Some(bak);
        } else {
            self.created_new = true;
        }
        self.wal_backup = backup_and_remove_sidecar(&self.dest_path, "-wal", &ctx.backup_dir)?;
        self.shm_backup = backup_and_remove_sidecar(&self.dest_path, "-shm", &ctx.backup_dir)?;
        copy_with_parents(&self.staged_path, &self.dest_path)?;
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if let Some(bak) = self.backup_path.take() {
            copy_with_parents(&bak, &self.dest_path)?;
        } else if self.created_new && self.dest_path.exists() {
            fs::remove_file(&self.dest_path).map_err(|e| TinPackError::io(&self.dest_path, e))?;
        }
        if let Some((orig, bak)) = self.wal_backup.take() {
            copy_with_parents(&bak, &orig)?;
        }
        if let Some((orig, bak)) = self.shm_backup.take() {
            copy_with_parents(&bak, &orig)?;
        }
        Ok(())
    }
}

/// Match a relative path against a glob pattern supporting `*`, `**`, and `?`.
///
/// Both `pattern` and `path` are normalized to `/` separators and matched case-insensitively
/// for Windows compatibility. Uses O(P * S) dynamic programming to avoid backtracking blowups.
#[must_use]
pub fn glob_match(pattern: &str, path: &str) -> bool {
    let tokens = tokenize_glob(&pattern.replace('\\', "/").to_lowercase());
    let text: Vec<char> = path.replace('\\', "/").to_lowercase().chars().collect();
    let mut dp = vec![false; text.len() + 1];
    dp[0] = true;

    for token in tokens {
        let mut next = vec![false; text.len() + 1];
        match token {
            GlobToken::DoubleStarSlash => {
                let mut matched_any = false;
                for (si, &prev) in dp.iter().enumerate() {
                    if prev {
                        next[si] = true;
                        matched_any = true;
                    }
                    if si > 0 && text[si - 1] == '/' && matched_any {
                        next[si] = true;
                    }
                }
            }
            GlobToken::DoubleStar => {
                let mut matched_any = false;
                for (si, &prev) in dp.iter().enumerate() {
                    if prev {
                        matched_any = true;
                    }
                    if matched_any {
                        next[si] = true;
                    }
                }
            }
            GlobToken::Star => {
                let mut active = false;
                for (si, &prev) in dp.iter().enumerate() {
                    if prev {
                        active = true;
                    }
                    if active {
                        next[si] = true;
                    }
                    if si < text.len() && text[si] == '/' {
                        active = false;
                    }
                }
            }
            GlobToken::Question => {
                for (si, &ch) in text.iter().enumerate() {
                    if dp[si] && ch != '/' {
                        next[si + 1] = true;
                    }
                }
            }
            GlobToken::Lit(expected) => {
                for (si, &ch) in text.iter().enumerate() {
                    if dp[si] && ch == expected {
                        next[si + 1] = true;
                    }
                }
            }
        }
        dp = next;
    }

    dp[text.len()]
}

fn tokenize_glob(pattern: &str) -> Vec<GlobToken> {
    let chars: Vec<char> = pattern.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '*' && i + 1 < chars.len() && chars[i + 1] == '*' {
            if i + 2 < chars.len() && chars[i + 2] == '/' {
                tokens.push(GlobToken::DoubleStarSlash);
                i += 3;
            } else {
                tokens.push(GlobToken::DoubleStar);
                i += 2;
            }
        } else if chars[i] == '*' {
            tokens.push(GlobToken::Star);
            i += 1;
        } else if chars[i] == '?' {
            tokens.push(GlobToken::Question);
            i += 1;
        } else {
            tokens.push(GlobToken::Lit(chars[i]));
            i += 1;
        }
    }
    tokens
}

/// Create a Zstd-compressed `.tpbak` snapshot archive and `<id>.meta.json` sidecar in `store_dir`.
pub fn create_snapshot(req: &SnapshotRequest) -> Result<SnapshotMeta> {
    let receipt = InstallReceipt::load_optional(&req.install_dir)?
        .ok_or_else(|| TinPackError::ReceiptNotFound(req.install_dir.clone()))?;
    fs::create_dir_all(&req.store_dir).map_err(|e| TinPackError::io(&req.store_dir, e))?;

    let created_at = now_unix();
    let id = allocate_snapshot_id(&req.store_dir, created_at, &req.tag);
    let temp = TempWorkDir::new("snap")?;

    let (collected, has_db) = collect_snapshot_entries(req, &receipt, temp.path())?;
    let file_entries: Vec<SnapshotFileEntry> = collected.iter().map(|c| c.entry.clone()).collect();
    let file_count = file_entries.len();

    let mut meta = SnapshotMeta {
        id: id.clone(),
        app_id: receipt.app_id,
        version: receipt.version,
        tag: req.tag.clone(),
        created_at_unix: created_at,
        locked: req.locked,
        has_db,
        file_count,
        archive_size_bytes: 0,
        archive_sha256: String::new(),
    };

    let manifest = SnapshotManifest {
        schema_version: SNAPSHOT_SCHEMA_VERSION,
        meta: meta.clone(),
        install_dir: req.install_dir.to_string_lossy().into_owned(),
        files: file_entries,
        registry_meta: if req.include_registry {
            req.registry_meta.clone()
        } else {
            None
        },
        service_meta: if req.include_service_config {
            req.service_meta.clone()
        } else {
            None
        },
    };

    let tpbak_path = req.store_dir.join(format!("{id}.{BACKUP_EXT}"));
    let tpbak_tmp = req.store_dir.join(format!("{id}.{BACKUP_EXT}.tmp"));
    write_snapshot_archive(&tpbak_tmp, &manifest, &collected, req.compression_level)?;
    replace_file_atomic(&tpbak_tmp, &tpbak_path)?;

    let archive_size_bytes = fs::metadata(&tpbak_path)
        .map_err(|e| TinPackError::io(&tpbak_path, e))?
        .len();
    let archive_sha256 = sha256_file(&tpbak_path)?;
    meta.archive_size_bytes = archive_size_bytes;
    meta.archive_sha256 = archive_sha256;

    write_sidecar_atomic(&req.store_dir, &meta)?;

    if req.max_snapshots > 0 {
        prune_snapshots(&req.store_dir, req.max_snapshots)?;
    }

    Ok(meta)
}

/// List all snapshots in `store_dir` using O(1) sidecar metadata, sorted newest first.
pub fn list_snapshots(store_dir: &Path) -> Result<Vec<SnapshotMeta>> {
    if !store_dir.exists() {
        return Ok(Vec::new());
    }
    let mut snapshots = Vec::new();
    for entry_res in fs::read_dir(store_dir).map_err(|e| TinPackError::io(store_dir, e))? {
        let entry = entry_res.map_err(|e| TinPackError::io(store_dir, e))?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let Some(id) = name.strip_suffix(META_SUFFIX) else {
            continue;
        };
        let archive_path = store_dir.join(format!("{id}.{BACKUP_EXT}"));
        if !archive_path.is_file() {
            continue;
        }
        let bytes = fs::read(&path).map_err(|e| TinPackError::io(&path, e))?;
        let meta: SnapshotMeta = serde_json::from_slice(&bytes)?;
        snapshots.push(meta);
    }

    snapshots.sort_by(|a, b| {
        b.created_at_unix
            .cmp(&a.created_at_unix)
            .then_with(|| b.id.cmp(&a.id))
    });
    Ok(snapshots)
}

/// Read and validate `snapshot.json` from a `.tpbak` archive, verifying sidecar SHA-256 if present.
pub fn inspect_snapshot(tpbak_path: &Path) -> Result<SnapshotManifest> {
    if !tpbak_path.is_file() {
        return Err(TinPackError::Backup(format!(
            "snapshot archive not found: {}",
            tpbak_path.display()
        )));
    }
    let sidecar = verify_sidecar_if_present(tpbak_path)?;
    let mut manifest = read_manifest_from_archive(tpbak_path)?;
    validate_snapshot_manifest(&manifest)?;

    if let Some(sc) = sidecar {
        manifest.meta.locked = sc.locked;
        manifest.meta.archive_size_bytes = sc.archive_size_bytes;
        manifest.meta.archive_sha256 = sc.archive_sha256;
    } else {
        manifest.meta.archive_size_bytes = fs::metadata(tpbak_path)
            .map_err(|e| TinPackError::io(tpbak_path, e))?
            .len();
        manifest.meta.archive_sha256 = sha256_file(tpbak_path)?;
    }

    Ok(manifest)
}

/// Resolve a snapshot ID or direct `.tpbak` file path.
pub fn find_snapshot_path(store_dir: &Path, id_or_path: &str) -> Result<PathBuf> {
    let direct = Path::new(id_or_path);
    if direct.is_file() {
        return Ok(direct.to_path_buf());
    }
    validate_snapshot_id(id_or_path)?;
    let candidate = store_dir.join(format!("{id_or_path}.{BACKUP_EXT}"));
    if candidate.is_file() {
        Ok(candidate)
    } else {
        Err(TinPackError::Backup(format!(
            "snapshot not found: {id_or_path}"
        )))
    }
}

/// Mark a snapshot as golden/locked so automatic pruning never removes it.
pub fn lock_snapshot(store_dir: &Path, id: &str) -> Result<SnapshotMeta> {
    set_snapshot_locked(store_dir, id, true)
}

/// Remove the golden/locked flag from a snapshot so it can be pruned normally.
pub fn unlock_snapshot(store_dir: &Path, id: &str) -> Result<SnapshotMeta> {
    set_snapshot_locked(store_dir, id, false)
}

fn set_snapshot_locked(store_dir: &Path, id: &str, locked: bool) -> Result<SnapshotMeta> {
    validate_snapshot_id(id)?;
    let meta_path = sidecar_path(store_dir, id);
    if !meta_path.is_file() {
        return Err(TinPackError::Backup(format!(
            "snapshot metadata not found for id '{id}'"
        )));
    }
    let bytes = fs::read(&meta_path).map_err(|e| TinPackError::io(&meta_path, e))?;
    let mut meta: SnapshotMeta = serde_json::from_slice(&bytes)?;
    meta.locked = locked;
    write_sidecar_atomic(store_dir, &meta)?;
    Ok(meta)
}

/// Delete oldest unlocked snapshots beyond `max_snapshots`. Locked snapshots are NEVER pruned.
///
/// Passing `max_snapshots == 0` disables pruning (unlimited retention).
pub fn prune_snapshots(store_dir: &Path, max_snapshots: usize) -> Result<Vec<String>> {
    if max_snapshots == 0 {
        return Ok(Vec::new());
    }
    let snapshots = list_snapshots(store_dir)?;
    if snapshots.len() <= max_snapshots {
        return Ok(Vec::new());
    }

    let to_remove = snapshots.len() - max_snapshots;
    let mut removed = Vec::new();
    for meta in snapshots.into_iter().rev() {
        if removed.len() >= to_remove {
            break;
        }
        if meta.locked {
            continue;
        }
        let archive_path = store_dir.join(format!("{}.{BACKUP_EXT}", meta.id));
        let meta_path = sidecar_path(store_dir, &meta.id);
        if archive_path.exists() {
            fs::remove_file(&archive_path).map_err(|e| TinPackError::io(&archive_path, e))?;
        }
        if meta_path.exists() {
            fs::remove_file(&meta_path).map_err(|e| TinPackError::io(&meta_path, e))?;
        }
        removed.push(meta.id);
    }
    Ok(removed)
}

/// Restore files and databases from a `.tpbak` snapshot using the transactional `ActionJournal`.
pub fn restore_snapshot(
    store_dir: &Path,
    id_or_path: &str,
    install_dir: &Path,
    db_restore_map: &BTreeMap<String, PathBuf>,
    backup_before_restore: bool,
    logger: &RunLogger,
) -> Result<SnapshotMeta> {
    let tpbak_path = find_snapshot_path(store_dir, id_or_path)?;
    let sidecar = verify_sidecar_if_present(&tpbak_path)?;
    logger.info(&format!("restoring snapshot from {}", tpbak_path.display()));

    let work = TempWorkDir::new("restore")?;
    let extract_dir = work.path().join("extracted");
    let journal_backup_dir = work.path().join("rollback");
    fs::create_dir_all(&extract_dir).map_err(|e| TinPackError::io(&extract_dir, e))?;
    fs::create_dir_all(&journal_backup_dir)
        .map_err(|e| TinPackError::io(&journal_backup_dir, e))?;

    let mut manifest = extract_and_verify_snapshot(&tpbak_path, &extract_dir)?;
    if let Some(sc) = sidecar {
        manifest.meta.locked = sc.locked;
        manifest.meta.archive_size_bytes = sc.archive_size_bytes;
        manifest.meta.archive_sha256 = sc.archive_sha256;
    } else {
        manifest.meta.archive_size_bytes = fs::metadata(&tpbak_path)
            .map_err(|e| TinPackError::io(&tpbak_path, e))?
            .len();
        manifest.meta.archive_sha256 = sha256_file(&tpbak_path)?;
    }

    if backup_before_restore && install_dir.join(RECEIPT_FILENAME).is_file() {
        let existing_dbs: Vec<PathBuf> = db_restore_map
            .values()
            .filter(|p| p.is_file())
            .cloned()
            .collect();
        let pre_req = SnapshotRequest {
            install_dir: install_dir.to_path_buf(),
            store_dir: store_dir.to_path_buf(),
            tag: "pre-restore".to_owned(),
            locked: false,
            include_paths: Vec::new(),
            exclude_globs: Vec::new(),
            include_db: !existing_dbs.is_empty(),
            db_paths: existing_dbs,
            include_registry: false,
            include_service_config: false,
            compression_level: 3,
            max_snapshots: 0,
            registry_meta: None,
            service_meta: None,
        };
        let safety_meta = create_snapshot(&pre_req)?;
        logger.info(&format!(
            "created pre-restore safety snapshot {}",
            safety_meta.id
        ));
    }

    let mut actions: Vec<Box<dyn Action>> = Vec::new();
    for file_entry in &manifest.files {
        let safe_archive = validate_safe_rel_path(&file_entry.archive_path)?;
        let staged_path = extract_dir.join(safe_archive);
        match file_entry.kind {
            SnapshotEntryKind::ReceiptFile
            | SnapshotEntryKind::Receipt
            | SnapshotEntryKind::IncludePath => {
                actions.push(Box::new(DeployFileAction::new(
                    file_entry.rel_path.clone(),
                    staged_path,
                    "restore",
                )));
            }
            SnapshotEntryKind::Database => {
                let dest = resolve_db_restore_dest(install_dir, file_entry, db_restore_map)?;
                actions.push(Box::new(RestoreDatabaseAction::new(
                    file_entry.rel_path.clone(),
                    staged_path,
                    dest,
                )));
            }
            SnapshotEntryKind::RegistryMeta | SnapshotEntryKind::ServiceMeta => {}
        }
    }

    let mut ctx = ExecutionContext {
        install_dir: install_dir.to_path_buf(),
        backup_dir: journal_backup_dir,
        dry_run: false,
        logger,
    };
    ActionJournal::execute_plan(actions, &mut ctx)?;
    Ok(manifest.meta)
}

/// Export a snapshot `.tpbak` archive to a destination directory or explicit file path.
pub fn export_snapshot(store_dir: &Path, id: &str, dest_dir_or_file: &Path) -> Result<PathBuf> {
    validate_snapshot_id(id)?;
    let src = find_snapshot_path(store_dir, id)?;
    let dest = if dest_dir_or_file.is_dir() || dest_dir_or_file.extension().is_none() {
        fs::create_dir_all(dest_dir_or_file).map_err(|e| TinPackError::io(dest_dir_or_file, e))?;
        dest_dir_or_file.join(format!("{id}.{BACKUP_EXT}"))
    } else {
        dest_dir_or_file.to_path_buf()
    };
    copy_with_parents(&src, &dest)?;
    Ok(dest)
}

/// Import an external `.tpbak` archive into `store_dir`, verifying integrity and writing its sidecar.
pub fn import_snapshot(src_tpbak: &Path, store_dir: &Path) -> Result<SnapshotMeta> {
    let manifest = inspect_snapshot(src_tpbak)?;
    validate_snapshot_id(&manifest.meta.id)?;
    fs::create_dir_all(store_dir).map_err(|e| TinPackError::io(store_dir, e))?;

    let dest_path = store_dir.join(format!("{}.{BACKUP_EXT}", manifest.meta.id));
    if !paths_refer_to_same_file(src_tpbak, &dest_path) {
        let dest_tmp = store_dir.join(format!("{}.{BACKUP_EXT}.tmp", manifest.meta.id));
        copy_with_parents(src_tpbak, &dest_tmp)?;
        replace_file_atomic(&dest_tmp, &dest_path)?;
    }

    let mut meta = manifest.meta;
    meta.archive_size_bytes = fs::metadata(&dest_path)
        .map_err(|e| TinPackError::io(&dest_path, e))?
        .len();
    meta.archive_sha256 = sha256_file(&dest_path)?;
    write_sidecar_atomic(store_dir, &meta)?;
    Ok(meta)
}

fn collect_snapshot_entries(
    req: &SnapshotRequest,
    receipt: &InstallReceipt,
    temp_dir: &Path,
) -> Result<(Vec<CollectedEntry>, bool)> {
    let mut entries = Vec::new();
    let mut seen_rel_lower = BTreeSet::new();

    // 1. Always capture install-receipt.json
    let receipt_path = req.install_dir.join(RECEIPT_FILENAME);
    let receipt_rel = validate_safe_rel_path(RECEIPT_FILENAME)?;
    let receipt_key = normalize_rel_key(&receipt_rel);
    seen_rel_lower.insert(receipt_key.to_lowercase());
    entries.push(build_disk_entry(
        &receipt_path,
        format!("{FILES_PREFIX}{receipt_key}"),
        receipt_key,
        SnapshotEntryKind::Receipt,
    )?);

    // 2. Receipt-tracked files
    for rec in &receipt.files {
        let safe_rel = validate_safe_rel_path(&rec.rel_path)?;
        let rel_key = normalize_rel_key(&safe_rel);
        let disk_path = req.install_dir.join(&safe_rel);
        if !disk_path.is_file() {
            continue;
        }
        if !seen_rel_lower.insert(rel_key.to_lowercase()) {
            continue;
        }
        entries.push(build_disk_entry(
            &disk_path,
            format!("{FILES_PREFIX}{rel_key}"),
            rel_key,
            SnapshotEntryKind::ReceiptFile,
        )?);
    }

    // 3. Matching include_paths (filtered by exclude_globs)
    let include_rel_paths =
        collect_include_files(&req.install_dir, &req.include_paths, &req.exclude_globs)?;
    for rel_key in include_rel_paths {
        if !seen_rel_lower.insert(rel_key.to_lowercase()) {
            continue;
        }
        let safe_rel = validate_safe_rel_path(&rel_key)?;
        let disk_path = req.install_dir.join(&safe_rel);
        if !disk_path.is_file() {
            continue;
        }
        entries.push(build_disk_entry(
            &disk_path,
            format!("{INCLUDE_PREFIX}{rel_key}"),
            rel_key,
            SnapshotEntryKind::IncludePath,
        )?);
    }

    // 4. Optional SQLite safe database snapshots
    let mut has_db = false;
    if req.include_db {
        let db_temp_dir = temp_dir.join("db");
        fs::create_dir_all(&db_temp_dir).map_err(|e| TinPackError::io(&db_temp_dir, e))?;
        for (idx, db_path) in req.db_paths.iter().enumerate() {
            if !db_path.is_file() {
                continue;
            }
            let db_rel = derive_db_rel_key(&req.install_dir, db_path, idx)?;
            let safe_db_rel = validate_safe_rel_path(&db_rel)?;
            let safe_db_key = normalize_rel_key(&safe_db_rel);
            let backup_file = db_temp_dir.join(format!("db_{idx}.sqlite"));
            backup_sqlite_safe(db_path, &backup_file)?;
            entries.push(build_disk_entry(
                &backup_file,
                format!("{DB_PREFIX}{safe_db_key}"),
                safe_db_key,
                SnapshotEntryKind::Database,
            )?);
            has_db = true;
        }
    }

    // 5. Optional registry metadata JSON
    if req.include_registry
        && let Some(ref value) = req.registry_meta
    {
        let bytes = serde_json::to_vec_pretty(value)?;
        entries.push(build_bytes_entry(
            bytes,
            REGISTRY_META_ARCHIVE_PATH.to_owned(),
            REGISTRY_META_ARCHIVE_PATH.to_owned(),
            SnapshotEntryKind::RegistryMeta,
        ));
    }

    // 6. Optional service config metadata JSON
    if req.include_service_config
        && let Some(ref value) = req.service_meta
    {
        let bytes = serde_json::to_vec_pretty(value)?;
        entries.push(build_bytes_entry(
            bytes,
            SERVICE_META_ARCHIVE_PATH.to_owned(),
            SERVICE_META_ARCHIVE_PATH.to_owned(),
            SnapshotEntryKind::ServiceMeta,
        ));
    }

    Ok((entries, has_db))
}

fn collect_include_files(
    install_dir: &Path,
    include_paths: &[String],
    exclude_globs: &[String],
) -> Result<Vec<String>> {
    if include_paths.is_empty() || !install_dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut all_files: Option<Vec<String>> = None;
    let mut matched = BTreeSet::new();

    for raw_pattern in include_paths {
        let trimmed = raw_pattern.trim();
        if trimmed.is_empty() {
            continue;
        }
        let has_glob = trimmed.contains('*') || trimmed.contains('?');
        if has_glob {
            // Reject parent traversal or drive prefixes inside glob patterns.
            if trimmed.contains(':') || trimmed.starts_with('/') || trimmed.starts_with('\\') {
                return Err(TinPackError::UnsafePath(trimmed.to_owned()));
            }
            if trimmed.replace('\\', "/").split('/').any(|s| s == "..") {
                return Err(TinPackError::UnsafePath(trimmed.to_owned()));
            }
            let files = match all_files {
                Some(ref list) => list,
                None => {
                    let mut walked = Vec::new();
                    walk_dir_rel(install_dir, install_dir, &mut walked)?;
                    all_files.insert(walked)
                }
            };
            for rel in files {
                if glob_match(trimmed, rel) && !is_excluded(rel, exclude_globs) {
                    matched.insert(rel.clone());
                }
            }
        } else {
            let safe_rel = validate_safe_rel_path(trimmed)?;
            let target = install_dir.join(&safe_rel);
            if target.is_file() {
                let rel = normalize_rel_key(&safe_rel);
                if !is_excluded(&rel, exclude_globs) {
                    matched.insert(rel);
                }
            } else if target.is_dir() {
                let mut walked = Vec::new();
                walk_dir_rel(install_dir, &target, &mut walked)?;
                for rel in walked {
                    if !is_excluded(&rel, exclude_globs) {
                        matched.insert(rel);
                    }
                }
            }
        }
    }

    Ok(matched.into_iter().collect())
}

fn walk_dir_rel(root: &Path, current: &Path, out: &mut Vec<String>) -> Result<()> {
    for entry_res in fs::read_dir(current).map_err(|e| TinPackError::io(current, e))? {
        let entry = entry_res.map_err(|e| TinPackError::io(current, e))?;
        let path = entry.path();
        if path.is_dir() {
            walk_dir_rel(root, &path, out)?;
        } else if path.is_file()
            && let Ok(rel) = path.strip_prefix(root)
        {
            out.push(normalize_rel_key(rel));
        }
    }
    Ok(())
}

fn is_excluded(rel_path: &str, exclude_globs: &[String]) -> bool {
    exclude_globs
        .iter()
        .any(|pat| glob_match(pat.trim(), rel_path))
}

fn derive_db_rel_key(install_dir: &Path, db_path: &Path, idx: usize) -> Result<String> {
    if let Ok(rel) = db_path.strip_prefix(install_dir) {
        let key = normalize_rel_key(rel);
        if !key.is_empty() {
            return Ok(key);
        }
    }
    let file_name = db_path
        .file_name()
        .and_then(|n| n.to_str())
        .map(sanitize_db_filename)
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| format!("database_{idx}.db"));
    Ok(file_name)
}

fn resolve_db_restore_dest(
    install_dir: &Path,
    entry: &SnapshotFileEntry,
    db_restore_map: &BTreeMap<String, PathBuf>,
) -> Result<PathBuf> {
    if let Some(mapped) = db_restore_map.get(&entry.rel_path) {
        return Ok(mapped.clone());
    }
    if let Some(mapped) = db_restore_map.get(&entry.archive_path) {
        return Ok(mapped.clone());
    }
    if let Some(file_name) = Path::new(&entry.rel_path)
        .file_name()
        .and_then(|n| n.to_str())
        && let Some(mapped) = db_restore_map.get(file_name)
    {
        return Ok(mapped.clone());
    }
    let safe_rel = validate_safe_rel_path(&entry.rel_path)?;
    Ok(install_dir.join(safe_rel))
}

fn build_disk_entry(
    disk_path: &Path,
    archive_path: String,
    rel_path: String,
    kind: SnapshotEntryKind,
) -> Result<CollectedEntry> {
    let sha256 = sha256_file(disk_path)?;
    let size_bytes = fs::metadata(disk_path)
        .map_err(|e| TinPackError::io(disk_path, e))?
        .len();
    Ok(CollectedEntry {
        source: CollectedSource::Disk(disk_path.to_path_buf()),
        entry: SnapshotFileEntry {
            archive_path,
            rel_path,
            kind,
            sha256,
            size_bytes,
        },
    })
}

fn build_bytes_entry(
    bytes: Vec<u8>,
    archive_path: String,
    rel_path: String,
    kind: SnapshotEntryKind,
) -> CollectedEntry {
    let size_bytes = bytes.len() as u64;
    let mut hasher = Sha256::new();
    hasher.update(&bytes);
    let sha256 = hex::encode(hasher.finalize());
    CollectedEntry {
        source: CollectedSource::Bytes(bytes),
        entry: SnapshotFileEntry {
            archive_path,
            rel_path,
            kind,
            sha256,
            size_bytes,
        },
    }
}

fn write_snapshot_archive(
    out_path: &Path,
    manifest: &SnapshotManifest,
    entries: &[CollectedEntry],
    compression_level: i32,
) -> Result<()> {
    let out_file = File::create(out_path).map_err(|e| TinPackError::io(out_path, e))?;
    let level = compression_level.clamp(1, 19);
    let mut encoder =
        zstd::Encoder::new(out_file, level).map_err(|e| TinPackError::io(out_path, e))?;
    if level >= 6 {
        encoder
            .long_distance_matching(true)
            .map_err(|e| TinPackError::io(out_path, e))?;
        encoder
            .window_log(26)
            .map_err(|e| TinPackError::io(out_path, e))?;
    }
    let mut builder = Builder::new(encoder);

    let manifest_bytes = serde_json::to_vec_pretty(manifest)?;
    append_tar_bytes(
        &mut builder,
        SNAPSHOT_MANIFEST_FILE,
        &manifest_bytes,
        out_path,
    )?;

    for item in entries {
        let safe_arch = validate_safe_rel_path(&item.entry.archive_path)?;
        let arch_key = normalize_rel_key(&safe_arch);
        match &item.source {
            CollectedSource::Disk(disk_path) => {
                let mut f = File::open(disk_path).map_err(|e| TinPackError::io(disk_path, e))?;
                builder
                    .append_file(&arch_key, &mut f)
                    .map_err(|e| TinPackError::io(out_path, e))?;
            }
            CollectedSource::Bytes(bytes) => {
                append_tar_bytes(&mut builder, &arch_key, bytes, out_path)?;
            }
        }
    }

    let encoder = builder
        .into_inner()
        .map_err(|e| TinPackError::io(out_path, e))?;
    let inner = encoder
        .finish()
        .map_err(|e| TinPackError::io(out_path, e))?;
    inner
        .sync_all()
        .map_err(|e| TinPackError::io(out_path, e))?;
    Ok(())
}

fn read_manifest_from_archive(tpbak_path: &Path) -> Result<SnapshotManifest> {
    let file = File::open(tpbak_path).map_err(|e| TinPackError::io(tpbak_path, e))?;
    let mut decoder = zstd::Decoder::new(file).map_err(|e| TinPackError::io(tpbak_path, e))?;
    decoder
        .window_log_max(27)
        .map_err(|e| TinPackError::io(tpbak_path, e))?;
    let mut archive = Archive::new(decoder);

    for entry_res in archive
        .entries()
        .map_err(|e| TinPackError::io(tpbak_path, e))?
    {
        let mut entry = entry_res.map_err(|e| TinPackError::io(tpbak_path, e))?;
        let raw_path = entry
            .path()
            .map_err(|e| TinPackError::io(tpbak_path, e))?
            .to_string_lossy()
            .into_owned();
        if raw_path == SNAPSHOT_MANIFEST_FILE {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TinPackError::io(tpbak_path, e))?;
            let manifest: SnapshotManifest = serde_json::from_slice(&buf)?;
            return Ok(manifest);
        }
    }

    Err(TinPackError::Backup(format!(
        "{SNAPSHOT_MANIFEST_FILE} missing from {}",
        tpbak_path.display()
    )))
}

fn extract_and_verify_snapshot(tpbak_path: &Path, extract_dir: &Path) -> Result<SnapshotManifest> {
    let file = File::open(tpbak_path).map_err(|e| TinPackError::io(tpbak_path, e))?;
    let mut decoder = zstd::Decoder::new(file).map_err(|e| TinPackError::io(tpbak_path, e))?;
    decoder
        .window_log_max(27)
        .map_err(|e| TinPackError::io(tpbak_path, e))?;
    let mut archive = Archive::new(decoder);

    let mut manifest: Option<SnapshotManifest> = None;

    for entry_res in archive
        .entries()
        .map_err(|e| TinPackError::io(tpbak_path, e))?
    {
        let mut entry = entry_res.map_err(|e| TinPackError::io(tpbak_path, e))?;
        let entry_type = entry.header().entry_type();
        let raw_path = entry
            .path()
            .map_err(|e| TinPackError::io(tpbak_path, e))?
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
        if norm_key == SNAPSHOT_MANIFEST_FILE {
            let mut buf = Vec::new();
            entry
                .read_to_end(&mut buf)
                .map_err(|e| TinPackError::io(tpbak_path, e))?;
            let parsed: SnapshotManifest = serde_json::from_slice(&buf)?;
            validate_snapshot_manifest(&parsed)?;
            manifest = Some(parsed);
        } else {
            let dest = extract_dir.join(&safe_rel);
            copy_reader_to_file(&mut entry, &dest)?;
        }
    }

    let manifest = manifest.ok_or_else(|| {
        TinPackError::Backup(format!(
            "{SNAPSHOT_MANIFEST_FILE} missing from {}",
            tpbak_path.display()
        ))
    })?;

    for file_entry in &manifest.files {
        let safe_arch = validate_safe_rel_path(&file_entry.archive_path)?;
        let extracted_path = extract_dir.join(safe_arch);
        if !extracted_path.is_file() {
            return Err(TinPackError::Backup(format!(
                "missing archived file '{}'",
                file_entry.archive_path
            )));
        }
        let actual_sha = sha256_file(&extracted_path)?;
        if actual_sha != file_entry.sha256 {
            return Err(TinPackError::IntegrityMismatch {
                expected: file_entry.sha256.clone(),
                actual: actual_sha,
            });
        }
    }

    Ok(manifest)
}

fn validate_snapshot_manifest(manifest: &SnapshotManifest) -> Result<()> {
    if manifest.schema_version != SNAPSHOT_SCHEMA_VERSION {
        return Err(TinPackError::Backup(format!(
            "unsupported snapshot schema_version: {}",
            manifest.schema_version
        )));
    }
    validate_snapshot_id(&manifest.meta.id)?;
    for entry in &manifest.files {
        validate_safe_rel_path(&entry.archive_path)?;
        validate_safe_rel_path(&entry.rel_path)?;
    }
    Ok(())
}

fn verify_sidecar_if_present(tpbak_path: &Path) -> Result<Option<SnapshotMeta>> {
    let Some(meta_path) = sidecar_path_for_archive(tpbak_path) else {
        return Ok(None);
    };
    if !meta_path.is_file() {
        return Ok(None);
    }
    let bytes = fs::read(&meta_path).map_err(|e| TinPackError::io(&meta_path, e))?;
    let meta: SnapshotMeta = serde_json::from_slice(&bytes)?;
    if !meta.archive_sha256.is_empty() {
        let actual = sha256_file(tpbak_path)?;
        if actual != meta.archive_sha256 {
            return Err(TinPackError::IntegrityMismatch {
                expected: meta.archive_sha256,
                actual,
            });
        }
    }
    Ok(Some(meta))
}

fn sidecar_path(store_dir: &Path, id: &str) -> PathBuf {
    store_dir.join(format!("{id}{META_SUFFIX}"))
}

fn sidecar_path_for_archive(tpbak_path: &Path) -> Option<PathBuf> {
    let file_name = tpbak_path.file_name()?.to_str()?;
    let stem = file_name.strip_suffix(&format!(".{BACKUP_EXT}"))?;
    let parent = tpbak_path.parent()?;
    Some(parent.join(format!("{stem}{META_SUFFIX}")))
}

fn write_sidecar_atomic(store_dir: &Path, meta: &SnapshotMeta) -> Result<()> {
    let target = sidecar_path(store_dir, &meta.id);
    let tmp = store_dir.join(format!("{}{META_SUFFIX}.tmp", meta.id));
    let bytes = serde_json::to_vec_pretty(meta)?;
    {
        let mut f = File::create(&tmp).map_err(|e| TinPackError::io(&tmp, e))?;
        f.write_all(&bytes).map_err(|e| TinPackError::io(&tmp, e))?;
        f.sync_all().map_err(|e| TinPackError::io(&tmp, e))?;
    }
    replace_file_atomic(&tmp, &target)
}

fn allocate_snapshot_id(store_dir: &Path, created_at: u64, tag: &str) -> String {
    let safe_tag = sanitize_filename(tag);
    loop {
        let seq = SNAPSHOT_SEQ.fetch_add(1, Ordering::Relaxed);
        let id = if safe_tag.is_empty() {
            format!("{created_at}-{seq:06}")
        } else {
            format!("{created_at}-{seq:06}-{safe_tag}")
        };
        if !store_dir.join(format!("{id}.{BACKUP_EXT}")).exists() {
            return id;
        }
    }
}

fn validate_snapshot_id(id: &str) -> Result<()> {
    if id.is_empty()
        || id.contains('/')
        || id.contains('\\')
        || id.contains(':')
        || id.contains("..")
        || id.chars().any(|c| c.is_control())
    {
        return Err(TinPackError::UnsafePath(format!(
            "invalid snapshot id: {id}"
        )));
    }
    Ok(())
}

fn sanitize_filename(input: &str) -> String {
    input
        .chars()
        .filter_map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                Some(c)
            } else if c.is_whitespace() || c == '.' {
                Some('_')
            } else {
                None
            }
        })
        .collect::<String>()
        .trim_matches('_')
        .to_owned()
}

fn sanitize_db_filename(input: &str) -> String {
    let cleaned: String = input
        .chars()
        .filter_map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                Some(c)
            } else if c.is_whitespace() {
                Some('_')
            } else {
                None
            }
        })
        .collect();
    cleaned.replace("..", "_").trim_matches('.').to_owned()
}

fn append_tar_bytes<W: Write>(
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

fn copy_reader_to_file<R: Read>(reader: &mut R, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    let mut out = File::create(dest).map_err(|e| TinPackError::io(dest, e))?;
    io::copy(reader, &mut out).map_err(|e| TinPackError::io(dest, e))?;
    out.sync_all().map_err(|e| TinPackError::io(dest, e))?;
    Ok(())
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

fn replace_file_atomic(tmp: &Path, target: &Path) -> Result<()> {
    if target.exists() {
        fs::remove_file(target).map_err(|e| TinPackError::io(target, e))?;
    }
    fs::rename(tmp, target).map_err(|e| TinPackError::io(target, e))?;
    Ok(())
}

fn backup_slot(backup_dir: &Path, rel_path: &str) -> PathBuf {
    let safe_name = rel_path.replace(['/', '\\', ':'], "_");
    backup_dir.join(safe_name)
}

fn backup_and_remove_sidecar(
    db_path: &Path,
    suffix: &str,
    backup_dir: &Path,
) -> Result<Option<(PathBuf, PathBuf)>> {
    let mut sidecar_os = db_path.as_os_str().to_os_string();
    sidecar_os.push(suffix);
    let sidecar = PathBuf::from(sidecar_os);
    if !sidecar.exists() {
        return Ok(None);
    }
    let name = sidecar
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| format!("db{suffix}"));
    let bak = backup_slot(backup_dir, &name);
    copy_with_parents(&sidecar, &bak)?;
    fs::remove_file(&sidecar).map_err(|e| TinPackError::io(&sidecar, e))?;
    Ok(Some((sidecar, bak)))
}

fn paths_refer_to_same_file(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::InstallScope;
    use crate::receipt::InstalledFileRecord;

    fn write_test_install(install_dir: &Path, version: &str) -> InstallReceipt {
        fs::create_dir_all(install_dir.join("config")).unwrap();
        fs::create_dir_all(install_dir.join("logs")).unwrap();
        let exe_path = install_dir.join("app.exe");
        let cfg_path = install_dir.join("config/settings.json");
        let log_path = install_dir.join("logs/app.log");
        fs::write(&exe_path, format!("bin-{version}")).unwrap();
        fs::write(&cfg_path, format!("{{\"version\":\"{version}\"}}")).unwrap();
        fs::write(&log_path, b"debug log").unwrap();

        let receipt = InstallReceipt::new(
            "com.example.snaptest".to_owned(),
            version.to_owned(),
            InstallScope::PerUser,
            install_dir.to_string_lossy().into_owned(),
            vec!["core".to_owned()],
            BTreeMap::new(),
            vec![InstalledFileRecord {
                rel_path: "app.exe".to_owned(),
                component: "core".to_owned(),
                sha256: sha256_file(&exe_path).unwrap(),
                preserve_if_modified: false,
            }],
        );
        receipt.save_atomic(install_dir).unwrap();
        receipt
    }

    #[test]
    fn glob_match_supports_wildcards_and_case_insensitivity() {
        assert!(glob_match("*.log", "app.log"));
        assert!(glob_match("*.LOG", "App.log"));
        assert!(!glob_match("*.log", "logs/app.log"));
        assert!(glob_match("**/*.log", "app.log"));
        assert!(glob_match("**/*.log", "a/b/c/app.log"));
        assert!(glob_match("config/**", "config/sub/settings.json"));
        assert!(glob_match("config/**", "CONFIG\\sub\\settings.json"));
        assert!(glob_match("a/**/b", "a/b"));
        assert!(glob_match("a/**/b", "a/x/y/b"));
        assert!(!glob_match("a/**/b", "a/xb"));
        assert!(glob_match("file?.txt", "file1.txt"));
        assert!(!glob_match("file?.txt", "file/.txt"));
        assert!(!glob_match("file?.txt", "file12.txt"));
    }

    #[test]
    fn snapshot_create_inspect_lock_prune_export_import() {
        let tmp = tempfile::tempdir().unwrap();
        let install_dir = tmp.path().join("install");
        let store_dir = tmp.path().join("store");
        let export_dir = tmp.path().join("usb");
        let imported_store = tmp.path().join("imported");
        write_test_install(&install_dir, "1.0.0");

        let make_req = |tag: &str, locked: bool, max_snapshots: usize| SnapshotRequest {
            install_dir: install_dir.clone(),
            store_dir: store_dir.clone(),
            tag: tag.to_owned(),
            locked,
            include_paths: vec!["config/**".to_owned(), "logs/**".to_owned()],
            exclude_globs: vec!["**/*.log".to_owned()],
            include_db: false,
            db_paths: Vec::new(),
            include_registry: true,
            include_service_config: true,
            compression_level: 3,
            max_snapshots,
            registry_meta: Some(serde_json::json!({"key": "value"})),
            service_meta: Some(serde_json::json!({"service": "demo"})),
        };

        let s1 = create_snapshot(&make_req("golden", true, 0)).unwrap();
        let s2 = create_snapshot(&make_req("old", false, 0)).unwrap();
        let s3 = create_snapshot(&make_req("mid", false, 0)).unwrap();
        let s4 = create_snapshot(&make_req("new", false, 2)).unwrap();

        let listed = list_snapshots(&store_dir).unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed.iter().any(|m| m.id == s1.id && m.locked));
        assert!(listed.iter().any(|m| m.id == s4.id && !m.locked));
        assert!(!listed.iter().any(|m| m.id == s2.id));
        assert!(!listed.iter().any(|m| m.id == s3.id));

        // Toggle lock/unlock on s4
        let locked_s4 = lock_snapshot(&store_dir, &s4.id).unwrap();
        assert!(locked_s4.locked);
        let unlocked_s4 = unlock_snapshot(&store_dir, &s4.id).unwrap();
        assert!(!unlocked_s4.locked);

        // Verify inspect_snapshot excludes *.log and captures registry/service metadata
        let s4_path = find_snapshot_path(&store_dir, &s4.id).unwrap();
        let manifest = inspect_snapshot(&s4_path).unwrap();
        assert!(
            manifest
                .files
                .iter()
                .any(|f| f.rel_path == "config/settings.json")
        );
        assert!(!manifest.files.iter().any(|f| f.rel_path.ends_with(".log")));
        assert!(manifest.registry_meta.is_some());
        assert!(manifest.service_meta.is_some());

        // Export & import roundtrip
        let exported = export_snapshot(&store_dir, &s1.id, &export_dir).unwrap();
        assert!(exported.is_file());
        let imported = import_snapshot(&exported, &imported_store).unwrap();
        assert_eq!(imported.id, s1.id);
        assert_eq!(list_snapshots(&imported_store).unwrap().len(), 1);
    }

    #[test]
    fn snapshot_captures_and_restores_sqlite_db_and_creates_pre_restore() {
        let tmp = tempfile::tempdir().unwrap();
        let install_dir = tmp.path().join("install");
        let store_dir = tmp.path().join("store");
        let data_dir = tmp.path().join("data");
        fs::create_dir_all(&data_dir).unwrap();
        write_test_install(&install_dir, "1.0.0");

        let db_path = data_dir.join("equipment.db");
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode = WAL;
                 CREATE TABLE readings (id INTEGER PRIMARY KEY, val TEXT NOT NULL);
                 INSERT INTO readings (val) VALUES ('v1-good');",
            )
            .unwrap();
        }

        let snap = create_snapshot(&SnapshotRequest {
            install_dir: install_dir.clone(),
            store_dir: store_dir.clone(),
            tag: "baseline".to_owned(),
            locked: false,
            include_paths: vec!["config/**".to_owned()],
            exclude_globs: Vec::new(),
            include_db: true,
            db_paths: vec![db_path.clone()],
            include_registry: false,
            include_service_config: false,
            compression_level: 3,
            max_snapshots: 5,
            registry_meta: None,
            service_meta: None,
        })
        .unwrap();
        assert!(snap.has_db);

        // Mutate files and SQLite database to simulate broken upgrade
        fs::write(install_dir.join("app.exe"), b"bin-2.0.0-broken").unwrap();
        fs::write(
            install_dir.join("config/settings.json"),
            b"{\"version\":\"2.0.0\"}",
        )
        .unwrap();
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.execute("INSERT INTO readings (val) VALUES ('v2-bad')", [])
                .unwrap();
        }

        let mut db_map = BTreeMap::new();
        db_map.insert("equipment.db".to_owned(), db_path.clone());
        let logger = RunLogger::silent();
        let restored =
            restore_snapshot(&store_dir, &snap.id, &install_dir, &db_map, true, &logger).unwrap();
        assert_eq!(restored.id, snap.id);

        assert_eq!(fs::read(install_dir.join("app.exe")).unwrap(), b"bin-1.0.0");
        assert_eq!(
            fs::read(install_dir.join("config/settings.json")).unwrap(),
            b"{\"version\":\"1.0.0\"}"
        );

        let conn = rusqlite::Connection::open(&db_path).unwrap();
        let vals: Vec<String> = conn
            .prepare("SELECT val FROM readings ORDER BY id")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(vals, vec!["v1-good"]);

        // Pre-restore safety snapshot should have been created automatically
        let all = list_snapshots(&store_dir).unwrap();
        assert!(all.iter().any(|m| m.tag == "pre-restore"));
    }

    #[test]
    fn restore_rejects_tampered_archive() {
        let tmp = tempfile::tempdir().unwrap();
        let install_dir = tmp.path().join("install");
        let store_dir = tmp.path().join("store");
        write_test_install(&install_dir, "1.0.0");

        let snap = create_snapshot(&SnapshotRequest {
            install_dir: install_dir.clone(),
            store_dir: store_dir.clone(),
            tag: "clean".to_owned(),
            ..SnapshotRequest::default()
        })
        .unwrap();

        let archive_path = find_snapshot_path(&store_dir, &snap.id).unwrap();
        let mut bytes = fs::read(&archive_path).unwrap();
        if let Some(last) = bytes.last_mut() {
            *last ^= 0xFF;
        }
        fs::write(&archive_path, bytes).unwrap();

        let logger = RunLogger::silent();
        let err = restore_snapshot(
            &store_dir,
            &snap.id,
            &install_dir,
            &BTreeMap::new(),
            false,
            &logger,
        )
        .unwrap_err();
        assert!(matches!(err, TinPackError::IntegrityMismatch { .. }));
    }
}
