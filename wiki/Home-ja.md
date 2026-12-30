<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Home">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-zh-CN">简体中文</a> · <strong>日本語</strong></p>

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/assets/tinpack.svg" width="96" height="96" alt="TinPack sealed box icon" />
</p>

<h1 align="center">TinPack</h1>

<p align="center">
  <strong>ピュア Rust 製ネイティブ Windows 標準インストーラー、タイムマシンバックアップ (<code>.tpbak</code>)、差分自動アップデーター</strong><br />
  単一自己解凍型 <code>Setup.exe</code> · 5 形式の設定ディープマージ · SQLite WAL 対応マイグレーション · フローティング Design B UI · <code>TinPack Studio</code>
</p>

<p align="center">
  <a href="https://github.com/jaon13/tinpack/releases/latest"><img src="https://img.shields.io/github/v/release/jaon13/tinpack?style=flat-square&color=10b981&label=release" alt="Latest Release" /></a>
  <a href="https://crates.io/crates/tinpack"><img src="https://img.shields.io/crates/v/tinpack?style=flat-square&color=0ea5e9&label=tinpack" alt="crates.io tinpack" /></a>
  <a href="https://crates.io/crates/tinpack-studio"><img src="https://img.shields.io/crates/v/tinpack-studio?style=flat-square&color=0ea5e9&label=tinpack-studio" alt="crates.io tinpack-studio" /></a>
  <a href="https://github.com/jaon13/tinpack/blob/main/LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-f59e0b?style=flat-square" alt="License" /></a>
  <a href="https://jaon13.github.io/tinpack/"><img src="https://img.shields.io/badge/site-GitHub%20Pages-6366f1?style=flat-square" alt="Official Site" /></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-0ea5e9?style=flat-square" alt="Built with Rust" />
</p>

<p align="center">
  <a href="https://jaon13.github.io/tinpack/"><strong>公式サイト</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ja"><strong>クイックスタート</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja"><strong>Design B UI</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ja"><strong>差分アップデーター</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja"><strong>TinPack Studio</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ja"><strong>アーキテクチャ</strong></a>
</p>

<p align="center">
  <a href="https://youtu.be/Fm0Mc_HBOAE">
    <img src="https://img.youtube.com/vi/Fm0Mc_HBOAE/maxresdefault.jpg" width="680" alt="Watch TinPack 24s launch demo on YouTube" />
  </a>
  <br />
  <sub>🎬 <strong>24秒ローンチデモ:</strong> <a href="https://youtu.be/Fm0Mc_HBOAE"><strong>English</strong></a> · <a href="https://youtu.be/WAKdZBBhHw4"><strong>한국어</strong></a></sub>
</p>

---

