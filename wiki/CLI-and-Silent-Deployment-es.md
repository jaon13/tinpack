<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ja">日本語</a></p>

# CLI y despliegue silencioso

TinPack separa la creación de paquetes (`tinpack.exe`) del tiempo de ejecución de instalación y mantenimiento (`tinpack-stub.exe` / `Setup.exe` empaquetado).

---

## 1. CLI del empaquetador (`tinpack.exe`)

| Comando | Descripción |
|---|---|
| `tinpack init --dir <DIR> --name <NAME>` | Genera un manifiesto `tinpack.toml` de partida |
| `tinpack validate --manifest <FILE>` | Analiza y valida reglas del manifiesto, versiones e ID duplicados |
| `tinpack schema [--out <FILE>]` | Imprime o guarda el JSON Schema generado mediante `schemars` |
| `tinpack build --manifest <FILE> --stub <EXE> --out <EXE> [--level 6] [--skip-uninstall-stub] [--sign-cmd <CMD>]` | Empaqueta un instalador de EXE único con firma externa opcional |
| `tinpack inspect <SETUP_EXE> [--json]` | Inspecciona el pie de superposición PE, el resumen del manifiesto y el SHA-256 de la carga útil |

---

## 2. Tiempo de ejecución de instalación y mantenimiento (`Setup.exe` / `tinpack-stub.exe`)

| Opción | Descripción |
|---|---|
| `/S`, `-q`, `--quiet` | Ejecutar en modo silencioso sin interfaz interactiva |
| `--dir <PATH>` | Anular el directorio de instalación |
| `--scope <per_user\|per_machine>` | Anular el ámbito de instalación |
| `--components <a,b,c>` | Lista separada por comas de ID de componentes opcionales |
| `--set <KEY=VAL>` | Anular respuesta del asistente (repetible) |
| `--answers <FILE>` | Cargar respuestas desde archivo `.toml` o `.json` |
| `--dry-run` | Imprimir los pasos de ejecución planeados sin modificar el disco |
| `--diff` | Imprimir el diff unificado `ChangePreview` de archivos/configuración/DB |
| `--modify` | Modificar los componentes instalados sin el control de versión de actualización |
| `--repair` | Verificar archivos instalados frente a los hashes del recibo y reparar discrepancias |
| `--uninstall` | Desinstalar la instalación existente (el stub independiente desinstala por defecto) |
| `--allow-downgrade` | Permitir instalar una versión anterior sobre una versión más reciente |
| `--close-apps` | Cerrar ordenadamente las aplicaciones que bloquean archivos mediante Windows Restart Manager |
| `--backup` | Crear una copia de seguridad instantánea `.tpbak` manual |
| `--backup-dir <PATH>` | Anular el directorio de almacenamiento de instantáneas |
| `--backup-tag <TAG>` | Adjuntar etiqueta a la instantánea manual (por defecto: `manual`) |
| `--backup-lock` | Bloquear la instantánea manual contra la purga por retención |
| `--restore <ID_OR_PATH>` | Restaurar desde un ID de instantánea o ruta a un archivo `.tpbak` |
| `--no-auto-backup` | Omitir la instantánea automática previa a actualización / desinstalación |
| `--log <PATH>` | Ruta personalizada del archivo de registro JSONL |
| `--json-progress` | Emitir eventos estructurados NDJSON de progreso/resultado en stdout |
| `--ui-demo` | Iniciar vista previa de interfaz flotante (instalación limpia, sin escrituras en disco) |
| `--ui-demo-installed` | Iniciar vista previa de interfaz flotante (estado ya instalado) |
| `--theme <dark\|light\|system>` | Anular el tema de la UI en modo demo |
| `--lang <ko\|en>` | Anular el idioma de la UI en modo demo |
| `--force-warp` | Forzar el renderizador por software Microsoft WARP para la UI |
| `--smoke-exit-ms <MS>` | Cerrar automáticamente la UI tras los milisegundos especificados |
| `--capture-dir <DIR>` | Capturar 6 capturas PNG RGB seleccionadas y salir |

---

## 3. Ejemplos de despliegue silencioso

```powershell
# Preview exact changes before deploying to a production PC
.\MyProduct-Setup-1.4.0.exe --diff --dir "C:\Apps\MyProduct"

# Dry-run plan check
.\MyProduct-Setup-1.4.0.exe --dry-run --scope per_machine --dir "C:\Program Files\MyProduct"

# Unattended install with JSON answers and Restart Manager close-apps
.\MyProduct-Setup-1.4.0.exe /S `
  --dir "C:\Program Files\MyProduct" `
  --answers .\deploy-answers.json `
  --close-apps `
  --json-progress `
  --log "C:\Logs\myproduct-install.jsonl"
```

---

## 4. Códigos de salida compatibles con MSI

TinPack sale con códigos estándar de Windows Installer mediante `std::process::exit` para que SCCM, Intune, Ansible y scripts de automatización personalizados manejen los resultados con precisión:

| Código | Constante | Significado |
|---:|---|---|
| `0` | `SUCCESS` | Completado correctamente |
| `1602` | `USER_CANCELLED` | Cancelado por el usuario |
| `1603` | `FATAL_ERROR` | Error fatal (se revirtió el diario cuando fue posible) |
| `1618` | `ANOTHER_INSTALL_IN_PROGRESS` | Mutex de instancia única retenido por otro proceso instalador |
| `1638` | `HIGHER_VERSION_INSTALLED` | Hay una versión más reciente presente (anular con `--allow-downgrade`) |
| `3010` | `SUCCESS_REBOOT_REQUIRED` | Completado correctamente; se requiere reiniciar Windows para finalizar |
