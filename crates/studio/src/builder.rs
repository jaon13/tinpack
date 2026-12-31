//! Background `Setup.exe` packer worker reusing `tinpack-core` archive, container, and signing APIs.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use std::time::{SystemTime, UNIX_EPOCH};

use tinpack_core::actions_ext::run_sign_command;
use tinpack_core::archive::{
    ArchiveFileSpec, AuxiliaryFileSpec, build_payload_archive_with_aux, normalize_rel_key,
};
use tinpack_core::container::{
    FLAG_HAS_PREREQS, FLAG_HAS_UPDATER, pack_single_exe, verify_payload_sha256,
};
use tinpack_core::manifest::TinPackManifest;

/// Progress/result events sent from the background build thread to Studio's UI loop.
#[derive(Debug, Clone)]
pub enum BuildEvent {
    Progress(u8),
    Log(String),
    Finished { out_path: PathBuf, summary: String },
    Failed(String),
}

/// Request payload captured from Studio before spawning the build thread.
#[derive(Debug, Clone)]
pub struct BuildRequest {
    pub manifest: TinPackManifest,
    pub base_dir: PathBuf,
    pub stub_path: PathBuf,
    pub updater_path: Option<PathBuf>,
    pub output_exe_path: PathBuf,
    pub zstd_level: i32,
    pub sign_cmd: Option<String>,
}

/// Non-blocking channel bridge between Studio UI and the background packer thread.
pub struct BuildBridge {
    tx: Sender<BuildEvent>,
    rx: Receiver<BuildEvent>,
}

impl Default for BuildBridge {
    fn default() -> Self {
        let (tx, rx) = mpsc::channel();
        Self { tx, rx }
    }
}

impl BuildBridge {
    /// Drain all pending build events without blocking rendering.
    pub fn try_recv_all(&self) -> Vec<BuildEvent> {
        let mut events = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            events.push(ev);
        }
        events
    }

    /// Spawn a background worker thread to pack a real single-EXE `Setup.exe`.
    pub fn start_build(&self, req: BuildRequest) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            if let Err(err) = execute_build(&req, &tx) {
                emit(&tx, BuildEvent::Failed(err));
            }
        });
    }
}

fn emit(tx: &Sender<BuildEvent>, event: BuildEvent) {
    if let Err(err) = tx.send(event) {
        eprintln!("studio build channel closed: {err}");
    }
}

