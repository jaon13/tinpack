<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja">日本語</a></p>

# TinPack Studio

**TinPack Studio** (`tinpack-studio.exe`, `crates/studio`) es el constructor visual GUI en Rust puro para redactar `tinpack.toml`, previsualizar su instalador en vivo dentro de un escenario **Design B (Aura Orb & Spatial Sheet)** integrado, generar claves de firma de versiones Ed25519 y compilar un único `Setup.exe` autoextraíble en un solo clic.

Se ejecuta como una ventana de escritorio redimensionable de `1220×760` (mínimo `1040×660`) con el icono de aplicación Sealed Tin Pack, renderizado `wgpu` por hardware y respaldo automático por software **Microsoft WARP**.

---

## 1. Vista previa visual

| App y marca (Oscuro) | Actualización automática (Claro) |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_branding.png" width="460" alt="TinPack Studio Branding Dark" /><br /><sub>Edita el nombre de la aplicación, la versión, los colores de acento y el tema con vista previa Design B en vivo.</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/light/studio_update.png" width="460" alt="TinPack Studio Update Light" /><br /><sub>Configura la fuente de actualizaciones, el canal y genera claves de firma Ed25519 en un solo clic.</sub> |
| **Copia de seguridad Time-Machine / instantánea (`.tpbak`) (Oscuro)** | **Compilación y TOML (Oscuro)** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_backup.png" width="460" alt="TinPack Studio Backup Dark" /><br /><sub>Activa instantáneas `.tpbak`, copias automáticas previas y límites de retención.</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_build.png" width="460" alt="TinPack Studio Build Dark" /><br /><sub>Revisa el `tinpack.toml` generado y compila `Setup.exe` con registros de progreso en vivo.</sub> |

---

## 2. Crea tu primer `Setup.exe` en 4 sencillos pasos

1. **Completa los datos y el aspecto (`App & Branding`)**: Introduce el nombre del producto, el App ID, la versión, el editor, el color de acento y el tema — la vista previa Design B en vivo de la derecha se actualiza al instante.
2. **Elige archivos y funciones opcionales**: En **`Files & Components`**, selecciona la carpeta con tus archivos. De forma opcional, añade fusiones seguras de configuración o migraciones SQLite (**`Config & DB`**), activa la copia de seguridad Time-Machine / instantánea `.tpbak` (**`Backup`**) o configura actualizaciones firmadas haciendo clic en **`Generate Ed25519 Keypair`** (**`Auto-Update`**).
3. **Comprueba la interfaz final en vivo**: Cambia la vista previa de la derecha entre **`Fresh`**, **`Installed`** y **`Orb`** para ver exactamente qué recibirán los usuarios. Cualquier función que dejes desactivada se ocultará automáticamente.
4. **Compila en un solo clic (`Build & TOML`)**: Confirma la píldora verde **`Valid`** en la barra superior, revisa o copia el `tinpack.toml` generado, elige la ruta de salida de `Setup.exe` y haz clic en **`Build Setup.exe`**.

---

## 3. Diseño y barra superior

- **Barra de herramientas superior**: `New`, `Open`, `Save`, `Save As`, una píldora activa **`Valid` / `Invalid`** que muestra los errores de validación al pasar el cursor, selector en vivo **`KO / EN`**, interruptor de aspecto **`Dark / Light`** y el botón principal **`Build Setup.exe`**.
- **Barra lateral izquierda (`172px`)**: alterna entre las 6 pestañas de edición.
- **Editor central**: paneles de formulario desplazables con controles alineados en 2 columnas y cuadros de diálogo nativos del Explorador de Windows (`rfd`).
- **Panel derecho de vista previa en vivo (`448px`)**: incrusta el renderizador real `tinpack-ui` Design B en modo seguro `embedded_preview` (las acciones de arrastrar ventana, cerrar o iniciar quedan deshabilitadas dentro de Studio).

---

## 4. Seis pestañas de edición

