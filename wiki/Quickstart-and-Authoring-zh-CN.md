<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ja">日本語</a></p>

# 快速开始与打包指南

本指南介绍如何从源码构建 TinPack、编写 `tinpack.toml` 清单文件，并在无需重新编译存根可执行文件（stub）的情况下生成单个自解压 `Setup.exe`。

---

## 1. 从源码构建

环境要求：
- Windows 10/11（x64）
- Rust stable 工具链（edition `2024`、resolver `3`）

```powershell
cargo build --workspace
cargo test --workspace
```

构建将生成：
- `target\debug\tinpack.exe` — CLI 打包器、校验器、Schema 生成器与检查工具
- `target\debug\tinpack-stub.exe` — 自解压安装程序与独立维护运行时（内嵌 Design B 界面）

---

## 2. 初始化与校验清单

```powershell
.\target\debug\tinpack.exe init --dir .\my-app --name MyProduct
.\target\debug\tinpack.exe validate --manifest .\my-app\tinpack.toml
.\target\debug\tinpack.exe schema --out .\my-app\tinpack.schema.json
```

---

## 3. `tinpack.toml` 完整注释参考

TinPack 会自动隐藏未配置的 UI 功能：若 `config_updates` 为空，则不显示“配置（Config）”差异标签页和合并开关；若 `db_migrations` 为空，则隐藏数据库相关控件；若 `backup.enabled = false`，则隐藏备份标签页。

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

## 4. 构建、签名与检查 `Setup.exe`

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

### 外部 Authenticode 签名（`--sign-cmd`）

TinPack 支持在打包完成后立即调用外部签名工具（例如 `signtool.exe` 或 SignPath CLI）。由于 `inspect_container` 会自动跳过 PE Authenticode 证书表偏移，构建后的签名不会破坏 `TNPK` 页脚的完整性校验：

```powershell
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --out .\dist\MyProduct-Setup-1.4.0.exe `
  --sign-cmd "signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 {file}"
```

`{file}` 会被替换为输出的 EXE 路径（若未提供该占位符，则自动追加到命令末尾）。你也可以将签名命令保存在环境变量中，并通过 `manifest.signing.command_env` 引用。

---

## 5. 在不写入磁盘的情况下预览打包界面

```powershell
# Fresh install screen
.\target\debug\tinpack-stub.exe --ui-demo

# Already-installed screen (Manage / Options / Backup / Update)
.\target\debug\tinpack-stub.exe --ui-demo-installed

# Optional theme/language overrides
.\target\debug\tinpack-stub.exe --ui-demo --lang en --theme dark
```