fn execute_build(req: &BuildRequest, tx: &Sender<BuildEvent>) -> Result<(), String> {
    emit(tx, BuildEvent::Progress(5));
    emit(tx, BuildEvent::Log("Validating manifest…".to_owned()));
    req.manifest.validate().map_err(|e| e.to_string())?;

    if !req.stub_path.is_file() {
        return Err(format!("stub EXE not found: {}", req.stub_path.display()));
    }

    let preserve_targets: BTreeSet<String> = req
        .manifest
        .templates
        .iter()
        .filter(|t| t.preserve_if_modified)
        .map(|t| t.target.replace('\\', "/"))
        .collect();

    emit(tx, BuildEvent::Progress(18));
    let mut collected = Vec::new();
    for comp in &req.manifest.components {
        let src_dir = req.base_dir.join(&comp.source);
        if !src_dir.is_dir() {
            return Err(format!(
                "component '{}' source directory not found: {}",
                comp.id,
                src_dir.display()
            ));
        }
        collect_files_recursive(
            &src_dir,
            &src_dir,
            &comp.id,
            &preserve_targets,
            &mut collected,
        )?;
        emit(
            tx,
            BuildEvent::Log(format!(
                "Collected component '{}' from {}",
                comp.id,
                src_dir.display()
            )),
        );
    }

    let aux_files = collect_auxiliary_files(&req.manifest, &req.base_dir)?;
    emit(
        tx,
        BuildEvent::Log(format!(
            "Found {} payload file(s) and {} auxiliary file(s)",
            collected.len(),
            aux_files.len()
        )),
    );

    let mut flags = 0u32;
    if req.manifest.update.enabled && req.manifest.update.install_updater_sidecar {
        if let Some(ref updater) = req.updater_path
            && updater.is_file()
        {
            let target_comp = req
                .manifest
                .components
                .iter()
                .find(|c| c.required)
                .or_else(|| req.manifest.components.first())
                .map_or_else(|| "core".to_owned(), |c| c.id.clone());
            collected.push(ArchiveFileSpec {
                rel_path: "tinpack-updater.exe".to_owned(),
                disk_path: updater.clone(),
                component: target_comp,
                preserve_if_modified: false,
            });
            flags |= FLAG_HAS_UPDATER;
            emit(
                tx,
                BuildEvent::Log(format!(
                    "Bundled sidecar updater: {} -> tinpack-updater.exe",
                    updater.display()
                )),
            );
        } else {
            emit(
                tx,
                BuildEvent::Log(
                    "Note: updater sidecar enabled, but updater.exe not found; skipped bundling"
                        .to_owned(),
                ),
            );
        }
    }
    if !req.manifest.prerequisites.is_empty() {
        flags |= FLAG_HAS_PREREQS;
    }

    let tmp_dir = TempDirGuard::new("tinpack_studio_build")?;
    let exe_icon = resolve_exe_icon_source(&req.manifest, &req.base_dir);
    let active_stub: PathBuf = if exe_icon.is_some() || req.sign_cmd.is_some() {
        let prepared_stub = tmp_dir.path().join("tinpack-stub-prepared.exe");
        fs::copy(&req.stub_path, &prepared_stub)
            .map_err(|e| format!("failed copying stub for icon/signing: {e}"))?;
        if let Some(ref icon_path) = exe_icon {
            emit(tx, BuildEvent::Progress(28));
            emit(
                tx,
                BuildEvent::Log(format!("Embedding PE icon from {}", icon_path.display())),
            );
            tinpack_core::pe_icon::embed_icon_into_exe(&prepared_stub, icon_path)
                .map_err(|e| e.to_string())?;
        }
        if let Some(ref cmd) = req.sign_cmd {
            emit(tx, BuildEvent::Progress(35));
            emit(tx, BuildEvent::Log("Signing bare stub copy…".to_owned()));
            run_sign_command(cmd, &prepared_stub).map_err(|e| e.to_string())?;
        }
        prepared_stub
    } else {
        req.stub_path.clone()
    };

    let payload_path = tmp_dir.path().join("payload.tar.zst");
    emit(tx, BuildEvent::Progress(55));
    emit(
        tx,
        BuildEvent::Log(format!(
            "Compressing payload (zstd level {})…",
            req.zstd_level.clamp(1, 19)
        )),
    );
    let summary = build_payload_archive_with_aux(
        &req.manifest,
        &collected,
        &aux_files,
        req.sign_cmd.as_ref().map(|_| active_stub.as_path()),
        &payload_path,
        req.zstd_level.clamp(1, 19),
    )
    .map_err(|e| e.to_string())?;

    emit(tx, BuildEvent::Progress(80));
    emit(
        tx,
        BuildEvent::Log(format!(
            "Packing single EXE -> {}",
            req.output_exe_path.display()
        )),
    );
    let footer = pack_single_exe(&active_stub, &payload_path, &req.output_exe_path, flags)
        .map_err(|e| e.to_string())?;
    verify_payload_sha256(&req.output_exe_path, &footer).map_err(|e| e.to_string())?;

    if let Some(ref cmd) = req.sign_cmd {
        emit(tx, BuildEvent::Progress(92));
        emit(tx, BuildEvent::Log("Signing packed Setup.exe…".to_owned()));
        run_sign_command(cmd, &req.output_exe_path).map_err(|e| e.to_string())?;
    }

    let msg = format!(
        "{} file(s), {} aux, {} bytes payload, flags={flags:#x}, sha256={}…",
        summary.file_count,
        summary.aux_file_count,
        footer.payload_len,
        &footer.payload_sha256_hex()[..12]
    );
    emit(tx, BuildEvent::Progress(100));
    emit(tx, BuildEvent::Log(format!("DONE: {msg}")));
    emit(
        tx,
        BuildEvent::Finished {
            out_path: req.output_exe_path.clone(),
            summary: msg,
        },
    );
    Ok(())
}

fn collect_files_recursive(
    root: &Path,
    dir: &Path,
    component: &str,
    preserve_targets: &BTreeSet<String>,
    out: &mut Vec<ArchiveFileSpec>,
) -> Result<(), String> {
    for entry_res in fs::read_dir(dir).map_err(|e| format!("read_dir {}: {e}", dir.display()))? {
        let entry = entry_res.map_err(|e| format!("dir entry {}: {e}", dir.display()))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files_recursive(root, &path, component, preserve_targets, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| format!("strip_prefix failed: {e}"))?;
            let rel_key = normalize_rel_key(rel);
            let preserve_if_modified = preserve_targets.contains(&rel_key);
            out.push(ArchiveFileSpec {
                rel_path: rel_key,
                disk_path: path,
                component: component.to_owned(),
                preserve_if_modified,
            });
        }
    }
    Ok(())
}

