# Welcome to the TinPack Wiki

**TinPack** is a from-scratch native Windows standard installer, time-machine backup (`.tpbak`), and delta auto-updater written in **pure Rust** — the sibling utility to [tinbox](https://github.com/jaon13/tinbox).

It packages applications into a **single self-extracting `Setup.exe`** via a PE overlay container (`TNPK` footer, CRC32 + SHA-256), deep-merges **5 configuration formats** without losing user settings, runs **WAL-safe SQLite migrations** with a unified 3-tab **Pre-Flight Diff**, saves tamper-checked **`.tpbak` snapshots**, and presents a floating **Design B (Aura Orb & Spatial Sheet)** native `egui`/`eframe` UI with **zero external runtime dependencies**.

**Watch the 24s Demo:** [English (YouTube)](https://youtu.be/Fm0Mc_HBOAE) · [한국어 (YouTube)](https://youtu.be/WAKdZBBhHw4)

---

## Feature & Status Matrix

| Area | Status | Highlights |
|---|---|---|
| **M1: Foundation & Single-EXE Container** | Implemented & Tested | `tinpack.toml` schema, `TNPK` 64-byte PE overlay, `ActionJournal` atomic rollback, silent `/S` runtime |
| **M2: Core Actions, Merge, DB, Backup, Diff** | Implemented & Tested | JSON/YAML/TOML/INI/XML deep-merge, SQLite WAL-safe migrations, `.tpbak` snapshots, `ChangePreview` diff, Win32 services/shortcuts/registry/Restart Manager |
| **M3: Design B Floating Native UI (`crates/ui`)** | Implemented & Tested | `420×468` Aura Orb & Spatial Sheet, adaptive install-state dock, native Explorer picker, Dark/Light/System themes, KO/EN live toggle, automatic WARP fallback |
| **M4: Delta Auto-Updater (`crates/update`, `crates/updater`)** | Planned | `bsdiff+zstd` delta patches, Ed25519 signed static feeds, `tinpack-updater.exe` |
| **M5: Visual Builder (`TinPack Studio`)** | Planned | GUI authoring tool for `tinpack.toml` with live UI preview |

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

---

## Wiki Pages

1. **[[Quickstart and Authoring|Quickstart-and-Authoring]]** — Build from source, `tinpack.toml` reference, packaging, inspection, and `--sign-cmd` Authenticode signing.
2. **[[Design B Floating UI|Design-B-Floating-UI]]** — Aura Orb & Spatial Sheet (`420×468`), Smart Morphing, adaptive dock visibility, native Explorer integration, Dark/Light & KO/EN.
3. **[[Config Merge and DB Migrations|Config-Merge-and-DB-Migrations]]** — 5-format deep-merge, sensitive key masking, SQLite migrations, and unified 3-tab Diff Preview.
4. **[[Time-Machine Backup and Restore|Time-Machine-Backup-and-Restore]]** — `.tpbak` archive layout, SQLite online backup, golden locks, retention pruning, and air-gap export/import.
5. **[[CLI and Silent Deployment|CLI-and-Silent-Deployment]]** — Full `tinpack` & `tinpack-stub` CLI reference, MSI exit codes, and JSONL logging.
6. **[[Architecture and Roadmap|Architecture-and-Roadmap]]** — Crate structure, PE overlay binary format, `ActionJournal` rollback, Win32 integration, and M1–M5 roadmap.
7. **[[Troubleshooting and FAQ|Troubleshooting-and-FAQ]]** — Restart Manager locks, WARP fallback, UAC elevation, downgrade guard, and snapshot integrity.
