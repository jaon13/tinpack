<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# CLI とサイレント配布

TinPack は、パッケージ作成ツール（`tinpack.exe`）とインストール / 保守ランタイム（`tinpack-stub.exe` / パック済み `Setup.exe`）を分離しています。

---

## 1. パッカー CLI (`tinpack.exe`)

| コマンド | 説明 |
|---|---|
| `tinpack init --dir <DIR> --name <NAME>` | スターター `tinpack.toml` マニフェストを生成 |
| `tinpack validate --manifest <FILE>` | マニフェストルール、バージョン、重複 ID を解析・検証 |
| `tinpack schema [--out <FILE>]` | `schemars` で生成された JSON Schema を出力または保存 |
| `tinpack build --manifest <FILE> --stub <EXE> --out <EXE> [--level 6] [--skip-uninstall-stub] [--sign-cmd <CMD>]` | 任意の外部署名付きで単一 EXE インストーラーをパック |
| `tinpack inspect <SETUP_EXE> [--json]` | PE オーバーレイフッター、マニフェスト概要、ペイロード SHA-256 を検査 |

---

## 2. インストーラーおよび保守ランタイム (`Setup.exe` / `tinpack-stub.exe`)

| フラグ | 説明 |
|---|---|
| `/S`, `-q`, `--quiet` | 対話 UI を出さずにサイレント実行 |
| `--dir <PATH>` | インストール先ディレクトリを上書き |
| `--scope <per_user\|per_machine>` | インストールスコープを上書き |
| `--components <a,b,c>` | カンマ区切りのオプションコンポーネント ID |
| `--set <KEY=VAL>` | ウィザード応答値を上書き（複数指定可） |
| `--answers <FILE>` | `.toml` または `.json` ファイルから応答を読み込み |
| `--dry-run` | ディスクを変更せずに実行予定ステップを出力 |
| `--diff` | 統合ファイル / 設定 / DB の `ChangePreview` 差分を出力 |
| `--modify` | アップグレードバージョン判定なしでインストール済みコンポーネントを変更 |
| `--repair` | レシートハッシュとインストール済みファイルを照合し不一致を修復 |
| `--uninstall` | 既存のインストールをアンインストール（単体スタブの既定動作） |
| `--allow-downgrade` | 新しいバージョン上への古いバージョンのインストールを許可 |
| `--close-apps` | Windows Restart Manager で対象ファイルをロック中のアプリを正常終了 |
| `--backup` | 手動 `.tpbak` スナップショットを作成 |
| `--backup-dir <PATH>` | スナップショット保存先ディレクトリを上書き |
| `--backup-tag <TAG>` | 手動スナップショットにラベルを付与（既定: `manual`） |
| `--backup-lock` | 保持期間整理から手動スナップショットを保護（ロック） |
| `--restore <ID_OR_PATH>` | スナップショット ID または `.tpbak` ファイルパスから復元 |
| `--no-auto-backup` | アップグレード前 / アンインストール前の自動スナップショットをスキップ |
| `--log <PATH>` | カスタム JSONL ログファイルパス |
| `--json-progress` | 構造化 NDJSON 進捗 / 結果イベントを stdout に出力 |
| `--ui-demo` | Design B UI プレビューを起動（新規インストール状態、ディスク書き込みなし） |
| `--ui-demo-installed` | Design B UI プレビューを起動（インストール済み状態） |
| `--theme <dark\|light\|system>` | デモモードの UI テーマを上書き |
| `--lang <ko\|en>` | デモモードの UI ロケールを上書き |
| `--force-warp` | UI に Microsoft WARP ソフトウェアレンダラーを強制 |
| `--smoke-exit-ms <MS>` | 指定ミリ秒後に UI を自動終了 |
| `--capture-dir <DIR>` | 代表的な 6 枚の RGB PNG スクリーンショットをキャプチャして終了 |

---

## 3. サイレント配布の例

```powershell
# Preview exact changes before deploying to a production PC
.\MyProduct-Setup-1.4.0.exe --diff --dir "C:\Apps\MyProduct"

# Dry-run plan check
.\MyProduct-Setup-1.4.0.exe --dry-run --scope per_machine --dir "C:\Program Files\MyProduct"

# Unattended install with JSON answers and Restart Manager close-apps
.\MyProduct-Setup-1.4.0.exe /S `
  --dir "C:\Program Files\MyProduct" `
  --answers .\deploy-answers.json `
  --close-apps `
  --json-progress `
  --log "C:\Logs\myproduct-install.jsonl"
```

---

## 4. MSI 互換終了コード

SCCM、Intune、Ansible、カスタム自動化スクリプトが結果を正確に処理できるよう、TinPack は `std::process::exit` 経由で標準 Windows Installer 終了コードを返します。

| コード | 定数 | 意味 |
|---:|---|---|
| `0` | `SUCCESS` | 正常完了 |
| `1602` | `USER_CANCELLED` | ユーザーによるキャンセル |
| `1603` | `FATAL_ERROR` | 致命的エラー（可能な限りジャーナルをロールバック済み） |
| `1618` | `ANOTHER_INSTALL_IN_PROGRESS` | 別のインストーラープロセスが単一インスタンスミューテックスを保持中 |
| `1638` | `HIGHER_VERSION_INSTALLED` | より新しいバージョンが既に存在（`--allow-downgrade` で上書き可） |
| `3010` | `SUCCESS_REBOOT_REQUIRED` | 成功。完了に Windows の再起動が必要 |