fn collect_auxiliary_files(
    manifest: &TinPackManifest,
    base_dir: &Path,
) -> Result<Vec<AuxiliaryFileSpec>, String> {
    let mut aux = Vec::new();
    let mut seen = BTreeSet::new();

    for tmpl in &manifest.templates {
        let trimmed = tmpl.source.trim();
        if trimmed.is_empty() {
            continue;
        }
        let disk = base_dir.join(trimmed);
        if !disk.is_file() {
            return Err(format!("template source not found: {}", disk.display()));
        }
        let arch = format!("templates/{}", trimmed.replace('\\', "/"));
        if seen.insert(arch.clone()) {
            aux.push(AuxiliaryFileSpec {
                archive_path: arch,
                disk_path: disk,
            });
        }
    }

    for cfg in &manifest.config_updates {
        let trimmed = cfg.source.trim();
        if trimmed.is_empty() {
            continue;
        }
        let disk = base_dir.join(trimmed);
        if !disk.is_file() {
            return Err(format!(
                "config_updates '{}' source not found: {}",
                cfg.id,
                disk.display()
            ));
        }
        let arch = format!("config_updates/{}", trimmed.replace('\\', "/"));
        if seen.insert(arch.clone()) {
            aux.push(AuxiliaryFileSpec {
                archive_path: arch,
                disk_path: disk,
            });
        }
    }

    for db in &manifest.db_migrations {
        let dir_raw = db.migrations_dir.trim();
        if dir_raw.is_empty() {
            continue;
        }
        let mig_dir = base_dir.join(dir_raw);
        if !mig_dir.is_dir() {
            return Err(format!(
                "db_migrations '{}' dir not found: {}",
                db.id,
                mig_dir.display()
            ));
        }
        for entry_res in
            fs::read_dir(&mig_dir).map_err(|e| format!("read_dir {}: {e}", mig_dir.display()))?
        {
            let entry = entry_res.map_err(|e| format!("dir entry {}: {e}", mig_dir.display()))?;
            let path = entry.path();
            if path.is_file()
                && path
                    .extension()
                    .and_then(|s| s.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("sql"))
                && let Some(name) = path.file_name().and_then(|s| s.to_str())
            {
                let arch = format!("db_migrations/{}/{name}", db.id);
                if seen.insert(arch.clone()) {
                    aux.push(AuxiliaryFileSpec {
                        archive_path: arch,
                        disk_path: path,
                    });
                }
            }
        }
    }

    // [branding] & [install] optional assets -> branding/<filename>
    let branding_candidates = [
        manifest.branding.icon.as_str(),
        manifest.branding.logo.as_str(),
        manifest.branding.banner.as_str(),
        manifest.install.arp_icon.as_str(),
        manifest.install.license_ko.as_str(),
        manifest.install.license_en.as_str(),
    ];
    for raw in branding_candidates {
        let trimmed = raw.trim();
        if trimmed.is_empty() || trimmed.contains("${") {
            continue;
        }
        let disk = base_dir.join(trimmed);
        if !disk.is_file() {
            continue;
        }
        if let Some(name) = disk.file_name().and_then(|s| s.to_str()) {
            let arch = format!("branding/{name}");
            if seen.insert(arch.clone()) {
                aux.push(AuxiliaryFileSpec {
                    archive_path: arch,
                    disk_path: disk,
                });
            }
        }
    }

    Ok(aux)
}

fn resolve_exe_icon_source(manifest: &TinPackManifest, base_dir: &Path) -> Option<PathBuf> {
    let icon_raw = manifest.branding.icon.trim();
    if !icon_raw.is_empty() {
        let p = base_dir.join(icon_raw);
        if p.is_file() {
            return Some(p);
        }
    }
    let arp_raw = manifest.install.arp_icon.trim();
    if !arp_raw.is_empty()
        && !arp_raw.contains("${")
        && arp_raw.to_ascii_lowercase().ends_with(".ico")
    {
        let p = base_dir.join(arp_raw);
        if p.is_file() {
            return Some(p);
        }
    }
    let logo_raw = manifest.branding.logo.trim();
    if !logo_raw.is_empty() {
        let p = base_dir.join(logo_raw);
        if p.is_file()
            && p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("ico") || e.eq_ignore_ascii_case("png"))
        {
            return Some(p);
        }
    }
    None
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self, String> {
        let ts = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let pid = std::process::id();
        let path = std::env::temp_dir().join(format!("{prefix}_{pid}_{ts}"));
        fs::create_dir_all(&path)
            .map_err(|e| format!("failed creating temp dir '{}': {e}", path.display()))?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if let Err(err) = fs::remove_dir_all(&self.path) {
            eprintln!(
                "warning: failed removing temp dir '{}': {err}",
                self.path.display()
            );
        }
    }
}
