//! `tinpack.exe` — CLI builder and inspector for TinPack single-EXE installers.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};
use tinpack_core::actions_ext::run_sign_command;
use tinpack_core::archive::{
    ArchiveFileSpec, AuxiliaryFileSpec, build_payload_archive_with_aux, normalize_rel_key,
    read_manifest_from_packed_exe,
};
use tinpack_core::container::{
    ContainerKind, FLAG_HAS_PREREQS, FLAG_HAS_UPDATER, inspect_container, pack_single_exe,
    verify_payload_sha256,
};
use tinpack_core::{Result, TinPackError, TinPackManifest};
use tinpack_update::crypto::{load_key_b64, sign_bytes, write_keypair_files};
use tinpack_update::delta::{create_delta_archive, create_full_archive, sha256_file};
use tinpack_update::feed::{
    DELTA_ALGO_BSDIFF_ZSTD, DeltaArtifact, FEED_FILENAME, FEED_SCHEMA_VERSION, FEED_SIG_FILENAME,
    ReleaseArtifact, ReleaseFeed, utc_now_rfc3339,
};

#[derive(Debug, Parser)]
#[command(
    name = "tinpack",
    about = "TinPack single-EXE installer builder and inspector"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Commands>,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Initialize a starter `tinpack.toml` manifest in the target directory.
    Init {
        #[arg(long, default_value = ".")]
        dir: PathBuf,
        #[arg(long, default_value = "MyProduct")]
        name: String,
    },
    /// Parse and validate a `tinpack.toml` manifest.
    Validate {
        #[arg(long, default_value = "tinpack.toml")]
        manifest: PathBuf,
    },
    /// Print or save the JSON Schema for `tinpack.toml`.
    Schema {
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Pack a single self-extracting `Setup.exe` without recompiling the stub.
    Build {
        #[arg(long, default_value = "tinpack.toml")]
        manifest: PathBuf,
        #[arg(long)]
        stub: PathBuf,
        /// Optional sidecar updater executable (`tinpack-updater.exe`) to bundle.
        #[arg(long)]
        updater: Option<PathBuf>,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value_t = 6)]
        level: i32,
        #[arg(long)]
        skip_uninstall_stub: bool,
        /// External signing command template (falls back to `manifest.signing.command_env`).
        #[arg(long)]
        sign_cmd: Option<String>,
    },
    /// Generate an Ed25519 release signing key pair (`release.key` and `release.pub`).
    Keygen {
        #[arg(long)]
        out: PathBuf,
    },
    /// Build a signed static update release (Setup EXE, full archive, optional delta, feed + .sig).
    Release {
        #[arg(long, default_value = "tinpack.toml")]
        manifest: PathBuf,
        #[arg(long)]
        stub: PathBuf,
        #[arg(long)]
        updater: Option<PathBuf>,
        #[arg(long)]
        prev_dir: Option<PathBuf>,
        #[arg(long)]
        prev_version: Option<String>,
        #[arg(long)]
        sign_key: PathBuf,
        #[arg(long)]
        out: PathBuf,
        #[arg(long, default_value = "stable")]
        channel: String,
        #[arg(long, default_value = "")]
        notes_ko: String,
        #[arg(long, default_value = "")]
        notes_en: String,
        #[arg(long, default_value_t = 6)]
        level: i32,
        /// External Authenticode signing command template (falls back to `manifest.signing.command_env`).
        #[arg(long)]
        sign_cmd: Option<String>,
    },
    /// Inspect a packed `Setup.exe` without executing it.
    Inspect {
        setup_exe: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let Some(command) = cli.command else {
        if let Err(err) = Cli::command().print_help() {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
        println!();
        return ExitCode::SUCCESS;
    };
    match run(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(command: Commands) -> std::result::Result<(), String> {
    match command {
        Commands::Init { dir, name } => cmd_init(&dir, &name).map_err(|e| e.to_string()),
        Commands::Validate { manifest } => cmd_validate(&manifest).map_err(|e| e.to_string()),
        Commands::Schema { out } => cmd_schema(out.as_deref()).map_err(|e| e.to_string()),
        Commands::Build {
            manifest,
            stub,
            updater,
            out,
            level,
            skip_uninstall_stub,
            sign_cmd,
        } => cmd_build(
            &manifest,
            &stub,
            updater.as_deref(),
            &out,
            level,
            !skip_uninstall_stub,
            sign_cmd.as_deref(),
        )
        .map_err(|e| e.to_string()),
        Commands::Keygen { out } => cmd_keygen(&out),
        Commands::Release {
            manifest,
            stub,
            updater,
            prev_dir,
            prev_version,
            sign_key,
            out,
            channel,
            notes_ko,
            notes_en,
            level,
            sign_cmd,
        } => cmd_release(ReleaseArgs {
            manifest_path: &manifest,
            stub_path: &stub,
            updater_path: updater.as_deref(),
            prev_dir: prev_dir.as_deref(),
            prev_version: prev_version.as_deref(),
            sign_key_path: &sign_key,
            out_dir: &out,
            channel: &channel,
            notes_ko: &notes_ko,
            notes_en: &notes_en,
            level,
            sign_cmd_override: sign_cmd.as_deref(),
        }),
        Commands::Inspect { setup_exe, json } => {
            cmd_inspect(&setup_exe, json).map_err(|e| e.to_string())
        }
    }
}

fn cmd_init(dir: &Path, name: &str) -> Result<()> {
    fs::create_dir_all(dir).map_err(|e| TinPackError::io(dir, e))?;
    let slug: String = name
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect();
    let app_id = format!(
        "com.example.{}",
        if slug.is_empty() { "app" } else { &slug }
    );
    let manifest_path = dir.join("tinpack.toml");
    let template = format!(
        r#"[app]
id = "{app_id}"
name = "{name}"
version = "1.0.0"
publisher = "Example Corp."

[install]
scope = "selectable"
default_scope = "per_user"
allow_downgrade = false

[ui]
mode = "floating_pod"
style = "aura_orb"
always_on_top = true
keep_open_on_input = true
auto_collapse_on_run = true

[[components]]
id = "core"
name_ko = "핵심 프로그램"
name_en = "Core Application"
source = "dist/core"
required = true
default_selected = true
"#
    );
    fs::write(&manifest_path, template).map_err(|e| TinPackError::io(&manifest_path, e))?;
    println!("created {}", manifest_path.display());
    Ok(())
}

fn cmd_validate(manifest_path: &Path) -> Result<()> {
    let manifest = load_manifest(manifest_path)?;
    println!(
        "valid: {} ({}) v{} — {} component(s)",
        manifest.app.name,
        manifest.app.id,
        manifest.app.version,
        manifest.components.len()
    );
    Ok(())
}

fn cmd_schema(out: Option<&Path>) -> Result<()> {
    let schema = TinPackManifest::json_schema_pretty()?;
    match out {
        Some(path) => {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
            }
            fs::write(path, schema).map_err(|e| TinPackError::io(path, e))?;
            println!("wrote schema to {}", path.display());
        }
        None => println!("{schema}"),
    }
    Ok(())
}

struct ReleaseArgs<'a> {
    manifest_path: &'a Path,
    stub_path: &'a Path,
    updater_path: Option<&'a Path>,
    prev_dir: Option<&'a Path>,
    prev_version: Option<&'a str>,
    sign_key_path: &'a Path,
    out_dir: &'a Path,
    channel: &'a str,
    notes_ko: &'a str,
    notes_en: &'a str,
    level: i32,
    sign_cmd_override: Option<&'a str>,
}

fn cmd_build(
    manifest_path: &Path,
    stub_path: &Path,
    updater_path: Option<&Path>,
    out_path: &Path,
    level: i32,
    embed_uninstall_stub: bool,
    sign_cmd_override: Option<&str>,
) -> Result<()> {
    let manifest = load_manifest(manifest_path)?;
    let base_dir = manifest_path.parent().unwrap_or_else(|| Path::new("."));

    // Resolve signing command: CLI --sign-cmd overrides manifest.signing.command_env.
    let sign_cmd: Option<String> = sign_cmd_override
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
        .or_else(|| {
            let env_name = manifest.signing.command_env.trim();
            if env_name.is_empty() {
                None
            } else {
                std::env::var(env_name)
                    .ok()
                    .map(|v| v.trim().to_owned())
                    .filter(|v| !v.is_empty())
            }
        });

    // Mark files referenced by `preserve_if_modified = true` templates.
    let preserve_targets: BTreeSet<String> = manifest
        .templates
        .iter()
        .filter(|t| t.preserve_if_modified)
        .map(|t| t.target.replace('\\', "/"))
        .collect();

    let mut collected = Vec::new();
    for comp in &manifest.components {
        let src_dir = base_dir.join(&comp.source);
        if !src_dir.is_dir() {
            return Err(TinPackError::ManifestInvalid(format!(
                "component '{}' source directory not found: {}",
                comp.id,
                src_dir.display()
            )));
        }
        collect_files_recursive(
            &src_dir,
            &src_dir,
            &comp.id,
            &preserve_targets,
            &mut collected,
        )?;
    }

    let mut has_updater = manifest.update.enabled && manifest.update.install_updater_sidecar;
    if let Some(updater_exe) = updater_path {
        if !updater_exe.is_file() {
            return Err(TinPackError::ManifestInvalid(format!(
                "updater executable not found: {}",
                updater_exe.display()
            )));
        }
        let already_present = collected
            .iter()
            .any(|f| f.rel_path.eq_ignore_ascii_case("tinpack-updater.exe"));
        if !already_present {
            let target_comp = manifest
                .components
                .iter()
                .find(|c| c.required)
                .or_else(|| manifest.components.first())
                .map(|c| c.id.clone())
                .ok_or_else(|| {
                    TinPackError::ManifestInvalid(
                        "at least one component is required to bundle updater".to_owned(),
                    )
                })?;
            collected.push(ArchiveFileSpec {
                rel_path: "tinpack-updater.exe".to_owned(),
                disk_path: updater_exe.to_path_buf(),
                component: target_comp,
                preserve_if_modified: false,
            });
        }
        has_updater = true;
    }

    let aux_files = collect_auxiliary_files(&manifest, base_dir)?;

    let tmp_dir = tempfile::tempdir().map_err(|e| TinPackError::io(out_path, e))?;

    // If a custom icon/logo or signing command is configured, prepare a dedicated stub copy
    // BEFORE embedding/packing so both `internal/uninstall.exe` and the outer Setup.exe carry
    // the target application's icon and valid Authenticode signature.
    let exe_icon = resolve_exe_icon_source(&manifest, base_dir);
    let active_stub: PathBuf = if exe_icon.is_some() || sign_cmd.is_some() {
        let prepared_stub = tmp_dir.path().join("tinpack-stub-prepared.exe");
        fs::copy(stub_path, &prepared_stub).map_err(|e| TinPackError::io(&prepared_stub, e))?;
        if let Some(ref icon_path) = exe_icon {
            tinpack_core::pe_icon::embed_icon_into_exe(&prepared_stub, icon_path)?;
        }
        if let Some(ref cmd) = sign_cmd {
            run_sign_command(cmd, &prepared_stub)?;
        }
        prepared_stub
    } else {
        stub_path.to_path_buf()
    };

    let payload_path = tmp_dir.path().join("payload.tar.zst");
    // Only embed a separate bare stub copy when Authenticode signing is enabled;
    // unsigned installers copy `0..payload_offset` from themselves at install time.
    let uninstall_stub = if embed_uninstall_stub && sign_cmd.is_some() {
        Some(active_stub.as_path())
    } else {
        None
    };

    let summary = build_payload_archive_with_aux(
        &manifest,
        &collected,
        &aux_files,
        uninstall_stub,
        &payload_path,
        level,
    )?;
    let mut flags = 0u32;
    if has_updater {
        flags |= FLAG_HAS_UPDATER;
    }
    if !manifest.prerequisites.is_empty() {
        flags |= FLAG_HAS_PREREQS;
    }

    let footer = pack_single_exe(&active_stub, &payload_path, out_path, flags)?;
    verify_payload_sha256(out_path, &footer)?;

    if let Some(ref cmd) = sign_cmd {
        run_sign_command(cmd, out_path)?;
    }

    println!(
        "built {} — {} file(s), {} aux file(s), payload {} bytes, sha256 {}",
        out_path.display(),
        summary.file_count,
        summary.aux_file_count,
        footer.payload_len,
        footer.payload_sha256_hex()
    );
    Ok(())
}

fn cmd_keygen(out_dir: &Path) -> std::result::Result<(), String> {
    let (pair, key_path, pub_path) = write_keypair_files(out_dir).map_err(|e| e.to_string())?;
    println!("secret key: {}", key_path.display());
    println!("public key: {}", pub_path.display());
    println!("public_key_ed25519 = \"{}\"", pair.public_b64);
    Ok(())
}

fn cmd_release(args: ReleaseArgs<'_>) -> std::result::Result<(), String> {
    if args.prev_dir.is_some() != args.prev_version.is_some() {
        return Err("--prev-dir and --prev-version must be supplied together".to_owned());
    }

    let secret_b64 = load_key_b64(args.sign_key_path).map_err(|e| e.to_string())?;
    let manifest = load_manifest(args.manifest_path).map_err(|e| e.to_string())?;
    let base_dir = args
        .manifest_path
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let version = manifest.app.version.clone();
    let safe_name = sanitize_artifact_name(&manifest.app.name);

    let version_dir = args.out_dir.join(&version);
    fs::create_dir_all(&version_dir)
        .map_err(|e| format!("create {}: {e}", version_dir.display()))?;

    // 1. Build single-EXE Setup-<version>.exe
    let setup_exe = args.out_dir.join(format!("Setup-{version}.exe"));
    cmd_build(
        args.manifest_path,
        args.stub_path,
        args.updater_path,
        &setup_exe,
        args.level,
        true,
        args.sign_cmd_override,
    )
    .map_err(|e| e.to_string())?;

    // 2. Stage component payload files cleanly into a temp directory
    let stage_tmp = tempfile::tempdir().map_err(|e| format!("create temp dir: {e}"))?;
    let preserve_targets = BTreeSet::new();
    let mut collected = Vec::new();
    for comp in &manifest.components {
        let src_dir = base_dir.join(&comp.source);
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
        )
        .map_err(|e| e.to_string())?;
    }
    for spec in &collected {
        let dest = stage_tmp.path().join(&spec.rel_path);
        if let Some(parent) = dest.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent).map_err(|e| format!("create {}: {e}", parent.display()))?;
        }
        fs::copy(&spec.disk_path, &dest).map_err(|e| {
            format!(
                "copy {} -> {}: {e}",
                spec.disk_path.display(),
                dest.display()
            )
        })?;
    }

    // 3. Full release archive
    let full_filename = format!("{safe_name}-{version}-full.tar.zst");
    let full_path = version_dir.join(&full_filename);
    let full_count =
        create_full_archive(stage_tmp.path(), &full_path, args.level).map_err(|e| e.to_string())?;
    let full_sha256 = sha256_file(&full_path).map_err(|e| e.to_string())?;
    let full_size = fs::metadata(&full_path)
        .map_err(|e| format!("stat {}: {e}", full_path.display()))?
        .len();

    // 4. Optional bsdiff+zstd delta archive
    let mut deltas = Vec::new();
    if let (Some(prev_dir), Some(prev_version)) = (args.prev_dir, args.prev_version) {
        if !prev_dir.is_dir() {
            return Err(format!(
                "previous release directory not found: {}",
                prev_dir.display()
            ));
        }
        let delta_filename = format!("delta-{prev_version}-to-{version}.tar.zst");
        let delta_path = version_dir.join(&delta_filename);
        create_delta_archive(
            prev_dir,
            stage_tmp.path(),
            prev_version,
            &version,
            &delta_path,
            args.level,
        )
        .map_err(|e| e.to_string())?;
        let delta_sha256 = sha256_file(&delta_path).map_err(|e| e.to_string())?;
        let delta_size = fs::metadata(&delta_path)
            .map_err(|e| format!("stat {}: {e}", delta_path.display()))?
            .len();
        deltas.push(DeltaArtifact {
            from_version: prev_version.to_owned(),
            algo: DELTA_ALGO_BSDIFF_ZSTD.to_owned(),
            url: format!("{version}/{delta_filename}"),
            sha256: delta_sha256,
            size: delta_size,
        });
    }

    // 5. Write releases.json and Ed25519 detached releases.json.sig
    let feed = ReleaseFeed {
        schema_version: FEED_SCHEMA_VERSION,
        app_id: manifest.app.id,
        channel: args.channel.to_owned(),
        latest_version: version.clone(),
        published_at_utc: utc_now_rfc3339(),
        min_supported_version: args.prev_version.unwrap_or(&version).to_owned(),
        notes_ko: args.notes_ko.to_owned(),
        notes_en: args.notes_en.to_owned(),
        full: ReleaseArtifact {
            url: format!("{version}/{full_filename}"),
            sha256: full_sha256,
            size: full_size,
        },
        deltas,
    };
    feed.validate().map_err(|e| e.to_string())?;

    let feed_bytes = serde_json::to_vec_pretty(&feed).map_err(|e| e.to_string())?;
    let feed_path = args.out_dir.join(FEED_FILENAME);
    fs::write(&feed_path, &feed_bytes)
        .map_err(|e| format!("write {}: {e}", feed_path.display()))?;

    let sig_b64 = sign_bytes(&secret_b64, &feed_bytes).map_err(|e| e.to_string())?;
    let sig_path = args.out_dir.join(FEED_SIG_FILENAME);
    fs::write(&sig_path, &sig_b64).map_err(|e| format!("write {}: {e}", sig_path.display()))?;

    println!(
        "released v{version}: setup={}, full={} ({full_count} file(s), {full_size} bytes), deltas={}, feed={}",
        setup_exe.display(),
        full_path.display(),
        feed.deltas.len(),
        feed_path.display()
    );
    Ok(())
}

