<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Time-Machine-Backup-and-Restore-ja">日本語</a></p>

# Copia de seguridad y restauración Time-Machine (`.tpbak`)

Para aplicaciones de escritorio, estaciones de trabajo y PC sin conexión por igual, TinPack incluye un **motor opcional de copia de seguridad Time-Machine / instantánea `.tpbak`** (`crates/core/src/backup.rs`) que captura archivos de la aplicación, datos de usuario, configuraciones y bases de datos SQLite activas en un único archivo verificado.

---

## 1. Formato de archivo (`.tpbak`)

Cada instantánea se almacena como un archivo **`.tpbak`** autónomo (`tar + zstd`) acompañado de un archivo de índice ligero `<id>.meta.json` para mostrar listados instantáneos en la interfaz sin descomprimir los archivos.

Estructura interna:
```text
snapshot.json             # schema_version, SnapshotMeta, install_dir, file SHA-256 list, registry/service meta
files/<rel_path>          # Installed program files tracked by InstallReceipt
include/<rel_path>        # Extra user/app paths specified in manifest.backup.include_paths
db/<db_filename>          # Consistent online SQLite backup via backup_sqlite_safe
meta/registry.json        # Captured registry entries (when enabled)
meta/services.json        # Captured Windows service configs (when enabled)
```

Cada entrada archivada y el archivo `.tpbak` exterior se verifican con **SHA-256**. Los archivos manipulados o dañados se rechazan antes de sobrescribir cualquier archivo en el disco.

---

## 2. Instantáneas de seguridad y retención

- **Instantánea automática previa a la actualización**: se crea automáticamente antes de actualizar cuando `auto_before_upgrade = true` (habilitada en la interfaz solo para productos ya instalados).
- **Instantánea automática previa a la desinstalación**: guarda el estado antes de eliminar una aplicación cuando `auto_before_uninstall = true`.
- **Instantánea automática previa a la restauración**: antes de revertir a una instantánea anterior, TinPack captura automáticamente el estado *actual* para que la propia restauración sea reversible.
- **Instantáneas protegidas / bloqueadas (*golden*, `locked = true`)**: las instantáneas protegidas (por ejemplo, *"Versión estable"*) están exentas de la purga automática por retención.
- **Purga por retención (`max_snapshots`)**: conserva las últimas `3`, `5`, `10` o ilimitadas (`0`) instantáneas no bloqueadas. Configurable tanto en `tinpack.toml` como opcionalmente en la interfaz cuando `allow_ui_retention_edit = true`.

---

## 3. Uso por CLI y transferencia aislada (*air-gap*)

```powershell
# Create a manual golden snapshot (exempt from auto-pruning)
Setup.exe --backup `
  --dir "C:\Apps\MyProduct" `
  --backup-dir "D:\Backups\MyProduct" `
  --backup-tag "stable-release" `
  --backup-lock

# Restore from a snapshot ID or external .tpbak file
Setup.exe --restore "1798614131-000000-stable-release" `
  --dir "C:\Apps\MyProduct" `
  --backup-dir "D:\Backups\MyProduct"

# Skip automatic snapshot during scripted CI upgrades
Setup.exe /S --no-auto-backup --dir "C:\Apps\MyProduct"
```

### Exportación / importación aislada (*air-gap*)
En la pestaña **Backup** de la interfaz Design B:
- **Exportar** copia un archivo `.tpbak` + sus metadatos a un medio extraíble o carpeta de red compartida.
- **Importar** abre cualquier archivo `.tpbak` mediante el Explorador nativo de Windows, calcula inmediatamente una **vista previa de diferencias de restauración** y permite inspeccionar las diferencias de archivos/configuración/DB antes de restaurar.
