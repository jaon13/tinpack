<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# Design B フローティング UI (`crates/ui`)

TinPack は、**Design B: Aura Orb & Spatial Sheet** レイアウトを採用したピュア Rust の **`egui`/`eframe` 0.31** デスクトップインターフェース (`tinpack-ui`) を搭載しています。外部ランタイムへの依存ゼロ（WebView2 ゼロ、Electron ゼロ、VC++ 再頒布可能パッケージ不要）で、単一の `Setup.exe` バイナリから直接起動します。

---

## 1. スクリーンショットギャラリー

### ダークテーマ（全 7 画面）

| インストール（新規） | フローティング Aura Orb（`156×64`） |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_install.png" width="320" alt="TinPack インストール画面 (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_orb.png" width="180" alt="TinPack フローティング Aura Orb (Dark)" /> |
| **オプション** | **管理（インストール済み）** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_options.png" width="320" alt="TinPack オプション画面 (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_manage.png" width="320" alt="TinPack 管理画面 (Dark)" /> |
| **タイムマシンバックアップ / スナップショットバックアップ (`.tpbak`)** | **アップデート** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_backup.png" width="320" alt="TinPack バックアップ画面 (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_update.png" width="320" alt="TinPack アップデート画面 (Dark)" /> |
| **事前差分プレビュー（Diff）** | |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_diff.png" width="320" alt="TinPack 事前差分プレビューモーダル (Dark)" /> | |

### ライトテーマプレビュー

| インストール（Light） | バックアップ（Light） | 事前差分プレビュー（Light） |
| :---: | :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_install.png" width="260" alt="TinPack インストール画面 (Light)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_backup.png" width="260" alt="TinPack バックアップ画面 (Light)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_diff.png" width="260" alt="TinPack 事前差分プレビューモーダル (Light)" /> |

---

## 2. かんたんステップバイステップガイド

### A. はじめてのインストール
1. **`Setup.exe` を開く**: 対象ドライブの空き容量をリアルタイムに表示する、すっきりした `[Install | Options]` 画面が表示されます。
2. **フォルダーを選ぶ**: **`Change`** をクリックし、Windows 標準のエクスプローラーダイアログからインストール先を選択します（エクスプローラーが背後に隠れないよう、TinPack が自動で手前表示を一時解除します）。
3. **オプションを調整する（任意）**: **`Options`** タブを開き、プリセットの選択や任意コンポーネントのオン / オフを切り替えます。
4. **開始してそのまま作業を続ける**: 利用規約がある場合は同意して **`Install`** をクリックします。ウィンドウは進捗を表示する **`156×64` フローティング Aura Orb** に自動縮小するため、画面の邪魔にならない位置へドラッグして作業を続けられます。クリックすればいつでも元のサイズに展開できます。
5. **起動する**: 完了したら **`Launch`** をクリックしてアプリを開き、インストーラーをきれいに閉じます。

### B. 管理と安全なアップデート（インストール後）
1. **`Setup.exe` をもう一度開く（または Windows の「アプリ」から開く）**: 下部バーが自動で **`[Manage | Options | Backup | Update]`** に切り替わります（`Install` は非表示になります）。
2. **変更内容を先に確認する**: **`Update`** タブの **`View Changes`** をクリックすると、3 タブの差分モーダル（`Summary | Config | DB`）が開きます。ディスクを書き換える前に、ファイル・設定・データベースの変更点をすべて確認できます。
3. **安全にアップデートする**: **`Update`** をクリックします。バックアップが有効な場合、変更を適用する前に TinPack が自動で `.tpbak` のタイムマシンバックアップ / スナップショットバックアップを作成します。

### C. タイムマシンバックアップ / スナップショットバックアップ (.tpbak) と復元
1. **復元ポイントを保存する**: **`Backup`** を開き、短いメモ（例: `before-upgrade`）を入力して **`Save`** をクリックします。
2. **大切なスナップショットを保護する**: 重要な復元ポイントのロックアイコンをオンにすると、自動保持上限（`3 | 5 | 10 | Unlimited`）によって削除されません。
3. **安全に復元する**: **`Restore`** をクリックすると以前のスナップショットへ戻せます。復元を実行する前に現在の状態も自動で保存されるため、復元自体もやり直せます。
4. **別の PC へ移動する**: **`Export`** / **`Import`** を使えば、オフライン環境でも `.tpbak` スナップショットファイルを書き出したり読み込んだりできます。

### D. ウィンドウ操作とライブプレビューのヒント
- **ドラッグハンドル（上部中央のバー）**: シートや折りたたまれた Orb をプライマリモニター上の好きな場所へドラッグできます。
- **`KO / EN`**: ヘッダーから UI 言語をその場で切り替えられます。
- **`Pin`**: フローティングウィンドウを他のアプリの最前面に固定します（解除すると通常のウィンドウとして動作します）。
- **`—`（Orb に最小化）**: いつでもコンパクトな `156×64` Aura Orb に折りたためます。
- **`×`（閉じる）**: インストーラーを安全に終了します。
- **ディスクを変更せずに試す**:
  ```powershell
  tinpack-stub.exe --ui-demo            # 新規インストール画面のプレビュー
  tinpack-stub.exe --ui-demo-installed  # インストール済み画面のプレビュー（Manage / Backup / Update）
  ```

---

## 3. ビジュアルアーキテクチャとスマートモーフィング

- **折りたたみ Aura Orb（`64×64` またはワイドピル `156×64`）**: 長時間の処理中に回転するオービットアーク、進捗率、および Sealed Tin Pack アイコンを表示します。
- **展開時 Spatial Sheet（`420×468` 統一サイズ）**: すべてのタブ **および** モーダル（`Diff`、`Log`、`EULA`）で固定寸法を維持するため、*View Changes* や *Logs* を開いてもウィンドウが跳ねたりリサイズされたりしません。
- **固定ボトムドック**: タブの内容の高さに関わらず、下部のピルトラックナビゲーションバーが一定の Y 位置に固定されます。
- **3 段階の状態駆動モーフィング**: `Interactive`（`Install`、`Options`、`Backup`、`Update`、`Manage`、`Modify`、`Uninstall`）→ `Running`（Orb 折りたたみ、ステップ状態、ログビューアー）→ `Attention`（`Lock`、`Error`、起動して終了または再起動プロンプト付きの `Done`）。

---

## 4. 厳格な状態適応型表示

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

## 5. 一貫したコントロール、テーマ、アクセシビリティ

- **`folder_card`**: `Install Folder`、`Data Folder`、`Backup Folder` で共有する 2 行レイアウトです。1 行目に控えめなラベルと右揃えのアウトラインボタン（`Change`、任意の `Import`）を配置し、2 行目にフルパスホバーツールチップ付きの 1 行省略パスを全幅表示します。
- **`segmented_pill_track`**: `Options` プリセット、`Backup` 保持世代（`3 | 5 | 10 | Unlimited`）、Diff モーダルタブ（`Summary | Config | DB`）、およびボトムドックで共通使用する角丸ピルトラックです。
- **ネイティブ Windows エクスプローラーピッカー (`rfd::FileDialog`)**: `with_native_dialog` がエクスプローラー表示中だけ一時的に `HWND_TOPMOST` を解除し、閉じると元に戻します。
- **ペインター描画のウィンドウコントロール**: カスタム円形ベクターの `×`、`—`、`Pin` ボタンにより、Windows フォント差異による Unicode グリフ欠損を回避します。
- **専門用語ゼロ保証**: `crates/ui/src/i18n.rs` のユニットテストにより、エンドユーザー向け文字列に内部用語（`bsdiff`、`zstd`、`CRC32`、`PE overlay` など）が混入しないことを検証しています。
- **動的システムフォント**: 実行時に `malgun.ttf` / `segoeui.ttf`（およびボールド版）を読み込み、韓国語とラテン文字を鮮明に描画します。
- **Dark / Light / System テーマ**: 明示的な `dark`、`light`、または OS 追従の `system` モードをサポートし、不透明 RGB サーフェスと Win32 の `CreateRoundRectRgn` / `SetWindowRgn` 角丸クリッピングで DX12 の黒角アーティファクトを防止します。
- **ハードウェア GPU + 自動 WARP フォールバック**: 最初にハードウェア GPU 上で `wgpu` を初期化し、必要に応じて Microsoft WARP ソフトウェアレンダリングへフォールバックします（`--force-warp` または `TINPACK_FORCE_WARP=1`）。

---

## 6. 自動ビジュアルキャプチャ (`--capture-dir`)

ドキュメント作成、QA、CI での視覚検証のため、`tinpack-stub.exe` にはフレームバッファスクリーンショットシーケンサーが組み込まれています。

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

各実行では代表的な 6 画面（`ui_install.png`、`ui_options.png`、`ui_manage.png`、`ui_backup.png`、`ui_update.png`、`ui_diff.png`）と、折りたたまれた `156×64` フローティング Aura Orb（`ui_orb.png`）をステージングし、`egui::ViewportCommand::Screenshot` で鮮明な可逆 PNG をキャプチャして正常終了します。
