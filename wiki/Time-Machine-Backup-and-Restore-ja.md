<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# タイムマシンバックアップと復元 (`.tpbak`)

デスクトップアプリ、ワークステーション、オフライン PC のいずれにも適用できるよう、TinPack にはアプリファイル、ユーザーデータ、設定ファイル、稼働中の SQLite データベースを 1 つの検証済みアーカイブへ保存するオプションの **タイムマシンバックアップ / スナップショットバックアップエンジン**（`crates/core/src/backup.rs`）が組み込まれています。

---

## 1. アーカイブ形式 (`.tpbak`)

各スナップショットは自己完結型の **`.tpbak`** アーカイブ（`tar + zstd`）として保存され、アーカイブを展開せずに UI で即座に一覧表示できるよう軽量の `<id>.meta.json` インデックスファイルが付属します。

内部レイアウト:
```text
snapshot.json             # schema_version, SnapshotMeta, install_dir, file SHA-256 list, registry/service meta
files/<rel_path>          # Installed program files tracked by InstallReceipt
include/<rel_path>        # Extra user/app paths specified in manifest.backup.include_paths
db/<db_filename>          # Consistent online SQLite backup via backup_sqlite_safe
meta/registry.json        # Captured registry entries (when enabled)
meta/services.json        # Captured Windows service configs (when enabled)
```

すべてのアーカイブエントリおよび外側の `.tpbak` ファイルは **SHA-256** で検証されます。改ざんまたは破損したアーカイブは、ディスク上のファイルが上書きされる前に拒否されます。

---

## 2. 安全スナップショットと保持期間管理

- **アップグレード前の自動スナップショット**: `auto_before_upgrade = true` の場合、アップグレード前に自動作成されます（UI では既にインストール済みの製品でのみ有効化されます）。
- **アンインストール前の自動スナップショット**: `auto_before_uninstall = true` の場合、アプリケーション削除前に状態を保存します。
- **復元前の自動スナップショット**: 古いスナップショットへロールバックする前に、復元操作自体も元に戻せるよう *現在の状態* を自動保存します。
- **ゴールデン / ロックスナップショット (`locked = true`)**: 保護対象のスナップショット（例: *「安定版リリース」*）は自動保持期間整理の対象から除外されます。
- **保持期間整理 (`max_snapshots`)**: ロックされていない最新 `3`、`5`、`10` 世代、または無制限（`0`）を保持します。`tinpack.toml` で設定でき、`allow_ui_retention_edit = true` の場合は UI からも変更可能です。

---

## 3. CLI 使用例とエアギャップ転送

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

### エアギャップ環境向けエクスポート / インポート
Design B UI の **Backup** タブでは:
- **Export**: `.tpbak` アーカイブとメタデータをリムーバブルメディアやネットワーク共有へコピーします。
- **Import**: ネイティブ Windows エクスプローラーで任意の `.tpbak` ファイルを開き、直ちに **Restore Diff Preview** を計算して、復元前にファイル / 設定 / DB の差分を確認できます。
