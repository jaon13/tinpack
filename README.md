# TinPack

**Native Windows standard installer, time-machine backup (`.tpbak`), and delta auto-updater** — built from scratch in pure Rust (sibling utility to [tinbox](https://github.com/jaon13/tinbox)), featuring a single self-extracting `Setup.exe` PE overlay container, 5-format config deep-merge, WAL-safe SQLite migrations with a 3-tab Pre-Flight Diff, and a floating **Design B (Aura Orb & Spatial Sheet)** `egui`/`eframe` desktop UI with zero external runtime dependencies.

Dual-licensed under **`MIT OR Apache-2.0`** · **Windows 10/11 (x64)** · **Pure Rust (Edition 2024)** · **[Official Site (GitHub Pages)](https://jaon13.github.io/tinpack/)** · **[Wiki](https://github.com/jaon13/tinpack/wiki)**

[![Latest Release](https://img.shields.io/github/v/release/jaon13/tinpack?style=flat-square&color=10b981&label=release)](https://github.com/jaon13/tinpack/releases/latest)
[![crates.io tinpack](https://img.shields.io/crates/v/tinpack?style=flat-square&color=0ea5e9&label=tinpack)](https://crates.io/crates/tinpack)
[![crates.io tinpack-studio](https://img.shields.io/crates/v/tinpack-studio?style=flat-square&color=0ea5e9&label=tinpack-studio)](https://crates.io/crates/tinpack-studio)
[![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-f59e0b?style=flat-square)](LICENSE-MIT)
[![GitHub Pages](https://img.shields.io/badge/site-GitHub%20Pages-6366f1?style=flat-square)](https://jaon13.github.io/tinpack/)

---

## Launch Video (24s)

[![TinPack 24s Launch Video](docs/screenshots/tinpack-thumb-en.png)](https://youtu.be/Fm0Mc_HBOAE)

- **Watch (24s, 1080p60):** [English](https://youtu.be/Fm0Mc_HBOAE) · [한국어](https://youtu.be/WAKdZBBhHw4)

---

## Install (`v0.1.0`)

| Method | Command / Download | Notes |
|---|---|---|
| **Windows Installer (`Setup.exe`)** | [`tinpack-v0.1.0-x86_64-pc-windows-msvc-setup.exe`](https://github.com/jaon13/tinpack/releases/latest) | Self-packaged TinPack installer (`+crt-static`), selectable per-user or per-machine, `PATH` + Start Menu `TinPack Studio` |
| **WinGet** | `winget install jaon13.TinPack` | PR [#522101](https://github.com/microsoft/winget-pkgs/pull/522101) submitted (awaiting moderation) |
| **Cargo (`crates.io`)** | `cargo install tinpack tinpack-stub tinpack-updater tinpack-studio` | Installs CLI, stub, updater, and visual Studio builder from source |
| **Portable ZIP** | [GitHub Releases](https://github.com/jaon13/tinpack/releases/latest) | All 4 static-CRT binaries (`+crt-static`) + licenses + `SHA256SUMS` |

> **Zero VC++ Redistributable required:** Release binaries link the MSVC CRT statically (`+crt-static`). Verify downloads before SignPath onboarding against `SHA256SUMS` on GitHub Releases.

---

## Architecture

```mermaid
flowchart LR
    TOML["tinpack.toml"] --> PACK["tinpack build (crates/packer)"]
    STUB["tinpack-stub.exe"] --> PACK
    PACK --> EXE["Single Setup.exe<br/>PE Overlay + 64B TNPK Footer"]

    EXE --> UI["Design B Floating UI<br/>(crates/ui · egui/eframe)"]
    EXE --> CLI["Silent CLI (/S, --diff, --json-progress)"]

    UI --> CORE["tinpack-core (Rust)"]
    CLI --> CORE

    CORE --> MERGE["Config Deep-Merge<br/>JSON · YAML · TOML · INI · XML"]
    CORE --> DB["SQLite WAL-Safe Migrations<br/>+ Pre-Flight Diff Preview"]
    CORE --> BAK[".tpbak Snapshots<br/>Golden Lock · Retention · Export"]
    CORE --> WIN["Win32 Native Layer<br/>Restart Mgr · Registry · Services · UAC"]
```

- **Zero Recompilation Packing**: `tinpack build` appends compressed payload bytes (`tar + zstd`) and a CRC32/SHA-256 verified `TNPK` footer directly to a pre-built `tinpack-stub.exe`, cleanly supporting post-build Authenticode signing (`--sign-cmd`).
- **Atomic Rollback (`ActionJournal`)**: Every file write, config merge, registry edit, shortcut, and SQLite migration is journaled and rolled back on failure.
- **Time-Machine Backup (`.tpbak`)**: Online SQLite hot backups, SHA-256 tamper verification, golden/locked snapshots, auto pre-upgrade / pre-uninstall / pre-restore safety snapshots, and air-gap export/import.

## Key Features

- **Design B Floating Native UI (`crates/ui`)**:
  - Unified **`420×468`** Spatial Sheet + collapsible **`64×64` / `156×64` Aura Orb** with 3-stage smart morphing.
  - Strict install-state adaptive dock: fresh installs show `[Install | Options]` only; installed apps hide `Install` and show `[Manage | Options | Backup? | Update?]`.
  - Unconfigured features stay invisible (`config_updates`, `db_migrations`, `services`, `backup`, `update`, `EULA`).
  - Native Windows Explorer folder picker (`rfd::FileDialog`) with automatic `HWND_TOPMOST` drop/restore.
  - Live **Dark / Light / System** themes, **KO / EN** toggle (zero-jargon enforced by unit test), hardware `wgpu` + automatic **Microsoft WARP** software fallback.
- **5-Format Config Deep-Merge**: `JSON`, `YAML`, `TOML`, `INI`, and `XML` with user-value preservation, `preserve_if_modified` sidecars, and case-insensitive sensitive key masking.
- **WAL-Safe DB Migrations + 3-Tab Diff**: Bundled `rusqlite` `0.41` with `_tinpack_migrations` tracking, transactional rollback, non-mutating schema preview, and unified `ChangePreview` (`--diff` & GUI modal).
- **Silent Enterprise Deployment**: `/S`, `--answers`, `--set`, `--dry-run`, `--diff`, `--close-apps`, `--json-progress`, and MSI-compatible exit codes (`0`, `1602`, `1603`, `1618`, `1638`, `3010`).

## Desktop GUI Preview (`tinpack-ui`)

**How Users Use the Installer UI (4 Simple Steps):**
1. **Pick Folder & Install** — Open `Setup.exe`, check drive free space, click **`Change`** (native Explorer), and hit **`Install`**.
2. **Auto-Collapse to Floating Orb** — While installing, the window shrinks into a draggable `156×64` **Aura Orb** so you can keep working.
3. **Preview Diff & Safe Update** — Re-open `Setup.exe` after install to switch to `[Manage | Options | Backup | Update]`, click **`View Changes`** (`Summary | Config | DB`), then update safely.
4. **Save & Restore `.tpbak`** — Save named restore points, lock important ones against auto-pruning, and roll back or export/import offline anytime.

Full walkthrough with all screenshots: **[Design B Floating UI Guide (EN)](https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI)** · **[한국어 가이드](https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko)**

### Floating Aura Orb (Auto-Collapses While Installing)

| Dark Theme | Light Theme |
|---|---|
| ![TinPack Floating Orb Dark](docs/screenshots/en/dark/ui_orb.png) | ![TinPack Floating Orb Light](docs/screenshots/en/light/ui_orb.png) |

### Dark Theme (English)

| Install | Options | Manage (Installed) |
|---|---|---|
| ![TinPack Install Dark](docs/screenshots/en/dark/ui_install.png) | ![TinPack Options Dark](docs/screenshots/en/dark/ui_options.png) | ![TinPack Manage Dark](docs/screenshots/en/dark/ui_manage.png) |
| **Backup (`.tpbak`)** | **Update** | **Pre-Flight Diff Preview** |
| ![TinPack Backup Dark](docs/screenshots/en/dark/ui_backup.png) | ![TinPack Update Dark](docs/screenshots/en/dark/ui_update.png) | ![TinPack Diff Dark](docs/screenshots/en/dark/ui_diff.png) |

### Light Theme (English)

| Install (Light) | Backup (Light) | Pre-Flight Diff (Light) |
|---|---|---|
| ![TinPack Install Light](docs/screenshots/en/light/ui_install.png) | ![TinPack Backup Light](docs/screenshots/en/light/ui_backup.png) | ![TinPack Diff Light](docs/screenshots/en/light/ui_diff.png) |

## TinPack Studio Preview (`tinpack-studio.exe`)

Visual authoring GUI for `tinpack.toml` with 6 editor tabs, a live embedded Design B preview (`Fresh` / `Installed` / `Orb`), built-in Ed25519 key generation, and 1-click `Setup.exe` packing.

**Build Your First `Setup.exe` in 4 Steps:**
1. **Brand Your App** — Set name, App ID, version, accent color, and theme in `App & Branding`.
2. **Add Files & Features** — Pick your payload folder, then optionally enable config merge, DB migrations, `.tpbak` backups, or Ed25519 auto-updates.
3. **Check Live Preview** — Switch the right pane between **`Fresh`**, **`Installed`**, and **`Orb`** (disabled features hide automatically).
4. **1-Click Build** — Confirm the green **`Valid`** badge, inspect the generated `tinpack.toml`, and click **`Build Setup.exe`**.

Full walkthrough: **[TinPack Studio Guide (EN)](https://github.com/jaon13/tinpack/wiki/TinPack-Studio)** · **[한국어 가이드](https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko)**

| App & Branding (Dark) | Auto-Update (Dark) |
|---|---|
| ![TinPack Studio Branding Dark](docs/screenshots/studio/en/dark/studio_branding.png) | ![TinPack Studio Update Dark](docs/screenshots/studio/en/dark/studio_update.png) |
| **Build & TOML (Dark)** | **Auto-Update (Light)** |
| ![TinPack Studio Build Dark](docs/screenshots/studio/en/dark/studio_build.png) | ![TinPack Studio Update Light](docs/screenshots/studio/en/light/studio_update.png) |

## Quickstart

```powershell
# Build & verify the 7-crate workspace (71/71 tests)
cargo build --workspace --bins
cargo test --workspace

# 1. Create and validate a starter manifest
.\target\debug\tinpack.exe init --dir .\my-app --name MyProduct
.\target\debug\tinpack.exe validate --manifest .\my-app\tinpack.toml

# 2. Pack a single self-extracting Setup.exe (optional --updater and --sign-cmd)
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --updater .\target\debug\tinpack-updater.exe `
  --out .\dist\MyProduct-Setup-1.0.0.exe

# 3. Preview the Design B UI without touching disk
.\target\debug\tinpack-stub.exe --ui-demo
.\target\debug\tinpack-stub.exe --ui-demo-installed

# 4. Silent deployment & snapshot backup
.\dist\MyProduct-Setup-1.0.0.exe --diff --dir "C:\Apps\MyProduct"
.\dist\MyProduct-Setup-1.0.0.exe /S --dir "C:\Apps\MyProduct" --close-apps
.\dist\MyProduct-Setup-1.0.0.exe --backup --dir "C:\Apps\MyProduct" --backup-tag "golden" --backup-lock

# 5. Ed25519 keypair & signed bsdiff+zstd delta release
.\target\debug\tinpack.exe keygen --out .\keys
.\target\debug\tinpack.exe release `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --updater .\target\debug\tinpack-updater.exe `
  --prev-dir .\releases\v1.0.0 `
  --prev-version 1.0.0 `
  --sign-key .\keys\release.key `
  --out .\feed `
  --channel stable `
  --notes-en "Stability improvements and delta update support"

# 6. Check, preview, stage, apply, rollback & manage .tpbak via tinpack-updater.exe
.\target\debug\tinpack-updater.exe check --dir "C:\Apps\MyProduct" --source "https://updates.example.com/myproduct" --json
.\target\debug\tinpack-updater.exe diff --dir "C:\Apps\MyProduct" --source "https://updates.example.com/myproduct" --json
.\target\debug\tinpack-updater.exe stage --dir "C:\Apps\MyProduct" --source "https://updates.example.com/myproduct" --json
.\target\debug\tinpack-updater.exe apply --dir "C:\Apps\MyProduct" --now --relaunch --json
.\target\debug\tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json
.\target\debug\tinpack-updater.exe backup list --dir "C:\Apps\MyProduct" --json

# 7. Launch TinPack Studio visual builder
.\target\debug\tinpack-studio.exe --open .\my-app\tinpack.toml --lang en --theme dark
```

## Milestone Roadmap

All 5 milestones (**M1–M5**) are **Done** across a **7-crate workspace** with **71/71 tests** passing.

| Milestone | Status | Scope |
|---|---|---|
| **M1** | Done | Workspace foundation, `tinpack.toml`, `TNPK` single-EXE overlay, `ActionJournal`, silent CLI lifecycle |
| **M2** | Done | 5-format config deep-merge, SQLite WAL-safe migrations, `.tpbak` backup/restore, `ChangePreview` diff, Win32 integration |
| **M3** | Done | Design B floating `egui`/`eframe` UI (`Aura Orb` & `420×468` `Spatial Sheet`), adaptive dock, native Explorer picker, Dark/Light & KO/EN, WARP fallback |
| **M4** | Done | `crates/update` (`bsdiff+zstd` + Ed25519 static feeds), `crates/updater` (`tinpack-updater.exe`), `tinpack keygen/release` |
| **M5** | Done | `crates/studio` (`TinPack Studio` visual GUI builder with live embedded Design B preview & 1-click `Setup.exe` build) |

## Code signing policy

Free code signing provided by [SignPath.io](https://signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- **Committers and reviewers**: [jaon13](https://github.com/jaon13)
- **Approvers**: [jaon13](https://github.com/jaon13)
- **Privacy policy**: This program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it.

## Documentation & Links

- **[Official Site (GitHub Pages)](https://jaon13.github.io/tinpack/)** — Interactive bilingual showcase & docs hub (`site/`)
- **[Wiki](wiki/Home.md)** — Full 5-language (EN · KO · ES · zh-CN · JA) authoring, UI, merge/migration, backup, CLI, delta auto-updater, Studio, architecture, and troubleshooting guides
  - [Delta Auto-Updater](wiki/Delta-Auto-Updater.md) — `tinpack keygen/release`, Ed25519 signed static feeds, `bsdiff+zstd` delta + full fallback, and `tinpack-updater.exe` CLI/JSON contract
  - [TinPack Studio](wiki/TinPack-Studio.md) — Visual GUI builder, 6 editor tabs, live Design B preview, Ed25519 keygen, and 1-click `Setup.exe` packaging
- **[Security Policy](SECURITY.md)** — Private reporting, trust boundaries, and `SHA256SUMS` verification
- **[Architecture Specification](docs/SPEC.md)** — Detailed design specification
- **Sibling Remotion Launch Video**: `..\TinPack-video` (EN & KO `1080p60` + Social Preview `1280×640`)
