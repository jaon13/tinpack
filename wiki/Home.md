<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ja">日本語</a></p>

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/assets/tinpack.svg" width="96" height="96" alt="TinPack sealed box icon" />
</p>

<h1 align="center">TinPack</h1>

<p align="center">
  <strong>Pure-Rust native Windows standard installer, time-machine backup (<code>.tpbak</code>), and delta auto-updater</strong><br />
  Single self-extracting <code>Setup.exe</code> · 5-format config deep-merge · SQLite WAL-safe migrations · Floating Design B UI · <code>TinPack Studio</code>
</p>

<p align="center">
  <a href="https://github.com/jaon13/tinpack/releases/latest"><img src="https://img.shields.io/github/v/release/jaon13/tinpack?style=flat-square&color=10b981&label=release" alt="Latest Release" /></a>
  <a href="https://crates.io/crates/tinpack"><img src="https://img.shields.io/crates/v/tinpack?style=flat-square&color=0ea5e9&label=tinpack" alt="crates.io tinpack" /></a>
  <a href="https://crates.io/crates/tinpack-studio"><img src="https://img.shields.io/crates/v/tinpack-studio?style=flat-square&color=0ea5e9&label=tinpack-studio" alt="crates.io tinpack-studio" /></a>
  <a href="https://github.com/jaon13/tinpack/blob/main/LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-f59e0b?style=flat-square" alt="License" /></a>
  <a href="https://jaon13.github.io/tinpack/"><img src="https://img.shields.io/badge/site-GitHub%20Pages-6366f1?style=flat-square" alt="Official Site" /></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-0ea5e9?style=flat-square" alt="Built with Rust" />
</p>

<p align="center">
  <a href="https://jaon13.github.io/tinpack/"><strong>Official Site</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring"><strong>Quickstart</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI"><strong>Design B UI</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater"><strong>Delta Updater</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio"><strong>TinPack Studio</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap"><strong>Architecture</strong></a>
</p>

<p align="center">
  <a href="https://youtu.be/Fm0Mc_HBOAE">
    <img src="https://img.youtube.com/vi/Fm0Mc_HBOAE/maxresdefault.jpg" width="680" alt="Watch TinPack 24s launch demo on YouTube" />
  </a>
  <br />
  <sub>🎬 <strong>24s Launch Demo:</strong> <a href="https://youtu.be/Fm0Mc_HBOAE"><strong>English</strong></a> · <a href="https://youtu.be/WAKdZBBhHw4"><strong>한국어</strong></a></sub>
</p>

---