| # | Pestaña | Ajustes principales |
|---|---|---|
| 1 | **App y marca** | ID de la aplicación, nombre, versión SemVer, editor, EXE de inicio, 6 muestras de color de acento predefinidas + selector hexadecimal, tema del manifiesto, idioma por defecto, modo de UI (`Floating Pod` / `Classic`), `always_on_top`, `auto_collapse_on_run` y rutas de archivos EULA KO/EN. |
| 2 | **Archivos y componentes** | Modo de ámbito de instalación, ámbito por defecto, espacio requerido en disco (MB) y lista dinámica `[[components]]` (añadir/quitar, ID, nombres KO/EN, selector de carpeta de origen y banderas *required* y *default-selected*). |
| 3 | **Configuración y DB** | Entradas dinámicas `[[config_updates]]` (`json`, `yaml`, `toml`, `ini`, `xml`) y `[[db_migrations]]` (`sqlite`, `external`) con ruta de destino y selectores de archivo/carpeta de origen. |
| 4 | **Copia de seguridad Time-Machine / instantánea (`.tpbak`)** | Activar/desactivar la función de copia de seguridad, copia automática previa a actualización/desinstalación, interruptor para incluir base de datos, carpeta de almacén de copias, retención máxima de instantáneas (`All` o N) e interruptores que controlan si el usuario final puede cambiar la carpeta de almacén / retención en la interfaz. |
| 5 | **Actualización automática** | Activar/desactivar la pestaña de actualización automática, URL de la fuente, canal, clave pública Ed25519 en Base64, interruptor para empaquetar el componente auxiliar del actualizador y un botón de un clic **`Generate Ed25519 Keypair`** que escribe `release.key` y `release.pub` en la carpeta elegida y rellena automáticamente `public_key_ed25519`. |
| 6 | **Compilación y TOML** | Ruta al EXE *stub*, ruta opcional al EXE del actualizador (`FLAG_HAS_UPDATER`), ruta de salida `Setup.exe`, nivel de compresión Zstd, comando opcional de firma Authenticode, **vista previa en vivo de solo lectura de `tinpack.toml`** con botón Copiar (`[app]` siempre encabeza limpiamente) y progreso + registro de compilación en segundo plano en tiempo real. |

---

## 5. Vista previa Design B integrada en vivo

El panel derecho de vista previa ejecuta el renderizador real `crates/ui` con `egui::Visuals` aislado por ámbito para que una vista previa Design B Oscura se muestre limpiamente incluso cuando el aspecto exterior de Studio esté en modo Claro (y viceversa).

### Modos de vista previa
- **Fresh**: simula una instalación en un equipo limpio (`Install`, `Options`).
- **Installed**: simula un producto ya instalado (`Manage`, `Options` y `Backup` / `Update` / `Diff` de forma adaptativa cuando están habilitados en el manifiesto).
- **Orb**: muestra la píldora contraída **`156×64` Aura Orb** en ejecución sobre un escenario con cuadrícula de puntos.

Cualquier función no configurada (como `backup` o `update` desactivados) desaparece inmediatamente de las pantallas de vista previa, coincidiendo con la visibilidad adaptativa en tiempo de ejecución.

---

## 6. Compilación de `Setup.exe` en un clic

Al hacer clic en **`Build Setup.exe`** se ejecuta un hilo en segundo plano conectado mediante un canal `mpsc` para mantener la interfaz fluida:
1. Valida el manifiesto y recopila los archivos de los componentes más los archivos auxiliares (`config_updates`, `db_migrations`, marca/EULA).
2. Opcionalmente incluye `tinpack-updater.exe` en la raíz de instalación y establece `FLAG_HAS_UPDATER`.
3. Crea el archivo de carga útil `tar+zstd` (`build_payload_archive_with_aux`) y lo empaqueta sobre `tinpack-stub.exe` (`pack_single_exe`).
4. Verifica el SHA-256 de salida (`verify_payload_sha256`).
5. Ejecuta el comando externo opcional de firma de código (`run_sign_command`).
6. Transmite líneas de estado y una notificación de finalización directamente dentro de la pestaña **Compilación y TOML**.

---

## 7. Opciones CLI

```powershell
tinpack-studio.exe `
  --open .\my-app\tinpack.toml `
  --theme dark `
  --lang en
```

| Opción | Por defecto | Descripción |
|---|---|---|
| `--open <PATH>` | *(manifiesto demo)* | Abre un archivo `tinpack.toml` existente al iniciar. |
| `--theme <dark\|light\|system>` | `dark` | Tema exterior inicial de Studio. |
| `--lang <ko\|en>` | `ko` | Idioma inicial de la interfaz de Studio (también inicializa `default_locale` del manifiesto demo). |
| `--force-warp` | `false` | Fuerza el renderizado por software Microsoft WARP en lugar de la GPU por hardware (también activable con `TINPACK_FORCE_WARP=1`). |
| `--smoke-exit-ms <MS>` | *(ninguno)* | Sale automáticamente de forma limpia tras `N` milisegundos (pruebas rápidas automatizadas). |
| `--capture-dir <DIR>` | *(ninguno)* | Captura 4 capturas de pantalla PNG sin pérdida (`studio_branding.png`, `studio_backup.png`, `studio_update.png`, `studio_build.png`) en `<DIR>` y sale limpiamente. |

### Ejemplo de captura de pantalla
```powershell
tinpack-studio.exe --lang en --theme dark --force-warp --capture-dir .\docs\screenshots\studio\en\dark
tinpack-studio.exe --lang ko --theme light --force-warp --capture-dir .\docs\screenshots\studio\ko\light
```
