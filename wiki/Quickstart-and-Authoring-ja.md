<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-zh-CN">简体中文</a> · <strong>日本語</strong></p>

# クイックスタートとパッケージ作成

このガイドでは、ソースからの TinPack ビルド、`tinpack.toml` マニフェストの作成、そしてスタブ実行ファイルを再コンパイルせずに単一の自己解凍型 `Setup.exe` を生成する手順を説明します。

---

## 1. ソースからのビルド

要件:
- Windows 10/11 (x64)
- Rust stable ツールチェーン (edition `2024`, resolver `3`)

```powershell
cargo build --workspace
cargo test --workspace
```

ビルドすると以下が生成されます:
- `target\debug\tinpack.exe` — CLI パッカー、バリデーター、スキーマ生成器、インスペクター
- `target\debug\tinpack-stub.exe` — 自己解凍型インストーラーおよびスタンドアロン保守ランタイム（Design B UI 埋め込み）

---

## 2. マニフェストの初期化と検証

```powershell
.\target\debug\tinpack.exe init --dir .\my-app --name MyProduct
.\target\debug\tinpack.exe validate --manifest .\my-app\tinpack.toml
.\target\debug\tinpack.exe schema --out .\my-app\tinpack.schema.json
```

---

## 3. 注釈付き `tinpack.toml` リファレンス

TinPack は未設定の UI 機能を自動的に非表示にします。`config_updates` が空の場合は Config 差分タブやマージトグルが表示されず、`db_migrations` が空の場合は DB コントロールが非表示となり、`backup.enabled = false` の場合は Backup タブが消えます。

```toml
[app]
id = "com.example.myproduct"
name = "MyProduct"
version = "1.4.0"
publisher = "Example Corp."

[install]
scope = "selectable"          # "per_user" | "per_machine" | "selectable"
default_scope = "per_user"
launch_exe = "MyProduct.exe"
required_space_mb = 148
license_ko = "assets/EULA.ko.txt"
license_en = "assets/EULA.en.txt"

[ui]
mode = "floating_pod"         # Floating Aura Orb & Spatial Sheet
style = "aura_orb"
always_on_top = true
keep_open_on_input = true
auto_collapse_on_run = true

[branding]
accent_color = "#2563EB"
theme = "system"              # "light" | "dark" | "system"

[i18n]
default_locale = "ko"         # "ko" | "en" (auto-detects Windows locale if unset)

[backup]
enabled = true
auto_before_upgrade = true
auto_before_uninstall = true
max_snapshots = 5
allow_ui_store_dir_edit = true
allow_ui_retention_edit = true
include_db = true

[update]
enabled = true

[[components]]
id = "core"
name_ko = "핵심 프로그램"
name_en = "Core Application"
source = "dist/core"
required = true

[[components]]
id = "agent_service"
name_ko = "백그라운드 서비스"
name_en = "Background Service"
source = "dist/service"
required = false
default_selected = true

[[config_updates]]
id = "app_cfg"
path = "config/appsettings.json"
format = "json"               # "json" | "yaml" | "toml" | "ini" | "xml"
source = "config/defaults.json"

[[db_migrations]]
id = "main_db"
engine = "sqlite"
db_path = "${install_dir}\\data\\app.db"
migrations_dir = "migrations/db"

[[services]]
id = "agent"
name = "MyProductAgent"
binary = "${install_dir}\\agent.exe"
```

---

## 4. `Setup.exe` のビルド、署名、検査

```powershell
# Pack stub + manifest + compressed payload + auxiliary files
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --out .\dist\MyProduct-Setup-1.4.0.exe `
  --level 6

# Inspect footer metadata and payload SHA-256 without executing
.\target\debug\tinpack.exe inspect .\dist\MyProduct-Setup-1.4.0.exe --json
```

### 外部 Authenticode 署名 (`--sign-cmd`)

TinPack はパッケージング直後に外部署名ツール（`signtool.exe` や SignPath CLI など）を呼び出せます。`inspect_container` が PE の Authenticode 証明書テーブルオフセットを考慮するため、ビルド後署名を行っても `TNPK` フッターの整合性検証は維持されます。

```powershell
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --out .\dist\MyProduct-Setup-1.4.0.exe `
  --sign-cmd "signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 {file}"
```

`{file}` は出力 EXE パスに置換されます（省略時は末尾に追加）。コマンドを環境変数に格納し、`manifest.signing.command_env` から参照することも可能です。

---

## 5. ディスクに触れずにパッケージ済み UI をプレビュー

```powershell
# Fresh install screen
.\target\debug\tinpack-stub.exe --ui-demo

# Already-installed screen (Manage / Options / Backup / Update)
.\target\debug\tinpack-stub.exe --ui-demo-installed

# Optional theme/language overrides
.\target\debug\tinpack-stub.exe --ui-demo --lang en --theme dark
```
