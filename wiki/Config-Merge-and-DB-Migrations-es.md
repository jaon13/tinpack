<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ja">日本語</a></p>

# Fusión de configuración y migraciones de DB

Las aplicaciones de escritorio y estaciones de trabajo rara vez parten desde cero durante una actualización. TinPack proporciona **fusión profunda consciente del formato** para archivos de configuración, **migraciones SQLite seguras con WAL** y una **vista previa de diferencias previa (Pre-Flight Diff)** unificada de 3 pestañas (`ChangePreview`) antes de modificar el disco.

---

## 1. Fusión profunda de configuración en cinco formatos (`config_merge.rs`)

Formatos compatibles:
- **JSON** (`.json`) — fusión recursiva profunda de objetos con reglas de renombrado y eliminación
- **YAML** (`.yaml`, `.yml`) — fusión de mapas anidados conservando las anulaciones del usuario
- **TOML** (`.toml`) — parcheo a nivel de clave manteniendo intactas las secciones no relacionadas
- **INI** (`.ini`, `.cfg`) — conserva los comentarios del usuario y los valores existentes
- **XML** (`.xml`) — fusión recursiva de elementos coincidiendo entradas con clave `<add key="..."/>`

### Garantías de seguridad
- **Los valores del usuario prevalecen**: se añaden las nuevas claves del proveedor y se conservan los valores personalizados por el usuario salvo migración explícita.
- **`preserve_if_modified`**: cuando un usuario modifica una plantilla o archivo de configuración fuera de las reglas normales del esquema, TinPack conserva la copia del usuario y escribe la versión entrante como archivo complementario (*sidecar*) para inspeccionarla con seguridad.
- **Enmascaramiento de claves sensibles**: las claves que coinciden con patrones de contraseña, secreto, token, api_key o credencial (sin distinción entre mayúsculas y minúsculas) se enmascaran automáticamente en las vistas previas de diferencias y en los registros.
- **Reversión atómica con diario (`ActionJournal`)**: cada escritura de configuración fusionada se registra dentro de `ActionJournal`; si un paso posterior falla, los archivos de configuración originales se restauran byte a byte.

---

## 2. Migraciones de base de datos (`db_migrate.rs`)

### Migraciones SQLite integradas
- Utiliza `rusqlite` `0.41` integrado (no requiere `sqlite3.dll` externo).
- Registra los scripts ejecutados dentro de `_tinpack_migrations`.
- Envuelve las migraciones en transacciones SQLite para que los errores se reviertan limpiamente sin dejar cambios de esquema parciales.
- **Vista previa de esquema no mutante**: `preview_sqlite_migration` inspecciona los scripts SQL pendientes frente a una vista o copia de solo lectura y enumera los cambios de tablas e índices sin modificar la base de datos activa.
- **Copia de seguridad en línea coherente**: `backup_sqlite_safe` usa la API de copia de seguridad en línea de SQLite para guardar instantáneas seguras de bases de datos activas en modo WAL dentro de archivos `.tpbak`.

### Ejecutor de migraciones externas
Para PostgreSQL, MySQL o herramientas de migración CLI personalizadas, TinPack admite previsualizar scripts SQL ordenados y ejecutar líneas de comandos externas configuradas con división de argumentos segura para comillas y espacios.

---

## 3. Vista previa unificada de diferencias de 3 pestañas (`diff.rs`)

Tanto la CLI sin interfaz (`--diff` / `--json-progress`) como la interfaz gráfica Floating UI (modal *Ver cambios*) comparten exactamente el mismo motor `ChangePreview`:

| Pestaña | Contenido |
|---|---|
| **Summary** | Transición de versión (`from -> to`), recuentos de archivos añadidos/modificados/eliminados/conservados y lista de archivos |
| **Config** | Diferencias a nivel de clave codificadas por color (`Added`, `Modified`, `Kept`, `Removed`) con enmascaramiento de secretos |
| **DB** | Operaciones pendientes de esquema/índice/datos (`CreateTable`, `CreateIndex`, etc.) |

El modal Diff admite dos contextos:
- **Diff de instalación / actualización**: compara la carga útil empaquetada con el recibo instalado actualmente, los archivos de configuración y la base de datos.
- **Diff de restauración**: compara una instantánea `.tpbak` seleccionada (local o importada) con la instalación actual antes de revertir.