**TinPack** は、[tinbox](https://github.com/jaon13/tinbox) の姉妹ユーティリティとして **ピュア Rust** でゼロから開発されたネイティブ Windows 標準インストーラー、タイムマシンバックアップ / スナップショットバックアップ (`.tpbak`)、および差分自動アップデーターです。

PE オーバーレイコンテナ（`TNPK` フッター、CRC32 + SHA-256）によってアプリケーションを **単一の自己解凍型 `Setup.exe`** にパッケージ化し、ユーザー設定を失うことなく **5 形式の設定ファイル** をディープマージします。さらに、統合 3 タブの **実行前差分プレビュー (Pre-Flight Diff)** を備えた **WAL 安全な SQLite マイグレーション**、改ざん検証付きの **`.tpbak` スナップショット** 保存、そして **外部ランタイム依存ゼロ** のフローティング **Design B (Aura Orb & Spatial Sheet)** ネイティブ `egui`/`eframe` UI を提供します。

---

## インストールマトリクス（`v0.1.0`）

| 方法 | コマンド / ダウンロード | 備考 |
|---|---|---|
| **Windows インストーラー (`Setup.exe`)** | [`tinpack-v0.1.0-x86_64-pc-windows-msvc-setup.exe`](https://github.com/jaon13/tinpack/releases/latest) | TinPack 自己パッケージインストーラー（`+crt-static`）、ユーザー/全体選択、`PATH` + スタートメニュー `TinPack Studio` |
| **WinGet** | `winget install jaon13.TinPack` | PR [#522101](https://github.com/microsoft/winget-pkgs/pull/522101) 提出済み（モデレーター承認待ち） |
| **Cargo (`crates.io`)** | `cargo install tinpack tinpack-stub tinpack-updater tinpack-studio` | CLI・スタブ・アップデーター・Studio をソースからインストール |
| **ポータブル ZIP** | [GitHub Releases](https://github.com/jaon13/tinpack/releases/latest) | 静的 CRT バイナリ 4 種（`+crt-static`）+ ライセンス + `SHA256SUMS` |

> [!TIP]
> リリースバイナリは MSVC CRT を静的リンク（`+crt-static`）しているため、**`VCRUNTIME140.dll` や Visual C++ 再頒布可能パッケージは不要です。**

---

## 機能とステータス一覧

| 領域 | ステータス | 主な特長 |
|---|---|---|
| **M1: 基盤と単一 EXE コンテナ** | 実装済み・テスト済み | `tinpack.toml` スキーマ、`TNPK` 64 バイト PE オーバーレイ、`ActionJournal` アトミックロールバック、サイレント `/S` ランタイム |
| **M2: コアアクション、マージ、DB、バックアップ、差分** | 実装済み・テスト済み | JSON/YAML/TOML/INI/XML ディープマージ、SQLite WAL 対応マイグレーション、`.tpbak` スナップショット、`ChangePreview` 差分、Win32 サービス / ショートカット / レジストリ / Restart Manager |
| **M3: Design B フローティングネイティブ UI (`crates/ui`)** | 実装済み・テスト済み | `420×468` Aura Orb & Spatial Sheet、状態適応型ドック、ネイティブエクスプローラーピッカー、Dark/Light/System テーマ、KO/EN リアルタイム切替、自動 WARP フォールバック |
| **M4: 差分自動アップデーター (`crates/update`, `crates/updater`)** | 実装済み・テスト済み | 自動フルフォールバック付き `bsdiff+zstd` 差分パッチ、Ed25519 署名付き静的フィード (`releases.json` + `.sig`)、`tinpack keygen/release`、`tinpack-updater.exe` |
| **M5: ビジュアルビルダー (`TinPack Studio`, `crates/studio`)** | 実装済み・テスト済み | `tinpack.toml` 用 6 タブビジュアル GUI ビルダー、ライブ埋め込み Design B プレビュー (`Fresh`/`Installed`/`Orb`)、Ed25519 鍵生成、ワンクリック `Setup.exe` ビルド |

---

## クイックコマンド一覧

| 作業 | コマンド |
|---|---|
| スターターマニフェストを初期化 | `tinpack init --dir ./app --name MyProduct` |
| `tinpack.toml` を検証 | `tinpack validate --manifest tinpack.toml` |
| JSON スキーマをエクスポート | `tinpack schema --out tinpack.schema.json` |
| 単一 `Setup.exe` をビルド | `tinpack build --manifest tinpack.toml --stub tinpack-stub.exe --out Setup.exe` |
| パック済み EXE を検査 | `tinpack inspect Setup.exe --json` |
| Design B UI をプレビュー（新規） | `tinpack-stub.exe --ui-demo` |
| Design B UI をプレビュー（導入済み） | `tinpack-stub.exe --ui-demo-installed` |
| サイレント無人インストール | `Setup.exe /S --dir "C:\Apps\MyProduct" --answers answers.toml` |
| 手動スナップショットバックアップ | `Setup.exe --backup --dir "C:\Apps\MyProduct" --backup-tag "golden" --backup-lock` |
| Ed25519 鍵ペアを生成 | `tinpack keygen --out ./keys` |
| 署名付き差分リリースをビルド | `tinpack release --manifest tinpack.toml --stub tinpack-stub.exe --updater tinpack-updater.exe --prev-dir ./v1.0.0 --prev-version 1.0.0 --sign-key ./keys/release.key --out ./feed` |
| 更新確認 / 適用（JSON） | `tinpack-updater.exe check --source https://updates.example.com/app --json` |
| 最新スナップショットへロールバック | `tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json` |
| TinPack Studio を起動 | `tinpack-studio.exe --open tinpack.toml --lang en --theme dark` |

---

## Wiki ページ

1. **[[クイックスタートとパッケージ作成|Quickstart-and-Authoring-ja]]** — ソースからのビルド、`tinpack.toml` リファレンス、パッケージ化、検査、および `--sign-cmd` による Authenticode 署名。
2. **[[Design B フローティング UI|Design-B-Floating-UI-ja]]** — Aura Orb & Spatial Sheet (`420×468`)、スマートモーフィング、状態適応型ドック表示、ネイティブエクスプローラー連携、Dark/Light & KO/EN。
3. **[[設定マージと DB マイグレーション|Config-Merge-and-DB-Migrations-ja]]** — 5 形式ディープマージ、機密キーマスキング、SQLite マイグレーション、統合 3 タブ差分プレビュー。
4. **[[タイムマシンバックアップと復元|Time-Machine-Backup-and-Restore-ja]]** — `.tpbak` アーカイブ構造、SQLite オンラインバックアップ、ゴールデンロック、保持期間整理、エアギャップ環境向けエクスポート / インポート。
5. **[[CLI とサイレント配布|CLI-and-Silent-Deployment-ja]]** — `tinpack` および `tinpack-stub` の完全 CLI リファレンス、MSI 終了コード、JSONL ログ出力。
6. **[[差分自動アップデーター|Delta-Auto-Updater-ja]]** — `tinpack keygen/release`、`releases.json` + Ed25519 `.sig` 検証、`bsdiff+zstd` 差分とフルフォールバック、`tinpack-updater.exe` CLI/JSON 契約。
7. **[[TinPack Studio|TinPack-Studio-ja]]** — ビジュアル GUI ビルダー (`tinpack-studio.exe`)、6 つの編集タブ、ライブ埋め込み Design B プレビュー、Ed25519 鍵生成、ワンクリック `Setup.exe` ビルド、CLI フラグ。
8. **[[アーキテクチャとロードマップ|Architecture-and-Roadmap-ja]]** — 7 クレート構成、PE オーバーレイバイナリ形式、`ActionJournal` ロールバック、Win32 統合、M1–M5 ロードマップ（71/71 テスト通過）。
9. **[[トラブルシューティングと FAQ|Troubleshooting-and-FAQ-ja]]** — Restart Manager ロック、WARP フォールバック、UAC 昇格、ダウングレード保護、スナップショット整合性。
