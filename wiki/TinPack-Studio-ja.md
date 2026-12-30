<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# TinPack Studio

**TinPack Studio**（`tinpack-studio.exe`、`crates/studio`）は、`tinpack.toml` の作成、埋め込み **Design B (Aura Orb & Spatial Sheet)** ステージ上でのライブプレビュー、Ed25519 リリース署名鍵ペアの生成、そしてワンクリックでの単一自己解凍型 `Setup.exe` ビルドを行うピュア Rust 製ビジュアル GUI ビルダーです。

Sealed Tin Pack アプリアイコンを備えたリサイズ可能な `1220×760` デスクトップウィンドウ（最小 `1040×660`）として動作し、ハードウェア `wgpu` レンダリングと自動 **Microsoft WARP** ソフトウェアフォールバックに対応します。

---

## 1. ビジュアルプレビュー

| App & Branding (Dark) | Auto-Update (Light) |
|---|---|
| ![TinPack Studio Branding Dark](../docs/screenshots/studio/en/dark/studio_branding.png) | ![TinPack Studio Update Light](../docs/screenshots/studio/en/light/studio_update.png) |
| **Backup (`.tpbak`) (Dark)** | **Build & TOML (Dark)** |
| ![TinPack Studio Backup Dark](../docs/screenshots/studio/en/dark/studio_backup.png) | ![TinPack Studio Build Dark](../docs/screenshots/studio/en/dark/studio_build.png) |

---

## 2. レイアウトとトップバー

- **トップツールバー**: `New`、`Open`、`Save`、`Save As`、検証エラーを表示するライブ **`Valid` / `Invalid` ホバーピル**、ライブ **`KO / EN`** 切替スイッチ、**`Dark / Light`** クローム切替、およびプライマリの **`Build Setup.exe`** CTA を配置。
- **左サイドバー (`172px`)**: 6 つの編集タブを切り替え。
- **中央エディター**: 整列された 2 カラムコントロールとネイティブ Windows エクスプローラー参照ダイアログ（`rfd`）を備えたスクロール可能フォームパネル。
- **右ライブプレビューペイン (`448px`)**: 実際の `tinpack-ui` Design B レンダラーを安全な `embedded_preview` モードで埋め込み（Studio 内ではウィンドウドラッグ / 終了 / 起動アクションは無効化されます）。

---

## 3. 6 つの編集タブ

| # | タブ | 主な設定項目 |
|---|---|---|
| 1 | **App & Branding** | App ID、名前、SemVer バージョン、発行元、起動 EXE、6 色プリセットアクセントスウォッチ + 16 進ピッカー、マニフェストテーマ、既定ロケール、UI モード（`Floating Pod` / `Classic`）、`always_on_top`、`auto_collapse_on_run`、KO/EN EULA ファイルパス。 |
| 2 | **Files & Components** | インストールスコープモード、既定スコープ、必要ディスク容量（MB）、動的 `[[components]]` リスト（追加 / 削除、ID、KO/EN 名、ソースフォルダーピッカー、必須 / 既定選択フラグ）。 |
| 3 | **Config & DB** | 動的 `[[config_updates]]`（`json`、`yaml`、`toml`、`ini`、`xml`）および `[[db_migrations]]`（`sqlite`、`external`）エントリ。対象パスとソースファイル / フォルダーピッカー付き。 |
| 4 | **Backup (`.tpbak`)** | バックアップ機能の有効 / 無効、アップグレード / アンインストール前自動バックアップ、データベース含有トグル、バックアップ保存先フォルダー、最大スナップショット保持数（`All` または N）、UI 上での保存先 / 保持数変更可否トグル。 |
| 5 | **Auto-Update** | 自動更新タブの有効 / 無効、フィード URL、チャネル、Base64 Ed25519 公開鍵、アップデーターサイドカー同梱トグル、そして選択フォルダーへ `release.key` と `release.pub` を出力し `public_key_ed25519` を自動入力するワンクリック **`Generate Ed25519 Keypair`** ボタン。 |
| 6 | **Build & TOML** | スタブ EXE パス、任意アップデーター EXE パス（`FLAG_HAS_UPDATER`）、出力 `Setup.exe` パス、Zstd 圧縮レベル、任意の Authenticode 署名コマンド、Copy ボタン付きライブ読み取り専用 **`tinpack.toml` プレビュー**（常に `[app]` を先頭にクリーン表示）、バックグラウンドビルド進捗およびログのストリーミング表示。 |

