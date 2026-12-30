<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# アーキテクチャとロードマップ

TinPack はモジュール化された Rust ワークスペース（`edition = "2024"`, `resolver = "3"`, `license = "MIT OR Apache-2.0"`）として構成されています。

---

## 1. ワークスペースクレート

| クレート | パス | 責務 |
|---|---|---|
| `tinpack-core` | `crates/core` | コンテナ PE オーバーレイ（`TNPK`）、マニフェスト解析 / スキーマ、`InstallReceipt`、`tar+zstd` アーカイブ、`ActionJournal` ロールバック、5 形式設定ディープマージ、SQLite / 外部 DB マイグレーション、`.tpbak` バックアップエンジン、`ChangePreview` 差分、Win32 統合、JSONL ロガー |
| `tinpack-packer` | `crates/packer` | `tinpack.exe` CLI（`init`、`validate`、`schema`、`--updater` 付き `build`、`keygen`、`release`、`inspect`、`--sign-cmd`） |
| `tinpack-ui` | `crates/ui` | ピュア Rust `egui`/`eframe` 0.31 Design B フローティング UI（Aura Orb & Spatial Sheet、モーダル、ネイティブ `rfd` エクスプローラーダイアログ、`i18n`、`theme`、`capture`、埋め込みプレビュー対応） |
| `tinpack-stub` | `crates/stub` | `tinpack-stub.exe` 自己解凍型インストーラーおよびスタンドアロン保守ランタイム（GUI + サイレント CLI） |
| `tinpack-update` | `crates/update` | Ed25519 署名 / 検証、`releases.json` + `.sig` 静的フィードトランスポート（`https`、`\\UNC`、`file://`、ローカル）、自動フルフォールバック付き `bsdiff+zstd` 差分エンジン、更新コーディネーター（`check`、`diff`、`stage`、`apply`、`rollback_last`） |
| `tinpack-updater` | `crates/updater` | `tinpack-updater.exe` 言語非依存 CLI/JSON サイドカーアップデーターおよび `.tpbak` バックアップ管理ユーティリティ |
| `tinpack-studio` | `crates/studio` | `tinpack-studio.exe` `tinpack.toml` 作成用ビジュアル GUI ビルダー、ライブ埋め込み Design B プレビュー、Ed25519 鍵生成、ワンクリック `Setup.exe` パッキング |

---

## 2. 単一 EXE PE オーバーレイコンテナ (`container.rs`)

顧客ビルドのたびに Rust を再コンパイルするのではなく、`tinpack build` は事前ビルド済みの `tinpack-stub.exe` の末尾へ圧縮ペイロードバイト列を直接追記し、その直後に固定 **64 バイトの `TNPK` フッター** を配置します。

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

- **CRC32 & SHA-256 検証**: 改ざんされたヘッダーや変更されたペイロードは即座に拒否されます。
- **Authenticode 対応検査**: `inspect_container` は PE Data Directory の証明書テーブルエントリを読み取るため、ビルド後の `signtool.exe` 署名によってフッター検出が壊れることはありません。

---

## 3. アトミックロールバック (`ActionJournal`)

すべての変更ステップは `Action` トレイトを実装し、取り消しメタデータを `ActionJournal` へ追記します。途中でいずれかのステップが失敗した場合（ファイルコピーエラー、ロックされた DLL、SQLite マイグレーション失敗、設定マージ失敗）、TinPack は実行済みステップを逆順に巻き戻します。
- 新規作成されたファイルおよびディレクトリを削除。
- 上書きされたバイナリおよびマージ済み設定ファイルを一時バックアップから復元。
- 実行中に作成されたレジストリ値、環境変数、ショートカット、フックを元に戻す。

---

## 4. Win32 ネイティブ統合 (`win32.rs`)

すべての `unsafe` ブロックは厳格な `#![deny(clippy::undocumented_unsafe_blocks)]` と `// SAFETY:` ドキュメントの下で `crates/core/src/win32.rs` 内に隔離されています。
- `SingleInstanceGuard` ミューテックス（`1618` 保護）
- Windows Restart Manager（`find_locking_processes`、`--close-apps` による正常終了）
- レジストリ（`REG_SZ`、`REG_DWORD`、`REG_MULTI_SZ`、ツリークリーンアップ）と環境変数
- `.lnk` ショートカットの作成・削除
- UAC 昇格（`ShellExecuteW` `runas` ハンドオフ）
- 自己削除ヘルパー（`--self-delete --wait-pid`）
- 論理ドライブ空き容量確認、UI ロケール検出、`SetWindowRgn` 角丸クリッピング、作業領域センタリング、`HWND_TOPMOST` 切替

---

## 5. ガバナンスとセキュリティ

ワークスペースリントにより厳格な本番安全性を強制しています:
- `unwrap_used = "deny"`, `panic = "deny"`, `todo = "deny"`, `unimplemented = "deny"`, `dbg_macro = "deny"`
- `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks = "deny"`, `missing_safety_doc = "deny"`
- 寛容なライセンスのみ（`MIT`, `Apache-2.0`, `BSD`, `BSL-1.0`, `OFL-1.1`, `Ubuntu-font-1.0` など）を許可する `cargo-deny` ライセンスポリシー

---

## 6. マイルストーンロードマップ

**7 クレートワークスペース** において全 5 マイルストーン（**M1–M5**）が **完了** しています（**70/70 テスト** 通過）。

- **M1 (完了)**: ワークスペース基盤、`tinpack.toml`、`TNPK` 単一 EXE オーバーレイ、`ActionJournal`、サイレント CLI ライフサイクル（`e2e_m1`）。
- **M2 (完了)**: 5 形式設定ディープマージ、SQLite WAL 対応マイグレーション、`.tpbak` バックアップ / 復元、`ChangePreview` 差分、Win32 サービス / レジストリ / ショートカット / フック / Restart Manager（`e2e_m2`）。
- **M3 (完了)**: Design B ピュア Rust `egui`/`eframe` UI（`Aura Orb` + `420×468` `Spatial Sheet`）、状態適応型ドック、ネイティブエクスプローラーピッカー、Dark/Light/System テーマ、KO/EN 切替、WARP フォールバック、自動 PNG キャプチャ。
- **M4 (完了)**: `crates/update`（自動フルフォールバック付き `bsdiff+zstd` 差分パッチ + Ed25519 署名付き静的フィード）+ `crates/updater`（`tinpack-updater.exe`）+ `tinpack keygen/release`（`e2e_m4`）。
- **M5 (完了)**: `crates/studio`（6 つの編集タブ、ライブ埋め込み Design B プレビュー、Ed25519 鍵生成、ワンクリック `Setup.exe` パッキングを備えた `TinPack Studio` ビジュアル GUI ビルダー）。
