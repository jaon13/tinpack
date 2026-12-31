<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Home">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Home-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ja">日本語</a></p>

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/assets/tinpack.svg" width="96" height="96" alt="Icono de caja sellada de TinPack" />
</p>

<h1 align="center">TinPack</h1>

<p align="center">
  <strong>Instalador nativo estándar para Windows en Rust puro, copia de seguridad Time-Machine (<code>.tpbak</code>) y actualizador automático delta</strong><br />
  Un único <code>Setup.exe</code> autoextraíble · Fusión profunda de configuración en 5 formatos · Migraciones SQLite seguras con WAL · Interfaz flotante · <code>TinPack Studio</code>
</p>

<p align="center">
  <a href="https://github.com/jaon13/tinpack/releases/latest"><img src="https://img.shields.io/github/v/release/jaon13/tinpack?style=flat-square&color=10b981&label=release" alt="Latest Release" /></a>
  <a href="https://crates.io/crates/tinpack"><img src="https://img.shields.io/crates/v/tinpack?style=flat-square&color=0ea5e9&label=tinpack" alt="crates.io tinpack" /></a>
  <a href="https://crates.io/crates/tinpack-studio"><img src="https://img.shields.io/crates/v/tinpack-studio?style=flat-square&color=0ea5e9&label=tinpack-studio" alt="crates.io tinpack-studio" /></a>
  <a href="https://github.com/jaon13/tinpack/blob/main/LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-f59e0b?style=flat-square" alt="Licencia" /></a>
  <a href="https://jaon13.github.io/tinpack/"><img src="https://img.shields.io/badge/site-GitHub%20Pages-6366f1?style=flat-square" alt="Sitio oficial" /></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-0ea5e9?style=flat-square" alt="Hecho con Rust" />
</p>

<p align="center">
  <a href="https://jaon13.github.io/tinpack/"><strong>Sitio oficial</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-es"><strong>Inicio rápido</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Floating-UI-es"><strong>Interfaz Floating UI</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-es"><strong>Actualizador delta</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es"><strong>TinPack Studio</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-es"><strong>Arquitectura</strong></a>
</p>

<p align="center">
  <a href="https://youtu.be/Fm0Mc_HBOAE">
    <img src="https://img.youtube.com/vi/Fm0Mc_HBOAE/maxresdefault.jpg" width="680" alt="Ver la demo de lanzamiento de 24 s de TinPack en YouTube" />
  </a>
  <br />
  <sub>🎬 <strong>Demo de lanzamiento (24 s):</strong> <a href="https://youtu.be/Fm0Mc_HBOAE"><strong>English</strong></a> · <a href="https://youtu.be/WAKdZBBhHw4"><strong>한국어</strong></a></sub>
</p>

---

