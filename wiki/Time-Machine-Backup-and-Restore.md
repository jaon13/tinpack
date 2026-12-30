<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ja">日本語</a></p>

# Time-Machine Backup and Restore (`.tpbak`)

For desktop apps, workstations, and offline PCs alike, TinPack includes an optional **time-machine snapshot engine** (`crates/core/src/backup.rs`) that captures app files, user data, configs, and live SQLite databases in a single verified archive.

---

## 1. Archive Format (`.tpbak`)

Each snapshot is stored as a self-contained **`.tpbak`** archive (`tar + zstd`) accompanied by a lightweight `<id>.meta.json` index file for instant UI listing without decompressing archives.

Internal layout:
```text
snapshot.json             # schema_version, SnapshotMeta, install_dir, file SHA-256 list, registry/service meta
files/<rel_path>          # Installed program files tracked by InstallReceipt
include/<rel_path>        # Extra user/app paths specified in manifest.backup.include_paths
db/<db_filename>          # Consistent online SQLite backup via backup_sqlite_safe
meta/registry.json        # Captured registry entries (when enabled)
meta/services.json        # Captured Windows service configs (when enabled)
```

Every archived entry and the outer `.tpbak` file are verified with **SHA-256**. Tampered or corrupted archives are rejected before any file on disk is overwritten.

---

## 2. Safety Snapshots & Retention

- **Automatic Pre-Upgrade Snapshot**: Created automatically before upgrades when `auto_before_upgrade = true` (enabled in the UI only for already-installed products).
- **Automatic Pre-Uninstall Snapshot**: Saves state before removing an application when `auto_before_uninstall = true`.
- **Automatic Pre-Restore Snapshot**: Before rolling back to an older snapshot, TinPack automatically captures the *current* state so a restore itself is reversible.
- **Golden / Locked Snapshots (`locked = true`)**: Protected snapshots (e.g., *"Stable release"*) are exempt from automatic retention pruning.
- **Retention Pruning (`max_snapshots`)**: Keeps the newest `3`, `5`, `10`, or unlimited (`0`) unlocked snapshots. Configurable in both `tinpack.toml` and optionally in the UI when `allow_ui_retention_edit = true`.

---

## 3. CLI Usage & Air-Gap Transfer

```powershell
# Create a manual golden snapshot (exempt from auto-pruning)
Setup.exe --backup `
  --dir "C:\Apps\MyProduct" `
  --backup-dir "D:\Backups\MyProduct" `
  --backup-tag "stable-release" `
  --backup-lock

# Restore from a snapshot ID or external .tpbak file
Setup.exe --restore "1798614131-000000-stable-release" `
  --dir "C:\Apps\MyProduct" `
  --backup-dir "D:\Backups\MyProduct"

# Skip automatic snapshot during scripted CI upgrades
Setup.exe /S --no-auto-backup --dir "C:\Apps\MyProduct"
```

### Air-Gap Export / Import
In the **Backup** tab of the Design B UI:
- **Export** copies a `.tpbak` archive + metadata to removable media or a network share.
- **Import** opens any `.tpbak` file via native Windows Explorer, computes a **Restore Diff Preview** immediately, and lets users inspect file/config/DB differences before restoring.
