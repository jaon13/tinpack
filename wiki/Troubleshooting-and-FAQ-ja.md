<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# トラブルシューティングと FAQ

### 1. GPU ドライバーのない VM / ヘッドレス PC で GUI が開かない、またはクラッシュする
TinPack は最初にハードウェア上で `wgpu` を初期化し、失敗した場合は自動的に **Microsoft WARP** ソフトウェアレンダリングへフォールバックします。ソフトウェアレンダリングを明示的に強制することもできます。

```powershell
Setup.exe --force-warp
# or via environment variable:
$env:TINPACK_FORCE_WARP = "1"
.\Setup.exe
```

### 2. 別のプログラムがファイルをロックしているためインストールに失敗する
TinPack は Windows **Restart Manager** を使用してロック中のプロセスを特定します。
- **Design B UI** では、**Lock** 画面にブロック中のアプリケーション一覧と **Close Apps & Continue** アクションが表示されます。
- **サイレント CLI モード** では `--close-apps` を渡してください。

### 3. 終了コード `1638`（「より新しいバージョンがインストール済み」）
TinPack は `existing_receipt.version > package.version` の場合に誤ったダウングレードを防止します。意図的に古いインストーラーパッケージへロールバックする場合は `--allow-downgrade` を渡してください（または **Backup** タブの `.tpbak` タイムマシンバックアップ復元を使用してください）。

### 4. 終了コード `1618`（「別のインストールが進行中」）
`SingleInstanceGuard` が同一の `app.id` に対するアクティブなインストーラーミューテックスを検出しました。他のインストーラー / アップデーターウィンドウが終了するのを待ってから再試行してください。

### 5. ネイティブ Windows エクスプローラーのフォルダーピッカーがインストーラー背後に隠れる
`always_on_top` フローティングモードでは、TinPack は `rfd::FileDialog` 呼び出し前に `with_native_dialog` を呼んで一時的に `HWND_TOPMOST` を解除し、閉じた直後に復元します。`tinpack-ui` の M3 以降のビルドであることを確認してください。

### 6. 整合性不一致により `.tpbak` 復元が拒否される
すべての `.tpbak` アーカイブは、`snapshot.json`、アーカイブ内の全ファイル、および外側のアーカイブ全体の SHA-256 ダイジェストを保存します。転送中にファイルが切り詰められた場合や手動編集された場合、インストール環境を守るため TinPack は復元を拒否します。アーカイブを再エクスポートするか、別のスナップショットを選択してください。

### 7. インストーラーログはどこに保存されますか？
既定では、`default_log_path("tinpack-stub")` を通じてユーザーの一時 / アプリデータログフォルダー配下に構造化 JSONL ログが書き込まれます。`--log C:\path\to\install.jsonl` で明示的にパスを上書きするか、Design B UI の実行中 / エラー画面内の **View Logs** をクリックしてください。

### 8. TinPack は WebView2、.NET、VC++ 再頒布可能パッケージを必要としますか？
いいえ。`tinpack.exe` と `tinpack-stub.exe`（Design B UI を含む）の両方が、バンドル済み SQLite（`rusqlite` の `bundled` フィーチャー）を用いたピュア Rust でコンパイルされています。外部フレームワークは一切不要です。
