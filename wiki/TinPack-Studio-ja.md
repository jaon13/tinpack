<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# TinPack Studio

**TinPack Studio**（`tinpack-studio.exe`、`crates/studio`）は、`tinpack.toml` の作成、埋め込み **フローティング UI (Aura Orb & Spatial Sheet)** ステージ上でのライブプレビュー、Ed25519 リリース署名鍵ペアの生成、そしてワンクリックでの単一自己解凍型 `Setup.exe` ビルドを行うピュア Rust 製ビジュアル GUI ビルダーです。

Sealed Tin Pack アプリアイコンを備えたリサイズ可能な `1220×760` デスクトップウィンドウ（最小 `1040×660`）として動作し、ハードウェア `wgpu` レンダリングと自動 **Microsoft WARP** ソフトウェアフォールバックに対応します。

---

## 1. ビジュアルマニュアル（画面ガイド）

オレンジ色の番号に沿って設定するだけで、数分で最初の `Setup.exe` を作成できます。

### A. アプリとブランディング（`App & Branding` タブ）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_branding_manual.png" width="880" alt="TinPack Studio App & Branding annotated manual" />
</p>

- **① ファイルツールバー（`New / Open / Save / Save As`）**: マニフェストを新規作成したり、既存の `tinpack.toml` を開いたり、変更を保存したりできます。
- **② 6 つの編集タブサイドバー**: `App & Branding` → `Files & Components` → `Config & DB` → `Backup (.tpbak)` → `Auto-Update` → `Build & TOML` の順に上から下へ進めます。
- **③ アプリケーション識別情報**: 一意の **App ID**（`com.example.myapp` のような逆ドメイン形式）、**Name**、**Version**（SemVer）、**Publisher**、**Launch EXE** を入力します。
- **④ 外観と動作**: アクセントカラーのスウォッチ（または 16 進コード）、既定の **Theme**（`system` / `dark` / `light`）、**Default Locale**（`ko` / `en`）、**UI Mode**（`Floating Pod` / `Classic`）、および **Always on top** や **Auto-collapse on run** などのトグルを設定します。
- **⑤ ライブ フローティング UI プレビュー**: ビルドしなくても、編集内容がリアルタイムで反映されます。上部の切替で **`Fresh`**、**`Installed`**、**`Orb`** モードを確認できます。
- **⑥ ステータス・言語・テーマ・ビルド**: 緑色の **`• Valid`** バッジを確認（ホバーで検証エラーの詳細を表示）し、**`KO / EN`** や **`Dark / Light`** の Studio 外観を切り替えたり、そのまま **`Build Setup.exe`** へ進んだりできます。

---

### B. タイムマシンバックアップ / スナップショットバックアップ (.tpbak)（`Backup (.tpbak)` タブ）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_backup_manual.png" width="880" alt="TinPack Studio Backup annotated manual" />
</p>

- **① バックアップの有効化と自動トリガー**: **`.tpbak` バックアップ**のオン / オフを切り替えます。有効にすると、**アップグレード前**や**アンインストール前**の自動スナップショット保存、および**データベースファイルを含めるか**を選択できます。
- **② 保存フォルダーと保持上限**: 既定のバックアップ保存フォルダーテンプレート（例: `${scope_program_data}\${app_id}\backups`）と、保持するスナップショット数（`3` / `5` / `10` / `All`）を指定します。
- **③ エンドユーザー UI 権限**: インストーラー画面上でエンドユーザーが保存フォルダーや保持数を変更できるようにするか決めます。
- **④ ライブ `Installed → Backup` プレビュー**: ユーザーが名前付き復元ポイントの保存、重要スナップショットのロック、差分比較、復元、`.tpbak` ファイルのオフラインエクスポート / インポートをどのように操作するか確認できます。

---

### C. 署名付き差分自動更新（`Auto-Update` タブ）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_update_manual.png" width="880" alt="TinPack Studio Auto-Update annotated manual" />
</p>

- **① フィード URL とチャネル**: **Update** タブを有効にし、静的リリースフィード URL（`HTTPS`、`\\UNC`、`file://`、またはローカルフォルダー）を入力して、`stable` などのリリースチャネルを選択します。
- **② Ed25519 署名鍵とサイドカー同梱**: Base64 公開鍵を貼り付けるか、**`Generate Ed25519 Keypair`** をクリックして選択フォルダーに `release.key` / `release.pub` を生成し公開鍵を自動入力します。`tinpack-updater.exe` を同梱するには **Bundle updater sidecar** をチェックしたままにします。
- **③ インストール済みサブ画面切替**: **`Manage`**、**`Options`**、**`Backup`**、**`Update`**、**`Diff`** を切り替え、既存ユーザーに表示される全画面を確認できます。
- **④ ライブ `Installed → Update` プレビュー**: 更新カード、**`View Changes`** ボタン、更新前の自動バックアップスイッチ、オフラインローカルインストーラー確認リンクを確かめます。

