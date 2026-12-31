<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-ja">日本語</a></p>

# Inicio rápido y empaquetado

Esta guía explica cómo compilar TinPack desde el código fuente, redactar un manifiesto `tinpack.toml` y generar un único `Setup.exe` autoextraíble sin recompilar el ejecutable *stub*.

---

## 1. Compilar desde el código fuente

Requisitos:
- Windows 10/11 (x64)
- Cadena de herramientas estable de Rust (edición `2024`, resolvedor `3`)

```powershell
cargo build --workspace
cargo test --workspace
```

La compilación genera:
- `target\debug\tinpack.exe` — Empaquetador CLI, validador, generador de esquema e inspector
- `target\debug\tinpack-stub.exe` — Instalador autoextraíble y tiempo de ejecución de mantenimiento independiente (con interfaz flotante integrada)

---

## 2. Inicializar y validar un manifiesto

```powershell
.\target\debug\tinpack.exe init --dir .\my-app --name MyProduct
.\target\debug\tinpack.exe validate --manifest .\my-app\tinpack.toml
.\target\debug\tinpack.exe schema --out .\my-app\tinpack.schema.json
```

---

## 3. Referencia comentada de `tinpack.toml`

TinPack oculta automáticamente las funciones de interfaz no configuradas. Si `config_updates` está vacío, la pestaña de diferencias de configuración y el selector de fusión nunca aparecen; si `db_migrations` está vacío, los controles de DB permanecen ocultos; si `backup.enabled = false`, las pestañas de copia de seguridad desaparecen.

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

## 4. Compilar, firmar e inspeccionar `Setup.exe`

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

### Firma Authenticode externa (`--sign-cmd`)

TinPack admite invocar una herramienta de firma externa (como `signtool.exe` o la CLI de SignPath) justo después del empaquetado. Como `inspect_container` tiene en cuenta el desplazamiento de la tabla de certificados Authenticode PE, la firma posterior a la compilación conserva la verificación de integridad del pie `TNPK`:

```powershell
.\target\debug\tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\debug\tinpack-stub.exe `
  --out .\dist\MyProduct-Setup-1.4.0.exe `
  --sign-cmd "signtool sign /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 {file}"
```

`{file}` se sustituye por la ruta del EXE de salida (o se añade al final si se omite). También puede almacenar el comando en una variable de entorno referenciada por `manifest.signing.command_env`.

---

## 5. Previsualizar la interfaz empaquetada sin modificar el disco

```powershell
# Fresh install screen
.\target\debug\tinpack-stub.exe --ui-demo

# Already-installed screen (Manage / Options / Backup / Update)
.\target\debug\tinpack-stub.exe --ui-demo-installed

# Optional theme/language overrides
.\target\debug\tinpack-stub.exe --ui-demo --lang en --theme dark
```