**TinPack** is a from-scratch native Windows standard installer, time-machine backup (`.tpbak`), and delta auto-updater written in **pure Rust** — the sibling utility to [tinbox](https://github.com/jaon13/tinbox).

It packages applications into a **single self-extracting `Setup.exe`** via a PE overlay container (`TNPK` footer, CRC32 + SHA-256), deep-merges **5 configuration formats** without losing user settings, runs **WAL-safe SQLite migrations** with a unified 3-tab **Pre-Flight Diff**, saves tamper-checked **`.tpbak` snapshots**, and presents a floating **Design B (Aura Orb & Spatial Sheet)** native `egui`/`eframe` UI with **zero external runtime dependencies**.

---

## Install Matrix (`v0.1.0`)

| Method | Command / Download | Notes |
|---|---|---|
| **Windows Installer (`Setup.exe`)** | [`tinpack-v0.1.0-x86_64-pc-windows-msvc-setup.exe`](https://github.com/jaon13/tinpack/releases/latest) | Self-packaged TinPack installer (`+crt-static`), selectable per-user or per-machine, `PATH` + Start Menu `TinPack Studio` |
| **WinGet** | `winget install jaon13.TinPack` | PR [#522101](https://github.com/microsoft/winget-pkgs/pull/522101) submitted (awaiting moderation) |
| **Cargo (`crates.io`)** | `cargo install tinpack tinpack-stub tinpack-updater tinpack-studio` | Installs CLI, stub, updater, and visual Studio builder from source |
| **Portable ZIP** | [GitHub Releases](https://github.com/jaon13/tinpack/releases/latest) | All 4 static-CRT binaries (`+crt-static`) + licenses + `SHA256SUMS` |

> [!TIP]
> Release binaries link the MSVC CRT statically (`+crt-static`) — **zero `VCRUNTIME140.dll` or Visual C++ Redistributable required.**

---

## Feature & Status Matrix

| Area | Status | Highlights |
|---|---|---|
| **M1: Foundation & Single-EXE Container** | Implemented & Tested | `tinpack.toml` schema, `TNPK` 64-byte PE overlay, `ActionJournal` atomic rollback, silent `/S` runtime |
| **M2: Core Actions, Merge, DB, Backup, Diff** | Implemented & Tested | JSON/YAML/TOML/INI/XML deep-merge, SQLite WAL-safe migrations, `.tpbak` snapshots, `ChangePreview` diff, Win32 services/shortcuts/registry/Restart Manager |
| **M3: Design B Floating Native UI (`crates/ui`)** | Implemented & Tested | `420×468` Aura Orb & Spatial Sheet, adaptive install-state dock, native Explorer picker, Dark/Light/System themes, KO/EN live toggle, automatic WARP fallback |
| **M4: Delta Auto-Updater (`crates/update`, `crates/updater`)** | Implemented & Tested | `bsdiff+zstd` delta patches with auto full fallback, Ed25519 signed static feeds (`releases.json` + `.sig`), `tinpack keygen/release`, `tinpack-updater.exe` |
| **M5: Visual Builder (`TinPack Studio`, `crates/studio`)** | Implemented & Tested | 6-tab visual GUI builder for `tinpack.toml`, live embedded Design B preview (`Fresh`/`Installed`/`Orb`), Ed25519 keygen, 1-click `Setup.exe` build |

---

## Quick Command Matrix

| Task | Command |
|---|---|
| Initialize starter manifest | `tinpack init --dir ./app --name MyProduct` |
| Validate `tinpack.toml` | `tinpack validate --manifest tinpack.toml` |
| Export JSON Schema | `tinpack schema --out tinpack.schema.json` |
| Build single `Setup.exe` | `tinpack build --manifest tinpack.toml --stub tinpack-stub.exe --out Setup.exe` |
| Inspect packed EXE | `tinpack inspect Setup.exe --json` |
| Preview Design B UI (fresh) | `tinpack-stub.exe --ui-demo` |
| Preview Design B UI (installed) | `tinpack-stub.exe --ui-demo-installed` |
| Silent unattended install | `Setup.exe /S --dir "C:\Apps\MyProduct" --answers answers.toml` |
| Manual snapshot backup | `Setup.exe --backup --dir "C:\Apps\MyProduct" --backup-tag "golden" --backup-lock` |
| Generate Ed25519 keypair | `tinpack keygen --out ./keys` |
| Build signed delta release | `tinpack release --manifest tinpack.toml --stub tinpack-stub.exe --updater tinpack-updater.exe --prev-dir ./v1.0.0 --prev-version 1.0.0 --sign-key ./keys/release.key --out ./feed` |
| Check/apply update (JSON) | `tinpack-updater.exe check --source https://updates.example.com/app --json` |
| Roll back last snapshot | `tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json` |
| Launch TinPack Studio | `tinpack-studio.exe --open tinpack.toml --lang en --theme dark` |

---

## Wiki Pages

1. **[[Quickstart and Authoring|Quickstart-and-Authoring]]** — Build from source, `tinpack.toml` reference, packaging, inspection, and `--sign-cmd` Authenticode signing.
2. **[[Design B Floating UI|Design-B-Floating-UI]]** — Aura Orb & Spatial Sheet (`420×468`), Smart Morphing, adaptive dock visibility, native Explorer integration, Dark/Light & KO/EN.
3. **[[Config Merge and DB Migrations|Config-Merge-and-DB-Migrations]]** — 5-format deep-merge, sensitive key masking, SQLite migrations, and unified 3-tab Diff Preview.
4. **[[Time-Machine Backup and Restore|Time-Machine-Backup-and-Restore]]** — `.tpbak` archive layout, SQLite online backup, golden locks, retention pruning, and air-gap export/import.
5. **[[CLI and Silent Deployment|CLI-and-Silent-Deployment]]** — Full `tinpack` & `tinpack-stub` CLI reference, MSI exit codes, and JSONL logging.
6. **[[Delta Auto-Updater|Delta-Auto-Updater]]** — `tinpack keygen/release`, `releases.json` + Ed25519 `.sig` verification, `bsdiff+zstd` delta + full fallback, and `tinpack-updater.exe` CLI/JSON contract.
7. **[[TinPack Studio|TinPack-Studio]]** — Visual GUI builder (`tinpack-studio.exe`), 6 editor tabs, live embedded Design B preview, Ed25519 key generation, 1-click `Setup.exe` build, and CLI flags.
8. **[[Architecture and Roadmap|Architecture-and-Roadmap]]** — 7-crate structure, PE overlay binary format, `ActionJournal` rollback, Win32 integration, and M1–M5 roadmap (71/71 tests passing).
9. **[[Troubleshooting and FAQ|Troubleshooting-and-FAQ]]** — Restart Manager locks, WARP fallback, UAC elevation, downgrade guard, and snapshot integrity.
