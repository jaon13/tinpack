<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ja">日本語</a></p>

# Actualizador automático delta

TinPack ofrece un flujo completo de actualización automática delta `bsdiff+zstd`, verificado con Ed25519 y basado en fuentes estáticas en `crates/update` (`tinpack-update`), expuesto a través de **`tinpack.exe` (`keygen`, `release`, `build --updater`)** y del tiempo de ejecución auxiliar independiente **`tinpack-updater.exe`** con CLI/JSON.

No requiere un servidor dinámico de actualizaciones ni base de datos: aloje los archivos estáticos en almacenamiento de objetos HTTPS, un recurso compartido de red `\\UNC` de Windows, `file://` o un directorio local.

---

## 1. Claves de firma de versiones (`tinpack keygen`)

Genere un par de claves Ed25519 con el generador criptográfico de números aleatorios del sistema operativo:

```powershell
tinpack.exe keygen --out .\keys
```

Esto crea dos archivos de clave codificados en Base64:
- `keys\release.key` — **clave secreta** Ed25519 de 32 bytes (guárdela sin conexión / en secretos de CI; nunca la incluya en los instaladores).
- `keys\release.pub` — **clave pública** Ed25519 de 32 bytes (incorpórela en `tinpack.toml` bajo `[update].public_key_ed25519`).

La CLI también imprime una línea lista para pegar: `public_key_ed25519 = "..."`.

---

## 2. Publicación de versiones firmadas (`tinpack release`)

Compile un paquete de versión estática firmado en un solo comando:

```powershell
tinpack.exe release `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --prev-dir .\releases\v1.0.0 `
  --prev-version 1.0.0 `
  --sign-key .\keys\release.key `
  --out .\feed `
  --channel stable `
  --notes-ko "안정성 개선 및 델타 업데이트 지원" `
  --notes-en "Stability improvements and delta update support" `
  --level 6
```

### Opciones principales
| Opción | Descripción |
|---|---|
| `--manifest <TOML>` | Ruta a `tinpack.toml` (por defecto `tinpack.toml`) |
| `--stub <EXE>` | Tiempo de ejecución `tinpack-stub.exe` precompilado |
| `--updater <EXE>` | `tinpack-updater.exe` opcional empaquetado como `tinpack-updater.exe` con `FLAG_HAS_UPDATER` |
| `--prev-dir <DIR>` / `--prev-version <VER>` | Par opcional; genera un parche delta `bsdiff+zstd` a partir de esa versión anterior |
| `--sign-key <KEY>` | Ruta a `release.key` para la firma Ed25519 separada |
| `--out <DIR>` | Directorio de salida de la fuente estática |
| `--channel <NAME>` | Canal de publicación (por defecto: `stable`) |
| `--notes-ko` / `--notes-en` | Notas de la versión localizadas almacenadas dentro de `releases.json` |
| `--level <N>` | Nivel de compresión Zstd (por defecto: `6`) |
| `--sign-cmd <CMD>` | Plantilla opcional de comando externo de firma Authenticode |

### Estructura generada de la fuente estática
```text
feed/
├── Setup-1.1.0.exe                         # Single self-extracting installer
├── releases.json                           # Schema v1 static feed metadata
├── releases.json.sig                       # Detached Base64 Ed25519 signature
└── 1.1.0/
    ├── MyProduct-1.1.0-full.tar.zst        # Full fallback archive
    └── delta-1.0.0-to-1.1.0.tar.zst        # Optional bsdiff+zstd delta archive
```

---

## 3. Esquema de la fuente y verificación de firma Ed25519

`releases.json` (`schema_version = 1`) declara los metadatos de la versión, las notas de la versión, el descriptor del archivo completo y descriptores delta opcionales por versión:

```json
{
  "schema_version": 1,
  "app_id": "com.example.myproduct",
  "channel": "stable",
  "latest_version": "1.1.0",
  "published_at_utc": "2027-01-10T06:00:00Z",
  "min_supported_version": "1.0.0",
  "notes_ko": "안정성 개선 및 델타 업데이트 지원",
  "notes_en": "Stability improvements and delta update support",
  "full": {
    "url": "1.1.0/MyProduct-1.1.0-full.tar.zst",
    "sha256": "...",
    "size": 48234496
  },
  "deltas": [
    {
      "from_version": "1.0.0",
      "algo": "bsdiff+zstd",
      "url": "1.1.0/delta-1.0.0-to-1.1.0.tar.zst",
      "sha256": "...",
      "size": 1945600
    }
  ]
}
```

> **Invariante de seguridad:** `fetch_verified_feed` verifica la firma Ed25519 separada en Base64 (`releases.json.sig`) **antes** de analizar `releases.json`. Cualquier JSON manipulado, clave de firma incorrecta o archivo `.sig` ausente se rechaza de inmediato con `SignatureInvalid`.

---

## 4. Delta `bsdiff+zstd` y respaldo automático al paquete completo

Cada archivo delta contiene un `delta-manifest.json` que registra las operaciones por archivo: `added`, `patched`, `deleted` y `unchanged`.

