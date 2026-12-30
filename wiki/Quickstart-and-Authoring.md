<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ja">日本語</a></p>

# Quickstart and Authoring

This guide walks through building TinPack from source, authoring a `tinpack.toml` manifest, and producing a single self-extracting `Setup.exe` without recompiling the stub executable.

---

## 1. Build from Source

Requirements:
- Windows 10/11 (x64)
- Rust stable toolchain (edition `2024`, resolver `3`)

```powershell
cargo build --workspace
cargo test --workspace
```

The build produces:
- `target\debug\tinpack.exe` — CLI packer, validator, schema generator, and inspector
- `target\debug\tinpack-stub.exe` — Self-extracting installer and standalone maintenance runtime (with embedded Design B UI)

---

## 2. Initialize & Validate a Manifest

```powershell
.\target\debug\tinpack.exe init --dir .\my-app --name MyProduct
.\target\debug\tinpack.exe validate --manifest .\my-app\tinpack.toml
.\target\debug\tinpack.exe schema --out .\my-app\tinpack.schema.json
```

---

## 3. Annotated `tinpack.toml` Reference

TinPack hides unconfigured UI features automatically. If `config_updates` is empty, the Config diff tab and merge toggle never appear; if `db_migrations` is empty, DB controls stay hidden; if `backup.enabled = false`, Backup tabs disappear.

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

## 4. Build, Sign & Inspect `Setup.exe`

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

### External Authenticode Signing (`--sign-cmd`)

TinPack supports invoking an external signing tool (such as `signtool.exe` or SignPath CLI) right after packing. Because `inspect_container` accounts for the PE Authenticode certificate table offset, post-build signing preserves the `TNPK` footer integrity check:

```powershell
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --out .\dist\MyProduct-Setup-1.4.0.exe `
  --sign-cmd "signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 {file}"
```

`{file}` is replaced with the output EXE path (or appended if omitted). You can also store the command in an environment variable referenced by `manifest.signing.command_env`.

---

## 5. Preview the Packaged UI Without Touching Disk

```powershell
# Fresh install screen
.\target\debug\tinpack-stub.exe --ui-demo

# Already-installed screen (Manage / Options / Backup / Update)
.\target\debug\tinpack-stub.exe --ui-demo-installed

# Optional theme/language overrides
.\target\debug\tinpack-stub.exe --ui-demo --lang en --theme dark
```
