//! `tinpack.exe` — CLI builder and inspector for TinPack single-EXE installers.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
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

#[derive(Debug, Parser)]
#[command(
    name = "tinpack",
    about = "TinPack single-EXE installer builder and inspector"
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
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
    /// Inspect a packed `Setup.exe` without executing it.
    Inspect {
        setup_exe: PathBuf,
        #[arg(long)]
        json: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    match cli.command {
        Commands::Init { dir, name } => cmd_init(&dir, &name),
        Commands::Validate { manifest } => cmd_validate(&manifest),
        Commands::Schema { out } => cmd_schema(out.as_deref()),
        Commands::Build {
            manifest,
            stub,
            out,
            level,
            skip_uninstall_stub,
            sign_cmd,
        } => cmd_build(
            &manifest,
            &stub,
            &out,
            level,
            !skip_uninstall_stub,
            sign_cmd.as_deref(),
        ),
        Commands::Inspect { setup_exe, json } => cmd_inspect(&setup_exe, json),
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

fn cmd_build(
    manifest_path: &Path,
    stub_path: &Path,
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

    let aux_files = collect_auxiliary_files(&manifest, base_dir)?;

    let tmp_dir = tempfile::tempdir().map_err(|e| TinPackError::io(out_path, e))?;

    // If signing is enabled, sign a bare copy of the stub BEFORE embedding/packing so
    // `internal/uninstall.exe` and the outer SFX base retain valid Authenticode signatures.
    let active_stub: PathBuf = if let Some(ref cmd) = sign_cmd {
        let signed_stub = tmp_dir.path().join("tinpack-stub-signed.exe");
        fs::copy(stub_path, &signed_stub).map_err(|e| TinPackError::io(&signed_stub, e))?;
        run_sign_command(cmd, &signed_stub)?;
        signed_stub
    } else {
        stub_path.to_path_buf()
    };

    let payload_path = tmp_dir.path().join("payload.tar.zst");
    let uninstall_stub = if embed_uninstall_stub {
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
    if manifest.update.enabled && manifest.update.install_updater_sidecar {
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
        manifest.branding.logo.as_str(),
        manifest.branding.banner.as_str(),
        manifest.install.arp_icon.as_str(),
        manifest.install.license_ko.as_str(),
        manifest.install.license_en.as_str(),
    ];
    for raw in branding_candidates {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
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
