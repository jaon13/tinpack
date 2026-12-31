<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ja">日本語</a></p>

# Arquitectura y hoja de ruta

TinPack está estructurado como un espacio de trabajo modular de Rust (`edition = "2024"`, `resolver = "3"`, `license = "MIT OR Apache-2.0"`).

---

## 1. Crates del espacio de trabajo

| Crate | Ruta | Responsabilidad |
|---|---|---|
| `tinpack-core` | `crates/core` | Contenedor de superposición PE (`TNPK`), análisis/esquema de manifiesto, `InstallReceipt`, archivo `tar+zstd`, reversión `ActionJournal`, fusión profunda de configuración en 5 formatos, migraciones SQLite/externas, motor de copia de seguridad `.tpbak`, diff `ChangePreview`, integración Win32, registrador JSONL |
| `tinpack` | `crates/packer` | CLI de `tinpack.exe` (`init`, `validate`, `schema`, `build` con `--updater`, `keygen`, `release`, `inspect`, `--sign-cmd`) |
| `tinpack-ui` | `crates/ui` | Interfaz flotante en Rust puro con `egui`/`eframe` 0.31 (Aura Orb y Spatial Sheet, modales, cuadros de diálogo nativos `rfd` del Explorador, `i18n`, `theme`, `capture`, soporte de vista previa integrada) |
| `tinpack-stub` | `crates/stub` | Instalador autoextraíble `tinpack-stub.exe` y tiempo de ejecución de mantenimiento independiente (GUI + CLI silenciosa) |
| `tinpack-update` | `crates/update` | Firma/verificación Ed25519, transporte de fuentes estáticas `releases.json` + `.sig` (`https`, `\\UNC`, `file://`, local), motor delta `bsdiff+zstd` con respaldo automático completo, coordinador de actualizaciones (`check`, `diff`, `stage`, `apply`, `rollback_last`) |
| `tinpack-updater` | `crates/updater` | Actualizador auxiliar independiente `tinpack-updater.exe` con CLI/JSON y utilidad de gestión de copias de seguridad `.tpbak` |
| `tinpack-studio` | `crates/studio` | Constructor visual GUI `tinpack-studio.exe` para redactar `tinpack.toml`, vista previa de interfaz flotante integrada en vivo, generación de claves Ed25519 y empaquetado de `Setup.exe` en 1 clic |

---

## 2. Contenedor de superposición PE de EXE único (`container.rs`)

En lugar de recompilar Rust para cada compilación de cliente, `tinpack build` añade los bytes comprimidos de la carga útil directamente a un `tinpack-stub.exe` precompilado seguidos de un **pie fijo `TNPK` de 64 bytes**:

```text
+--------------------------------------+
| tinpack-stub.exe (PE binary)         |
+--------------------------------------+
| Payload archive (tar + zstd)         |  <- manifest, files, aux configs/migrations
+--------------------------------------+
| 64-byte TNPK Footer                  |  <- magic, version, flags, offset, len, CRC32, SHA-256
+--------------------------------------+
| [Optional PE Authenticode CertTable] |  <- skipped cleanly by inspect_container()
+--------------------------------------+
```

- **Verificación CRC32 y SHA-256**: los encabezados manipulados o las cargas útiles modificadas se rechazan de inmediato.
- **Inspección consciente de Authenticode**: `inspect_container` lee la entrada de la tabla de certificados del directorio de datos PE para que la firma posterior con `signtool.exe` nunca rompa la detección del pie.

---

## 3. Reversión atómica (`ActionJournal`)

Cada paso mutante implementa el trait `Action` y añade metadatos de deshacer a `ActionJournal`. Si algún paso falla a mitad de camino (error al copiar archivo, DLL bloqueada, fallo de migración SQLite, fallo de fusión de configuración), TinPack revierte los pasos ejecutados en orden inverso:
- Se eliminan los archivos y directorios recién creados.
- Se restauran desde copias temporales los binarios sobrescritos y los archivos de configuración fusionados.
- Se revierten los valores del registro, variables de entorno, accesos directos y ganchos (*hooks*) creados durante la ejecución.

---

## 4. Integración nativa Win32 (`win32.rs`)

Todos los bloques `unsafe` están aislados dentro de `crates/core/src/win32.rs` con `#![deny(clippy::undocumented_unsafe_blocks)]` estricto y documentación `// SAFETY:`:
- Mutex `SingleInstanceGuard` (protección contra código `1618`)
- Windows Restart Manager (`find_locking_processes`, cierre ordenado con `--close-apps`)
- Registro (`REG_SZ`, `REG_DWORD`, `REG_MULTI_SZ`, limpieza de árbol) y variables de entorno
- Creación y eliminación de accesos directos `.lnk`
- Elevación UAC (delegación con `ShellExecuteW` `runas`)
- Asistente de autoeliminación (`--self-delete --wait-pid`)
- Sondeo de espacio libre en unidades lógicas, detección del idioma de la UI, recorte redondeado `SetWindowRgn`, centrado en el área de trabajo y conmutación de `HWND_TOPMOST`

---

## 5. Gobernanza y seguridad

Las reglas de linting del espacio de trabajo exigen una estricta seguridad en producción:
- `unwrap_used = "deny"`, `panic = "deny"`, `todo = "deny"`, `unimplemented = "deny"`, `dbg_macro = "deny"`
- `unsafe_op_in_unsafe_fn = "deny"`, `undocumented_unsafe_blocks = "deny"`, `missing_safety_doc = "deny"`
- Política de licencias `cargo-deny` que permite únicamente licencias permisivas (`MIT`, `Apache-2.0`, `BSD`, `BSL-1.0`, `OFL-1.1`, `Ubuntu-font-1.0`, etc.)

---

## 6. Hoja de ruta de hitos

Los 5 hitos (**M1–M5**) están **completados** en el **espacio de trabajo de 7 crates** (**71/71 pruebas** aprobadas).

- **M1 (Completado)**: base del espacio de trabajo, `tinpack.toml`, superposición de EXE único `TNPK`, `ActionJournal`, ciclo de vida CLI silencioso (`e2e_m1`).
- **M2 (Completado)**: fusión profunda de configuración en 5 formatos, migraciones SQLite seguras con WAL, copia de seguridad/restauración `.tpbak`, diff `ChangePreview`, servicios/registro/accesos directos/hooks/Restart Manager de Win32 (`e2e_m2`).
- **M3 (Completado)**: interfaz flotante en Rust puro con `egui`/`eframe` (`Aura Orb` + `Spatial Sheet` de `420×468`), barra inferior adaptativa, selector nativo del Explorador, temas Oscuro/Claro/Sistema, cambio KO/EN, respaldo WARP, captura PNG automatizada.
- **M4 (Completado)**: `crates/update` (parches delta `bsdiff+zstd` + respaldo automático completo + fuentes estáticas firmadas con Ed25519) + `crates/updater` (`tinpack-updater.exe`) + `tinpack keygen/release` (`e2e_m4`).
- **M5 (Completado)**: `crates/studio` (constructor visual GUI `TinPack Studio` con 6 pestañas de edición, vista previa de interfaz flotante integrada en vivo, generación de claves Ed25519 y empaquetado de `Setup.exe` en 1 clic).
