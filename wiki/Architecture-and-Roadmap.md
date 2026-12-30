<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ja">日本語</a></p>

# Architecture and Roadmap

TinPack is structured as a modular Rust workspace (`edition = "2024"`, `resolver = "3"`, `license = "MIT OR Apache-2.0"`).

---

## 1. Workspace Crates

| Crate | Path | Responsibility |
|---|---|---|
| `tinpack-core` | `crates/core` | Container PE overlay (`TNPK`), manifest parsing/schema, `InstallReceipt`, `tar+zstd` archive, `ActionJournal` rollback, 5-format config deep-merge, SQLite/external DB migrations, `.tpbak` backup engine, `ChangePreview` diff, Win32 integration, JSONL logger |
| `tinpack-packer` | `crates/packer` | `tinpack.exe` CLI (`init`, `validate`, `schema`, `build` with `--updater`, `keygen`, `release`, `inspect`, `--sign-cmd`) |
| `tinpack-ui` | `crates/ui` | Pure-Rust `egui`/`eframe` 0.31 Design B Floating UI (Aura Orb & Spatial Sheet, modals, native `rfd` Explorer dialogs, `i18n`, `theme`, `capture`, embedded preview support) |
| `tinpack-stub` | `crates/stub` | `tinpack-stub.exe` self-extracting installer & standalone maintenance runtime (GUI + silent CLI) |
| `tinpack-update` | `crates/update` | Ed25519 signing/verification, `releases.json` + `.sig` static feed transport (`https`, `\\UNC`, `file://`, local), `bsdiff+zstd` delta engine with auto full fallback, update coordinator (`check`, `diff`, `stage`, `apply`, `rollback_last`) |
| `tinpack-updater` | `crates/updater` | `tinpack-updater.exe` language-agnostic CLI/JSON sidecar updater and `.tpbak` backup management utility |
| `tinpack-studio` | `crates/studio` | `tinpack-studio.exe` visual GUI builder for authoring `tinpack.toml`, live embedded Design B preview, Ed25519 keygen, and 1-click `Setup.exe` packing |

---

## 2. Single-EXE PE Overlay Container (`container.rs`)

Instead of recompiling Rust for every customer build, `tinpack build` appends compressed payload bytes directly onto a pre-built `tinpack-stub.exe` followed by a fixed **64-byte `TNPK` footer**:

```text
+--------------------------------------+
| tinpack-stub.exe (PE binary)         |
+--------------------------------------+
| Payload archive (tar + zstd)         |  <- manifest, files, aux configs/migrations
+--------------------------------------+
| 64-byte TNPK Footer                  |  <- magic, version, flags, offset, len, CRC32, SHA-256
+--------------------------------------+
| [Optional PE Authenticode CertTable] |  <- skipped cleanly by inspect_container()
+--------------------------------------+
```

- **CRC32 & SHA-256 Verification**: Tampered headers or modified payloads are rejected immediately.
- **Authenticode-Aware Inspection**: `inspect_container` reads the PE Data Directory certificate table entry so post-build `signtool.exe` signing never breaks footer discovery.

---

## 3. Atomic Rollback (`ActionJournal`)

Every mutating step implements the `Action` trait and appends undo metadata to `ActionJournal`. If any step fails mid-way (file copy error, locked DLL, failed SQLite migration, failed config merge), TinPack unwinds executed steps in reverse order:
- Newly created files and directories are removed.
- Overwritten binaries and merged config files are restored from temporary backups.
- Registry values, environment variables, shortcuts, and hooks created in the run are reverted.

---

## 4. Win32 Native Integration (`win32.rs`)

All `unsafe` blocks are isolated inside `crates/core/src/win32.rs` with strict `#![deny(clippy::undocumented_unsafe_blocks)]` and `// SAFETY:` documentation:
- `SingleInstanceGuard` mutex (`1618` protection)
- Windows Restart Manager (`find_locking_processes`, graceful shutdown with `--close-apps`)
- Registry (`REG_SZ`, `REG_DWORD`, `REG_MULTI_SZ`, tree cleanup) & Environment Variables
- `.lnk` Shortcut creation & removal
- UAC elevation (`ShellExecuteW` `runas` handoff)
- Self-delete helper (`--self-delete --wait-pid`)
- Logical drive free-space probing, UI locale detection, `SetWindowRgn` rounded clipping, work-area centering, and `HWND_TOPMOST` toggling

---

## 5. Governance & Security

Workspace lints enforce strict production safety:
- `unwrap_used = "deny"`, `panic = "deny"`, `todo = "deny"`, `unimplemented = "deny"`, `dbg_macro = "deny"`
- `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks = "deny"`, `missing_safety_doc = "deny"`
- `cargo-deny` license policy allowing permissive licenses only (`MIT`, `Apache-2.0`, `BSD`, `BSL-1.0`, `OFL-1.1`, `Ubuntu-font-1.0`, etc.)

---

## 6. Milestone Roadmap

All 5 milestones (**M1–M5**) are **Done** across the **7-crate workspace** (**70/70 tests** passing).

- **M1 (Done)**: Workspace foundation, `tinpack.toml`, `TNPK` single-EXE overlay, `ActionJournal`, silent CLI lifecycle (`e2e_m1`).
- **M2 (Done)**: 5-format config deep-merge, SQLite WAL-safe migrations, `.tpbak` backup/restore, `ChangePreview` diff, Win32 services/registry/shortcuts/hooks/Restart Manager (`e2e_m2`).
- **M3 (Done)**: Design B pure-Rust `egui`/`eframe` UI (`Aura Orb` + `420×468` `Spatial Sheet`), adaptive dock, native Explorer picker, Dark/Light/System themes, KO/EN toggle, WARP fallback, automated PNG capture.
- **M4 (Done)**: `crates/update` (`bsdiff+zstd` delta patches + auto full fallback + Ed25519 signed static feeds) + `crates/updater` (`tinpack-updater.exe`) + `tinpack keygen/release` (`e2e_m4`).
- **M5 (Done)**: `crates/studio` (`TinPack Studio` visual GUI builder with 6 editor tabs, live embedded Design B preview, Ed25519 keygen, and 1-click `Setup.exe` packing).