fn sanitize_artifact_name(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('_');
    if trimmed.is_empty() {
        "app".to_owned()
    } else {
        trimmed.to_owned()
    }
}

fn collect_auxiliary_files(
    manifest: &TinPackManifest,
    base_dir: &Path,
) -> Result<Vec<AuxiliaryFileSpec>> {
    let mut aux = Vec::new();
    let mut seen = BTreeSet::new();

    // [[templates]] -> templates/<source>
    for tmpl in &manifest.templates {
        let trimmed = tmpl.source.trim();
        if trimmed.is_empty() {
            continue;
        }
        let disk = base_dir.join(trimmed);
        if !disk.is_file() {
            return Err(TinPackError::ManifestInvalid(format!(
                "template source file not found: {}",
                disk.display()
            )));
        }
        let norm = normalize_aux_rel(trimmed);
        let arch = format!("templates/{norm}");
        if seen.insert(arch.clone()) {
            aux.push(AuxiliaryFileSpec {
                archive_path: arch,
                disk_path: disk,
            });
        }
    }

    // [[config_updates]] -> config_updates/<source>
    for cfg in &manifest.config_updates {
        let trimmed = cfg.source.trim();
        if trimmed.is_empty() {
            continue;
        }
        let disk = base_dir.join(trimmed);
        if !disk.is_file() {
            return Err(TinPackError::ManifestInvalid(format!(
                "config_updates '{}' source file not found: {}",
                cfg.id,
                disk.display()
            )));
        }
        let norm = normalize_aux_rel(trimmed);
        let arch = format!("config_updates/{norm}");
        if seen.insert(arch.clone()) {
            aux.push(AuxiliaryFileSpec {
                archive_path: arch,
                disk_path: disk,
            });
        }
    }

    // [[db_migrations]] -> db_migrations/<id>/<filename>
    for db in &manifest.db_migrations {
        let dir_raw = db.migrations_dir.trim();
        if dir_raw.is_empty() {
            continue;
        }
        let mig_dir = base_dir.join(dir_raw);
        if !mig_dir.is_dir() {
            return Err(TinPackError::ManifestInvalid(format!(
                "db_migrations '{}' directory not found: {}",
                db.id,
                mig_dir.display()
            )));
        }
        for entry_res in fs::read_dir(&mig_dir).map_err(|e| TinPackError::io(&mig_dir, e))? {
            let entry = entry_res.map_err(|e| TinPackError::io(&mig_dir, e))?;
            let path = entry.path();
            if path.is_file()
                && let Some(ext) = path.extension().and_then(|s| s.to_str())
                && ext.eq_ignore_ascii_case("sql")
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

    // [[prerequisites]] -> prereqs/<bundled_file>
    for prereq in &manifest.prerequisites {
        let trimmed = prereq.bundled_file.trim();
        if trimmed.is_empty() {
            continue;
        }
        let disk = base_dir.join(trimmed);
        if !disk.is_file() {
            return Err(TinPackError::ManifestInvalid(format!(
                "prerequisite '{}' bundled_file not found: {}",
                prereq.id,
                disk.display()
            )));
        }
        let norm = normalize_aux_rel(trimmed);
        let arch = format!("prereqs/{norm}");
        if seen.insert(arch.clone()) {
            aux.push(AuxiliaryFileSpec {
                archive_path: arch,
                disk_path: disk,
            });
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

fn normalize_aux_rel(raw: &str) -> String {
    let slash = raw.replace('\\', "/");
    slash.strip_prefix("./").unwrap_or(&slash).to_owned()
}

fn cmd_inspect(setup_exe: &Path, json: bool) -> Result<()> {
    match inspect_container(setup_exe)? {
        ContainerKind::Standalone => {
            if json {
                println!(r#"{{"kind":"standalone"}}"#);
            } else {
                println!("kind: standalone stub (no embedded payload)");
            }
        }
        ContainerKind::Packed {
            footer,
            has_authenticode,
        } => {
            verify_payload_sha256(setup_exe, &footer)?;
            let manifest = read_manifest_from_packed_exe(setup_exe, &footer)?;
            if json {
                let value = serde_json::json!({
                    "kind": "packed",
                    "app_id": manifest.app.id,
                    "app_name": manifest.app.name,
                    "version": manifest.app.version,
                    "payload_offset": footer.payload_offset,
                    "payload_len": footer.payload_len,
                    "payload_sha256": footer.payload_sha256_hex(),
                    "has_authenticode": has_authenticode,
                    "components": manifest.components.iter().map(|c| &c.id).collect::<Vec<_>>(),
                });
                println!("{}", serde_json::to_string_pretty(&value)?);
            } else {
                println!("kind: packed (TNPK0001 v{})", footer.format_version);
                println!("app: {} ({})", manifest.app.name, manifest.app.id);
                println!("version: {}", manifest.app.version);
                println!(
                    "payload: offset={}, len={} bytes",
                    footer.payload_offset, footer.payload_len
                );
                println!("sha256: {} (verified)", footer.payload_sha256_hex());
                println!("authenticode: {has_authenticode}");
                println!("components: {}", manifest.components.len());
            }
        }
    }
    Ok(())
}

fn load_manifest(path: &Path) -> Result<TinPackManifest> {
    let text = fs::read_to_string(path).map_err(|e| TinPackError::io(path, e))?;
    TinPackManifest::from_toml_str(&text)
}

fn collect_files_recursive(
    root: &Path,
    current: &Path,
    component: &str,
    preserve_targets: &BTreeSet<String>,
    out: &mut Vec<ArchiveFileSpec>,
) -> Result<()> {
    for entry_res in fs::read_dir(current).map_err(|e| TinPackError::io(current, e))? {
        let entry = entry_res.map_err(|e| TinPackError::io(current, e))?;
        let path = entry.path();
        if path.is_dir() {
            collect_files_recursive(root, &path, component, preserve_targets, out)?;
        } else if path.is_file() {
            let rel = path
                .strip_prefix(root)
                .map_err(|e| TinPackError::UnsafePath(e.to_string()))?;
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
