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
8. **[[Architecture and Roadmap|Architecture-and-Roadmap]]** — 7-crate structure, PE overlay binary format, `ActionJournal` rollback, Win32 integration, and M1–M5 roadmap (70/70 tests passing).
9. **[[Troubleshooting and FAQ|Troubleshooting-and-FAQ]]** — Restart Manager locks, WARP fallback, UAC elevation, downgrade guard, and snapshot integrity.
