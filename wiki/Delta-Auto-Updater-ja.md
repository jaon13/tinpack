<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# 差分自動アップデーター

TinPack は `crates/update`（`tinpack-update`）に完全な静的フィード・Ed25519 検証・`bsdiff+zstd` 差分自動アップデートパイプラインを搭載しており、**`tinpack.exe`（`keygen`、`release`、`build --updater`）** とスタンドアロン CLI/JSON サイドカーランタイム **`tinpack-updater.exe`** から利用できます。

動的なアップデートサーバーやデータベースは不要です。HTTPS オブジェクトストレージ、Windows の `\\UNC` ネットワーク共有、`file://`、またはローカルディレクトリ上に静的ファイルを配置するだけで運用できます。

---

## 1. リリース署名鍵 (`tinpack keygen`)

OS の暗号論的 RNG を使用して Ed25519 鍵ペアを生成します。

```powershell
tinpack.exe keygen --out .\keys
```

これにより 2 つの Base64 エンコード鍵ファイルが作成されます:
- `keys\release.key` — 32 バイト Ed25519 **秘密鍵**（オフラインまたは CI シークレットで厳重に保管し、インストーラーには絶対に含めないでください）。
- `keys\release.pub` — 32 バイト Ed25519 **公開鍵**（`tinpack.toml` の `[update].public_key_ed25519` に埋め込みます）。

CLI にはそのまま貼り付け可能な `public_key_ed25519 = "..."` 行も表示されます。

---

## 2. 署名付きリリースの公開 (`tinpack release`)

1 コマンドで署名付き静的リリースバンドルをビルドします。

```powershell
tinpack.exe release `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --prev-dir .\releases\v1.0.0 `
  --prev-version 1.0.0 `
  --sign-key .\keys\release.key `
  --out .\feed `
  --channel stable `
  --notes-ko "안정성 개선 및 델타 업데이트 지원" `
  --notes-en "Stability improvements and delta update support" `
  --level 6
```

### 主なオプション
| フラグ | 説明 |
|---|---|
| `--manifest <TOML>` | `tinpack.toml` のパス（既定: `tinpack.toml`） |
| `--stub <EXE>` | 事前ビルド済みの `tinpack-stub.exe` ランタイム |
| `--updater <EXE>` | 任意の `tinpack-updater.exe`（`FLAG_HAS_UPDATER` 付きで `tinpack-updater.exe` として同梱） |
| `--prev-dir <DIR>` / `--prev-version <VER>` | 任意のペア。前バージョンからの `bsdiff+zstd` 差分パッチを生成 |
| `--sign-key <KEY>` | 分離 Ed25519 署名に使用する `release.key` のパス |
| `--out <DIR>` | 静的フィード出力先ディレクトリ |
| `--channel <NAME>` | リリースチャネル（既定: `stable`） |
| `--notes-ko` / `--notes-en` | `releases.json` 内に格納される多言語リリースノート |
| `--level <N>` | Zstd 圧縮レベル（既定: `6`） |
| `--sign-cmd <CMD>` | 任意の外部 Authenticode 署名コマンドテンプレート |

### 生成される静的フィード構成
```text
feed/
├── Setup-1.1.0.exe                         # Single self-extracting installer
├── releases.json                           # Schema v1 static feed metadata
├── releases.json.sig                       # Detached Base64 Ed25519 signature
└── 1.1.0/
    ├── MyProduct-1.1.0-full.tar.zst        # Full fallback archive
    └── delta-1.0.0-to-1.1.0.tar.zst        # Optional bsdiff+zstd delta archive
```

---

## 3. フィードスキーマと Ed25519 署名検証

`releases.json`（`schema_version = 1`）では、リリースメタデータ、リリースノート、フルアーカイブ情報、および任意のバージョン別差分情報を宣言します。

```json
{
  "schema_version": 1,
  "app_id": "com.example.myproduct",
  "channel": "stable",
  "latest_version": "1.1.0",
  "published_at_utc": "2027-01-10T06:00:00Z",
  "min_supported_version": "1.0.0",
  "notes_ko": "안정성 개선 및 델타 업데이트 지원",
  "notes_en": "Stability improvements and delta update support",
  "full": {
    "url": "1.1.0/MyProduct-1.1.0-full.tar.zst",
    "sha256": "...",
    "size": 48234496
  },
  "deltas": [
    {
      "from_version": "1.0.0",
      "algo": "bsdiff+zstd",
      "url": "1.1.0/delta-1.0.0-to-1.1.0.tar.zst",
      "sha256": "...",
      "size": 1945600
    }
  ]
}
```

> **セキュリティ不変条件:** `fetch_verified_feed` は `releases.json` を解析する **前に** 分離 Base64 Ed25519 署名（`releases.json.sig`）を検証します。改ざんされた JSON、誤った署名鍵、または `.sig` ファイル欠落は即座に `SignatureInvalid` で拒否されます。

---

## 4. `bsdiff+zstd` 差分と自動フルフォールバック

各差分アーカイブにはファイル単位の操作（`added`、`patched`、`deleted`、`unchanged`）を記録した `delta-manifest.json` が含まれます。

