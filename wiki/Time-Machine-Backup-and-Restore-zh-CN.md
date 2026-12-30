<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ja">日本語</a></p>

# 时间机器备份与还原（`.tpbak`）

无论面向桌面应用、工作站还是离线 PC，TinPack 都内置了可选的**时间机器备份 / 快照备份（`.tpbak`）引擎**（`crates/core/src/backup.rs`），可将应用文件、用户数据、配置与运行中的 SQLite 数据库打包为单个经过校验的归档文件。

---

## 1. 归档格式（`.tpbak`）

每个快照都保存为一个自包含的 **`.tpbak`** 归档文件（`tar + zstd`），并附带轻量的 `<id>.meta.json` 索引文件，使界面无需解压归档即可瞬间列出所有快照。

内部目录结构：
```text
snapshot.json             # schema_version, SnapshotMeta, install_dir, file SHA-256 list, registry/service meta
files/<rel_path>          # Installed program files tracked by InstallReceipt
include/<rel_path>        # Extra user/app paths specified in manifest.backup.include_paths
db/<db_filename>          # Consistent online SQLite backup via backup_sqlite_safe
meta/registry.json        # Captured registry entries (when enabled)
meta/services.json        # Captured Windows service configs (when enabled)
```

每个归档条目以及外部 `.tpbak` 文件本体均经过 **SHA-256** 校验。被篡改或损坏的归档在覆盖磁盘上的任何文件之前都会被拒绝。

---

## 2. 安全快照与保留策略

- **升级前自动快照**：当 `auto_before_upgrade = true` 时，在执行升级前自动创建（在 UI 中仅对已安装的产品显示并启用）。
- **卸载前自动快照**：当 `auto_before_uninstall = true` 时，在卸载应用前自动保存当前状态。
- **还原前自动快照**：在回滚至较早快照前，TinPack 会自动捕获*当前*状态，因此还原操作本身也可逆转。
- **黄金 / 锁定快照（`locked = true`）**：受保护的快照（例如 *“稳定版本”*）不受自动保留策略清理影响。
- **保留数量清理（`max_snapshots`）**：保留最新的 `3`、`5`、`10` 个或不限数量（`0`）的未锁定快照。既可在 `tinpack.toml` 中配置，也可在 `allow_ui_retention_edit = true` 时由用户在界面中调整。

---

## 3. CLI 用法与离线传输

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

### 离线导出 / 导入
在 Design B 界面的 **Backup（备份）** 标签页中：
- **Export（导出）**：将 `.tpbak` 归档及元数据复制到移动存储介质或网络共享目录。
- **Import（导入）**：通过原生 Windows 资源管理器打开任意 `.tpbak` 文件，立即计算**还原差异预览（Restore Diff Preview）**，让用户在还原前检查文件、配置与数据库差异。
