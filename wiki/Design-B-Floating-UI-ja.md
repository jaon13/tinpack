<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# Design B フローティング UI (`crates/ui`)

TinPack は、**Design B: Aura Orb & Spatial Sheet** レイアウトを採用したピュア Rust の **`egui`/`eframe` 0.31** デスクトップインターフェース (`tinpack-ui`) を搭載しています。重量級のブラウザーランタイム（WebView2 ゼロ、Electron ゼロ）を不要とし、単一の `Setup.exe` バイナリから直接起動します。

---

## 1. ビジュアルアーキテクチャ

- **折りたたみ Aura Orb（`64×64` またはワイドピル `156×64`）**: 長時間の処理中に画面上へ控えめにフロート表示し、回転するオービットアーク、進捗率、および Sealed Tin Pack アイコンを示します。クリックでシートを展開でき、ドラッグでプライマリモニターの作業領域内の任意の位置へ移動できます。
- **展開時 Spatial Sheet（`420×468` 統一サイズ）**: すべてのタブ **および** モーダル（`Diff`、`Log`、`EULA`）で `420×468` の固定寸法を維持するため、*変更内容の確認* や *ログ* を開いてもウィンドウが跳ねたりリサイズされたりしません。
- **固定ボトムドック**: タブの内容の高さに関わらず、下部のピルトラックナビゲーションバーが一定の Y 位置に固定されます。
- **3 段階の状態駆動スマートモーフィング**:
  1. `Interactive` (`Install`, `Options`, `Backup`, `Update`, `Maintenance`, `Modify`, `Uninstall`)
  2. `Running`（進捗アーク、ステップ状態、オーブへの最小化、ログビューアー）
  3. `Attention`（`Lock`、`Error`、起動して終了または再起動プロンプト付きの `Done`）

---

## 2. 厳格な状態適応型表示

TinPack はエンドユーザーの画面に不要なコントロールを表示しません。

| インストール状態 | 表示されるボトムドックタブ | 自動バックアップトグル |
|---|---|---|
| **新規インストール** (`existing_receipt == None`) | `[Install \| Options]` | 非表示 |
| **インストール済み** (`existing_receipt.is_some()`) | `[Manage \| Options \| Backup? \| Update?]` | `backup.enabled = true` のとき表示 |

マニフェストレベルでの自動適応:
- `config_updates` が空 → 設定マージトグルおよび Diff の `Config` タブを非表示
- `db_migrations` が空 → DB マイグレーショントグルおよび Diff の `DB` タブを非表示
- `services` が空 → ポート設定行を非表示
- `license_ko` & `license_en` が空 → EULA チェックボックスおよびモーダルを非表示
- `backup.enabled = false` → `Backup` タブおよび関連トグルを非表示
- `update.enabled = false` → `Update` タブを非表示

---

## 3. 一貫したコントロールとネイティブエクスプローラーピッカー

- **`folder_card`**: `Install Folder`、`Data Folder`、`Backup Folder` で共有する 2 行レイアウトです。1 行目に控えめなラベルと右揃えのアウトライン `compact_pill_button` アクション（`Change`、任意の `Import`）を配置し、2 行目にフルパスツールチップ付きの 1 行省略パスを全幅表示することで、長いディレクトリパスでも重なりを防ぎます。
- **`segmented_pill_track`**: `Options` プリセット（`Standard | With Service | Minimal`）、`Backup` 保持世代（`3 | 5 | 10 | Unlimited`）、Diff モーダルタブ（`Summary | Config | DB`）、およびボトムドックで共通使用する角丸ピルトラックです。
- **ネイティブ Windows エクスプローラーピッカー (`rfd::FileDialog`)**: `Change` をクリックすると OS ネイティブのフォルダーダイアログが直接開きます。`with_native_dialog` がエクスプローラー表示中だけ一時的に `HWND_TOPMOST` を解除し、閉じると元に戻すため、ダイアログがフローティングウィンドウの背後に隠れません。
- **ペインター描画のウィンドウコントロール**: カスタム円形ベクターの `×`、`—`、`Pin` ボタンにより、Windows フォント差異による Unicode グリフ欠損（豆腐化）を回避します。

---

## 4. 専門用語ゼロ保証、テーマ、言語

- **バイリンガルリアルタイム切替 (`KO / EN`)**: 起動時に Windows の UI ロケールを自動検出し、ヘッダーから即座に切り替えられます。
- **技術用語ゼロテスト**: `crates/ui/src/i18n.rs` のユニットテストにより、エンドユーザー向け文字列に内部用語（`bsdiff`、`zstd`、`CRC32`、`PE overlay` など）が混入しないことを検証しています。
- **動的システムフォント**: 実行時に `malgun.ttf` / `segoeui.ttf`（およびボールド版）を動的に読み込み、韓国語とラテン文字を鮮明に描画します。
- **Dark / Light / System テーマ**: 明示的な `dark`、`light`、または OS 追従の `system` モードをサポートし、不透明 RGB サーフェスと Win32 の `CreateRoundRectRgn` / `SetWindowRgn` 角丸クリッピングで DX12 の黒角アーティファクトを防止します。
- **ハードウェア GPU + 自動 WARP フォールバック**: 最初にハードウェア GPU 上で `wgpu` を初期化し、ドライバー初期化に失敗した場合は Microsoft WARP ソフトウェアレンダリングへ自動リトライします（`--force-warp` または `TINPACK_FORCE_WARP=1` で明示指定可能）。

---

## 5. 自動ビジュアルキャプチャ (`--capture-dir`)

ドキュメント作成、QA、CI での視覚検証のため、`tinpack-stub.exe` にはフレームバッファスクリーンショットシーケンサーが組み込まれています。

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

各実行では代表的な 6 画面（`ui_install.png`、`ui_options.png`、`ui_manage.png`、`ui_backup.png`、`ui_update.png`、`ui_diff.png`）と、折りたたまれた `156×64` フローティング Aura Orb（`ui_orb.png`）をステージングし、`egui::ViewportCommand::Screenshot` で鮮明な可逆 PNG をキャプチャして正常終了します。