---

## 4. ライブ埋め込み Design B プレビュー

右側のプレビューペインは実際の `crates/ui` レンダラーを分離されたスコープ付き `egui::Visuals` で実行するため、Studio 外枠が Light でも Dark の Design B プレビューを鮮明に描画できます（逆も同様）。

### プレビューモード
- **Fresh**: クリーンな環境への新規インストールをシミュレート（`Install`、`Options`）。
- **Installed**: 既にインストール済みの製品状態をシミュレート（`Manage`、`Options`、およびマニフェスト有効時に `Backup` / `Update` / `Diff` を適応表示）。
- **Orb**: 折りたたまれた **`156×64` Aura Orb** 実行ピルをドットグリッドステージ上に描画。

未設定の機能（`backup` や `update` が無効など）はプレビュー画面からも即座に消え、実行時の適応表示と完全に一致します。

---

## 5. ワンクリック `Setup.exe` ビルド

**`Build Setup.exe`** をクリックすると `mpsc` チャンネル接続のバックグラウンドスレッドで処理が走り、UI の応答性を保ちます。
1. マニフェストを検証し、コンポーネントファイルおよび補助ファイル（`config_updates`、`db_migrations`、ブランディング / EULA）を収集します。
2. オプションで `tinpack-updater.exe` をインストールルートへ同梱し `FLAG_HAS_UPDATER` を設定します。
3. `tar+zstd` ペイロードアーカイブ（`build_payload_archive_with_aux`）を作成し、`tinpack-stub.exe` にパックします（`pack_single_exe`）。
4. 出力 SHA-256 を検証します（`verify_payload_sha256`）。
5. 任意の外部コード署名コマンドを実行します（`run_sign_command`）。
6. ステータス行と完了トーストを **Build & TOML** タブ内に直接ストリーミング表示します。

---

## 6. CLI フラグ

```powershell
tinpack-studio.exe `
  --open .\my-app\tinpack.toml `
  --theme dark `
  --lang en
```

| フラグ | 既定値 | 説明 |
|---|---|---|
| `--open <PATH>` | *(デモマニフェスト)* | 起動時に既存の `tinpack.toml` ファイルを開く |
| `--theme <dark\|light\|system>` | `dark` | 初期の Studio 外枠クロームテーマ |
| `--lang <ko\|en>` | `ko` | 初期の Studio UI ロケール（デモマニフェストの `default_locale` にも反映） |
| `--force-warp` | `false` | ハードウェア GPU の代わりに Microsoft WARP ソフトウェアレンダリングを強制（`TINPACK_FORCE_WARP=1` でも有効） |
| `--smoke-exit-ms <MS>` | *(なし)* | `N` ミリ秒後に正常終了（自動スモークテスト用） |
| `--capture-dir <DIR>` | *(なし)* | 4 枚の可逆 PNG スクリーンショット（`studio_branding.png`、`studio_backup.png`、`studio_update.png`、`studio_build.png`）を `<DIR>` に保存して正常終了 |

### スクリーンショットキャプチャ例
```powershell
tinpack-studio.exe --lang en --theme dark --force-warp --capture-dir .\docs\screenshots\studio\en\dark
tinpack-studio.exe --lang ko --theme light --force-warp --capture-dir .\docs\screenshots\studio\ko\light
```