Al preparar una actualización (`stage_update`):
1. TinPack consulta `feed.find_delta_for(current_version)` para localizar un artefacto `bsdiff+zstd` coincidente.
2. Para cada entrada `patched`, TinPack verifica el SHA-256 del archivo base instalado frente a `old_sha256`, aplica `bsdiff::patch` y verifica el resultado frente a `new_sha256`.
3. Los intentos de recorrido de rutas (*path traversal*, por ejemplo `../escape.txt`) se rechazan con `UnsafePath`.
4. Si no existe ningún delta para la versión instalada, o si algún archivo base instalado falla la verificación SHA-256 (`BaseHashMismatch`), TinPack **recurre automáticamente a descargar y extraer el archivo completo firmado** (`fell_back_to_full: true`).
5. Los archivos internos protegidos (como `tinpack-updater.exe` e `install-receipt.json`) se conservan durante las actualizaciones.

---

## 5. Transportes de fuente admitidos

`FeedSource::parse` acepta cualquiera de las siguientes fuentes estáticas:
- **HTTP / HTTPS**: `https://updates.example.com/myproduct` (o enlace directo a `.../releases.json`; límite de 4 MiB para metadatos, 512 MiB para artefactos, tiempo de espera de 120 s).
- **Recurso compartido UNC de Windows**: `\\nas\share\updates\myproduct`
- **URI `file://`**: `file:///E:/updates/my%20app` o `file://nas/share/updates`
- **Directorio local**: `D:\Releases\MyProduct`

### Comprobación de instalador sin conexión (`--installer`)
Para entornos aislados (*air-gapped*), pase `--installer <Setup.exe>` a `check`, `diff` o `apply`. `check_installer_exe` inspecciona el pie de superposición PE (`TNPK`) y lee el manifiesto integrado **sin ejecutar** el binario del instalador.

---

## 6. Contrato CLI y JSON de `tinpack-updater.exe`

Cuando se omite `--dir`, `tinpack-updater.exe` usa por defecto el directorio que contiene `tinpack-updater.exe`. Añada `--json` a cualquier comando para obtener salida JSON estructurada; los errores devuelven un código distinto de cero e imprimen `error: ...` en `stderr`.

### Comandos del ciclo de vida de actualización

| Comando | Opciones | Comportamiento |
|---|---|---|
| `check` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--json` | Verifica la firma de la fuente (o la superposición PE) e informa si hay una versión más reciente disponible, el modo (`delta`/`full`), el tamaño en bytes y las notas localizadas. |
| `diff` | `--dir`, `--source` \| `--installer` \| `--snapshot`, `--pubkey`, `--backup-dir`, `--json` | Emite un `ChangePreview` unificado antes de actualizar o restaurar una instantánea. Si existen metadatos preparados (*staged*), los utiliza por defecto. |
| `stage` | `--dir`, `--source`, `--pubkey`, `--json` | Descarga, verifica y extrae la actualización en `.tinpack-staging/` (prefiere delta y recurre al completo si es necesario). La salida JSON incluye `"staged": true` más `StagedUpdateMeta`. |
| `apply` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--wait-pid`, `--now`, `--relaunch`, `--no-backup`, `--backup-dir`, `--allow-downgrade`, `--json` | Espera a `--wait-pid`, opcionalmente cierra las aplicaciones que bloquean archivos mediante Restart Manager (`--now`), crea una instantánea automática `.tpbak` previa a la actualización salvo que se pase `--no-backup`, realiza un intercambio atómico con `ActionJournal`, actualiza `install-receipt.json` y opcionalmente reinicia la aplicación. |
| `rollback` | `--dir`, `--backup-dir`, `--json` | Restaura la instantánea `.tpbak` más reciente del almacén de copias de seguridad. |

### Subcomandos de copia de seguridad e instantáneas (`tinpack-updater backup`)

Todos los subcomandos `backup` aceptan `--dir`, `--backup-dir` y `--json`.

| Subcomando | Ejemplo |
|---|---|
| `create` | `tinpack-updater.exe backup create --tag "pre-patch" --lock --json` |
| `list` | `tinpack-updater.exe backup list --json` |
| `lock` | `tinpack-updater.exe backup lock <ID> --json` |
| `unlock` | `tinpack-updater.exe backup unlock <ID> --json` |
| `restore` | `tinpack-updater.exe backup restore <ID_OR_TPBAK_FILE> --json` |
| `export` | `tinpack-updater.exe backup export <ID> --out D:\usb --json` |
| `import` | `tinpack-updater.exe backup import D:\usb\snapshot.tpbak --json` |

### Ejemplo completo de flujo de actualización

```powershell
# 1. Check for updates
.\tinpack-updater.exe check --dir "C:\Apps\MyProduct" --json

# 2. Preview file/config/DB changes
.\tinpack-updater.exe diff --dir "C:\Apps\MyProduct" --json

# 3. Stage in the background (delta with automatic full fallback)
.\tinpack-updater.exe stage --dir "C:\Apps\MyProduct" --json

# 4. Close locking processes, auto-backup to .tpbak, swap atomically, and relaunch
.\tinpack-updater.exe apply --dir "C:\Apps\MyProduct" --now --relaunch --json

# 5. If needed, roll back to the previous .tpbak snapshot
.\tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json
```

### Incluir `tinpack-updater.exe` dentro de `Setup.exe`
Pase `--updater` a `tinpack build` (o `tinpack release`):

```powershell
tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --out .\dist\MyProduct-Setup-1.0.0.exe
```

Esto empaqueta `tinpack-updater.exe` directamente en la raíz de instalación y establece `FLAG_HAS_UPDATER` en el pie de superposición PE `TNPK` de 64 bytes. Cuando `manifest.update.enabled` es verdadero, `install-receipt.json` registra `update_feed_url`, `update_channel` y `update_public_key_ed25519` para que `tinpack-updater.exe` pueda ejecutarse más adelante sin opciones adicionales.