アップデートのステージング時（`stage_update`）:
1. TinPack は `feed.find_delta_for(current_version)` で一致する `bsdiff+zstd` アーティファクトを確認します。
2. 各 `patched` エントリについて、インストール済みベースファイルの SHA-256 を `old_sha256` と照合し、`bsdiff::patch` を適用した上で出力を `new_sha256` で検証します。
3. パストラバーサルの試み（例: `../escape.txt`）は `UnsafePath` で拒否されます。
4. インストール済みバージョン向けの差分が存在しない場合、またはいずれかのベースファイルが SHA-256 検証に失敗した場合（`BaseHashMismatch`）、TinPack は **自動的に署名付きフルアーカイブのダウンロードと展開へフォールバック** します（`fell_back_to_full: true`）。
5. 保護された内部ファイル（`tinpack-updater.exe`、`install-receipt.json` など）は更新中も維持されます。

---

## 5. 対応フィードトランスポート

`FeedSource::parse` は以下の静的ソースのいずれかを受け付けます:
- **HTTP / HTTPS**: `https://updates.example.com/myproduct`（または `.../releases.json` への直接リンク。メタデータ上限 4 MiB、アーティファクト上限 512 MiB、タイムアウト 120 秒）
- **Windows UNC 共有**: `\\nas\share\updates\myproduct`
- **`file://` URI**: `file:///E:/updates/my%20app` または `file://nas/share/updates`
- **ローカルディレクトリ**: `D:\Releases\MyProduct`

### オフラインインストーラー確認 (`--installer`)
エアギャップ環境では、`check`、`diff`、または `apply` に `--installer <Setup.exe>` を渡します。`check_installer_exe` はインストーラーバイナリを **実行せずに** PE オーバーレイフッター（`TNPK`）を検査し、埋め込みマニフェストを読み取ります。

---

## 6. `tinpack-updater.exe` CLI および JSON 契約

`--dir` を省略すると、`tinpack-updater.exe` が配置されているディレクトリが既定値になります。どのコマンドにも `--json` を追加すると構造化 JSON 出力になり、エラー時は非ゼロで終了して `stderr` に `error: ...` を出力します。

### 更新ライフサイクルコマンド

| コマンド | フラグ | 動作 |
|---|---|---|
| `check` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--json` | フィード署名（または PE オーバーレイ）を検証し、新しいバージョンの有無、モード（`delta`/`full`）、バイトサイズ、多言語リリースノートを報告 |
| `diff` | `--dir`, `--source` \| `--installer` \| `--snapshot`, `--pubkey`, `--backup-dir`, `--json` | 更新またはスナップショット復元前に統合 `ChangePreview` を出力。ステージング済みメタデータがあれば既定で使用 |
| `stage` | `--dir`, `--source`, `--pubkey`, `--json` | 更新をダウンロード・検証し `.tinpack-staging/` に展開（差分優先、フルへ自動フォールバック）。JSON 出力には `"staged": true` と `StagedUpdateMeta` が含まれる |
| `apply` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--wait-pid`, `--now`, `--relaunch`, `--no-backup`, `--backup-dir`, `--allow-downgrade`, `--json` | `--wait-pid` を待機し、必要に応じて Restart Manager でロック中アプリを終了（`--now`）。`--no-backup` 未指定時はアップグレード前 `.tpbak` スナップショットを自動作成し、アトミックな `ActionJournal` スワップ、`install-receipt.json` 更新、および任意のアプリ再起動を実行 |
| `rollback` | `--dir`, `--backup-dir`, `--json` | バックアップストアから最新の `.tpbak` スナップショットを復元 |

### スナップショットバックアップサブコマンド (`tinpack-updater backup`)

すべての `backup` サブコマンドは `--dir`、`--backup-dir`、`--json` を受け付けます。

| サブコマンド | 例 |
|---|---|
| `create` | `tinpack-updater.exe backup create --tag "pre-patch" --lock --json` |
| `list` | `tinpack-updater.exe backup list --json` |
| `lock` | `tinpack-updater.exe backup lock <ID> --json` |
| `unlock` | `tinpack-updater.exe backup unlock <ID> --json` |
| `restore` | `tinpack-updater.exe backup restore <ID_OR_TPBAK_FILE> --json` |
| `export` | `tinpack-updater.exe backup export <ID> --out D:\usb --json` |
| `import` | `tinpack-updater.exe backup import D:\usb\snapshot.tpbak --json` |

### エンドツーエンド更新ワークフロー例

```powershell
# 1. Check for updates
.\tinpack-updater.exe check --dir "C:\Apps\MyProduct" --json

# 2. Preview file/config/DB changes
.\tinpack-updater.exe diff --dir "C:\Apps\MyProduct" --json

# 3. Stage in the background (delta with automatic full fallback)
.\tinpack-updater.exe stage --dir "C:\Apps\MyProduct" --json

# 4. Close locking processes, auto-backup to .tpbak, swap atomically, and relaunch
.\tinpack-updater.exe apply --dir "C:\Apps\MyProduct" --now --relaunch --json

# 5. If needed, roll back to the previous .tpbak snapshot
.\tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json
```

### `Setup.exe` への `tinpack-updater.exe` 同梱
`tinpack build`（または `tinpack release`）に `--updater` を渡します。

```powershell
tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --out .\dist\MyProduct-Setup-1.0.0.exe
```

これにより `tinpack-updater.exe` がインストールルートへ直接同梱され、64 バイト `TNPK` PE オーバーレイフッターに `FLAG_HAS_UPDATER` が設定されます。`manifest.update.enabled` が true の場合、`install-receipt.json` に `update_feed_url`、`update_channel`、`update_public_key_ed25519` が記録されるため、以降は追加フラグなしで `tinpack-updater.exe` を実行できます。