---

### D. パッケージ化とワンクリックビルド（`Build & TOML` タブ）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_build_manual.png" width="880" alt="TinPack Studio Build & TOML annotated manual" />
</p>

- **① パッケージ設定**: **`Stub EXE`**（`tinpack-stub.exe`）、任意の **`Updater EXE`**（`tinpack-updater.exe`）、出力先 **`Setup.exe`** のパスを指定します。**Zstd 圧縮レベル**の調整や、任意の外部 Authenticode 署名コマンドの追加も行えます。
- **② ライブ `tinpack.toml` プレビューとコピー**: パックされる実際のマニフェストを確認し、**`Copy`** をクリックして共有や Git コミットに利用できます。
- **③ ビルドログ**: バックグラウンドのビルド工程、SHA-256 検証、完了 / エラーメッセージをリアルタイムに表示します。
- **④ フローティング `Orb` プレビュー**: **`Orb`** に切り替えて、インストールや更新中に表示される折りたたみ時の **`156×64`** 進捗ピルを確認します。
- **⑤ ワンクリック `Build Setup.exe`**: クリックすると検証・パック・確認を実行し、単一の自己解凍型 `Setup.exe` を生成します。

---

## 2. レイアウトとトップバー

- **トップツールバー**: `New`、`Open`、`Save`、`Save As`、検証エラーを表示するライブ **`Valid` / `Invalid` ホバーピル**、ライブ **`KO / EN`** 切替スイッチ、**`Dark / Light`** クローム切替、およびプライマリの **`Build Setup.exe`** CTA を配置。
- **左サイドバー (`172px`)**: 6 つの編集タブを切り替え。
- **中央エディター**: 整列された 2 カラムコントロールとネイティブ Windows エクスプローラー参照ダイアログ（`rfd`）を備えたスクロール可能フォームパネル。
- **右ライブプレビューペイン (`448px`)**: 実際の `tinpack-ui` フローティング UI レンダラーを安全な `embedded_preview` モードで埋め込み（Studio 内ではウィンドウドラッグ / 終了 / 起動アクションは無効化されます）。

---

## 3. 6 つの編集タブ

| # | タブ | 主な設定項目 |
|---|---|---|
| 1 | **App & Branding** | App ID、名前、SemVer バージョン、発行元、起動 EXE、6 色プリセットアクセントスウォッチ + 16 進ピッカー、マニフェストテーマ、既定ロケール、UI モード（`Floating Pod` / `Classic`）、`always_on_top`、`auto_collapse_on_run`、KO/EN EULA ファイルパス。 |
| 2 | **Files & Components** | インストールスコープモード、既定スコープ、必要ディスク容量（MB）、動的 `[[components]]` リスト（追加 / 削除、ID、KO/EN 名、ソースフォルダーピッカー、必須 / 既定選択フラグ）。 |
| 3 | **Config & DB** | 動的 `[[config_updates]]`（`json`、`yaml`、`toml`、`ini`、`xml`）および `[[db_migrations]]`（`sqlite`、`external`）エントリ。対象パスとソースファイル / フォルダーピッカー付き。 |
| 4 | **Backup (`.tpbak`)** | タイムマシンバックアップ / スナップショットバックアップ (.tpbak) の有効 / 無効、アップグレード / アンインストール前自動バックアップ、データベース含有トグル、バックアップ保存先フォルダー、最大スナップショット保持数（`All` または N）、UI 上での保存先 / 保持数変更可否トグル。 |
| 5 | **Auto-Update** | 自動更新タブの有効 / 無効、フィード URL、チャネル、Base64 Ed25519 公開鍵、アップデーターサイドカー同梱トグル、そして選択フォルダーへ `release.key` と `release.pub` を出力し `public_key_ed25519` を自動入力するワンクリック **`Generate Ed25519 Keypair`** ボタン。 |
| 6 | **Build & TOML** | スタブ EXE パス、任意アップデーター EXE パス（`FLAG_HAS_UPDATER`）、出力 `Setup.exe` パス、Zstd 圧縮レベル、任意の Authenticode 署名コマンド、Copy ボタン付きライブ読み取り専用 **`tinpack.toml` プレビュー**（常に `[app]` を先頭にクリーン表示）、バックグラウンドビルド進捗およびログのストリーミング表示。 |

---

## 4. ライブ埋め込み フローティング UI プレビュー

右側のプレビューペインは実際の `crates/ui` レンダラーを分離されたスコープ付き `egui::Visuals` で実行するため、Studio 外枠が Light でも Dark の フローティング UI プレビューを鮮明に描画できます（逆も同様）。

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