**TinPack** es un instalador nativo estándar para Windows, copia de seguridad Time-Machine / instantánea (`.tpbak`) y actualizador automático delta escrito desde cero en **Rust puro** — la utilidad hermana de [tinbox](https://github.com/jaon13/tinbox).

Empaqueta aplicaciones en un **único `Setup.exe` autoextraíble** mediante un contenedor superpuesto PE (pie `TNPK`, CRC32 + SHA-256), fusiona en profundidad **5 formatos de configuración** sin perder los ajustes del usuario, ejecuta **migraciones SQLite seguras con WAL** con una **vista previa de diferencias (Pre-Flight Diff)** unificada de 3 pestañas, guarda **instantáneas `.tpbak`** verificadas contra manipulación y presenta una interfaz flotante nativa **Floating UI (Aura Orb y Spatial Sheet)** en `egui`/`eframe` con **cero dependencias de tiempo de ejecución externas**.

---

## Matriz de instalación (`v0.1.0`)

| Método | Comando / Descarga | Notas |
|---|---|---|
| **Instalador de Windows (`Setup.exe`)** | [`tinpack-v0.1.0-x86_64-pc-windows-msvc-setup.exe`](https://github.com/jaon13/tinpack/releases/latest) | Instalador autoempaquetado de TinPack (`+crt-static`), por usuario o equipo, `PATH` + menú Inicio `TinPack Studio` |
| **WinGet** | `winget install jaon13.TinPack` | PR [#522101](https://github.com/microsoft/winget-pkgs/pull/522101) enviado (en espera de moderación) |
| **Cargo (`crates.io`)** | `cargo install tinpack tinpack-stub tinpack-updater tinpack-studio` | Instala CLI, stub, actualizador y Studio visual desde código fuente |
| **ZIP portátil** | [GitHub Releases](https://github.com/jaon13/tinpack/releases/latest) | Los 4 binarios con CRT estático (`+crt-static`) + licencias + `SHA256SUMS` |

> [!TIP]
> Los binarios de lanzamiento enlazan MSVC CRT de forma estática (`+crt-static`) — **no requieren `VCRUNTIME140.dll` ni Visual C++ Redistributable.**

---

## Matriz de funciones y estado

| Área | Estado | Aspectos destacados |
|---|---|---|
| **M1: Base y contenedor de EXE único** | Implementado y probado | Esquema `tinpack.toml`, superposición PE `TNPK` de 64 bytes, reversión atómica `ActionJournal`, tiempo de ejecución silencioso `/S` |
| **M2: Acciones principales, fusión, DB, copia de seguridad y diff** | Implementado y probado | Fusión profunda JSON/YAML/TOML/INI/XML, migraciones SQLite seguras con WAL, instantáneas `.tpbak`, diff `ChangePreview`, servicios/accesos directos/registro/Restart Manager de Win32 |
| **M3: Interfaz nativa flotante Floating UI (`crates/ui`)** | Implementado y probado | Aura Orb y Spatial Sheet de `420×468`, barra inferior adaptativa según estado de instalación, selector nativo del Explorador, temas Oscuro/Claro/Sistema, cambio en vivo KO/EN, respaldo automático WARP |
| **M4: Actualizador automático delta (`crates/update`, `crates/updater`)** | Implementado y probado | Parches delta `bsdiff+zstd` con respaldo automático al paquete completo, fuentes estáticas firmadas con Ed25519 (`releases.json` + `.sig`), `tinpack keygen/release`, `tinpack-updater.exe` |
| **M5: Constructor visual (`TinPack Studio`, `crates/studio`)** | Implementado y probado | Constructor visual GUI de 6 pestañas para `tinpack.toml`, vista previa de interfaz flotante integrada en vivo (`Fresh`/`Installed`/`Orb`), generación de claves Ed25519, compilación de `Setup.exe` en 1 clic |

---

## Matriz rápida de comandos

| Tarea | Comando |
|---|---|
| Inicializar manifiesto de partida | `tinpack init --dir ./app --name MyProduct` |
| Validar `tinpack.toml` | `tinpack validate --manifest tinpack.toml` |
| Exportar JSON Schema | `tinpack schema --out tinpack.schema.json` |
| Compilar `Setup.exe` único | `tinpack build --manifest tinpack.toml --stub tinpack-stub.exe --out Setup.exe` |
| Inspeccionar EXE empaquetado | `tinpack inspect Setup.exe --json` |
| Previsualizar interfaz flotante (instalación limpia) | `tinpack-stub.exe --ui-demo` |
| Previsualizar interfaz flotante (ya instalado) | `tinpack-stub.exe --ui-demo-installed` |
| Instalación silenciosa desatendida | `Setup.exe /S --dir "C:\Apps\MyProduct" --answers answers.toml` |
| Copia de seguridad instantánea manual | `Setup.exe --backup --dir "C:\Apps\MyProduct" --backup-tag "golden" --backup-lock` |
| Generar par de claves Ed25519 | `tinpack keygen --out ./keys` |
| Compilar versión delta firmada | `tinpack release --manifest tinpack.toml --stub tinpack-stub.exe --updater tinpack-updater.exe --prev-dir ./v1.0.0 --prev-version 1.0.0 --sign-key ./keys/release.key --out ./feed` |
| Comprobar/aplicar actualización (JSON) | `tinpack-updater.exe check --source https://updates.example.com/app --json` |
| Revertir a la última instantánea | `tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json` |
| Iniciar TinPack Studio | `tinpack-studio.exe --open tinpack.toml --lang en --theme dark` |

---

## Páginas de la Wiki

1. **[[Inicio rápido y empaquetado|Quickstart-and-Authoring-es]]** — Compilación desde código fuente, referencia de `tinpack.toml`, empaquetado, inspección y firma Authenticode con `--sign-cmd`.
2. **[[Interfaz flotante|Floating-UI-es]]** — Aura Orb y Spatial Sheet (`420×468`), transformación inteligente, visibilidad adaptativa de la barra inferior, integración nativa con el Explorador, temas Oscuro/Claro y KO/EN.
3. **[[Fusión de configuración y migraciones de DB|Config-Merge-and-DB-Migrations-es]]** — Fusión profunda de 5 formatos, enmascaramiento de claves sensibles, migraciones SQLite y vista previa unificada de diferencias de 3 pestañas.
4. **[[Copia de seguridad y restauración Time-Machine|Time-Machine-Backup-and-Restore-es]]** — Estructura del archivo `.tpbak`, copia de seguridad SQLite en línea, bloqueos protegidos (*golden*), purga por retención y exportación/importación aislada (*air-gap*).
5. **[[CLI y despliegue silencioso|CLI-and-Silent-Deployment-es]]** — Referencia completa de CLI de `tinpack` y `tinpack-stub`, códigos de salida compatibles con MSI y registro JSONL.
6. **[[Actualizador automático delta|Delta-Auto-Updater-es]]** — `tinpack keygen/release`, verificación de `releases.json` + `.sig` Ed25519, delta `bsdiff+zstd` + respaldo completo y contrato CLI/JSON de `tinpack-updater.exe`.
7. **[[TinPack Studio|TinPack-Studio-es]]** — Constructor visual GUI (`tinpack-studio.exe`), 6 pestañas de edición, vista previa de interfaz flotante integrada en vivo, generación de claves Ed25519, compilación de `Setup.exe` en 1 clic y opciones CLI.
8. **[[Arquitectura y hoja de ruta|Architecture-and-Roadmap-es]]** — Estructura de 7 crates, formato binario de superposición PE, reversión `ActionJournal`, integración Win32 y hoja de ruta M1–M5 (71/71 pruebas aprobadas).
9. **[[Solución de problemas y FAQ|Troubleshooting-and-FAQ-es]]** — Bloqueos de Restart Manager, respaldo WARP, elevación UAC, protección contra versiones anteriores e integridad de instantáneas.
