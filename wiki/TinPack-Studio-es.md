<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja">日本語</a></p>

# TinPack Studio

**TinPack Studio** (`tinpack-studio.exe`, `crates/studio`) es el constructor visual GUI en Rust puro para redactar `tinpack.toml`, previsualizar su instalador en vivo dentro de un escenario **Floating UI (Aura Orb & Spatial Sheet)** integrado, generar claves de firma de versiones Ed25519 y compilar un único `Setup.exe` autoextraíble en un solo clic.

Se ejecuta como una ventana de escritorio redimensionable de `1220×760` (mínimo `1040×660`) con el icono de aplicación Sealed Tin Pack, renderizado `wgpu` por hardware y respaldo automático por software **Microsoft WARP**.

---

## 1. Guía visual paso a paso

Sigue los indicadores numerados en naranja para crear tu primer `Setup.exe` en pocos minutos.

### A. App y marca (pestaña `App & Branding`)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_branding_manual.png" width="880" alt="Manual anotado de App y marca de TinPack Studio" />
</p>

- **① Barra de archivos (`New / Open / Save / Save As`)**: Crea un manifiesto nuevo, abre un `tinpack.toml` existente o guarda tus cambios.
- **② Barra lateral de 6 pestañas**: Avanza de arriba abajo por `App & Branding` → `Files & Components` → `Config & DB` → `Backup (.tpbak)` → `Auto-Update` → `Build & TOML`.
- **③ Identidad de la aplicación**: Completa tu **App ID** único (formato de dominio inverso como `com.example.myapp`), **Name**, **Version** (SemVer), **Publisher** y **Launch EXE**.
- **④ Apariencia y comportamiento**: Elige una muestra de color de acento (o código hexadecimal), el **Theme** por defecto (`system` / `dark` / `light`), **Default Locale** (`ko` / `en`), **UI Mode** (`Floating Pod` / `Classic`) y opciones como **Always on top** y **Auto-collapse on run**.
- **⑤ Vista previa en vivo de interfaz flotante**: Observa cada cambio en tiempo real sin compilar. Cambia entre los modos **`Fresh`**, **`Installed`** y **`Orb`** en la parte superior.
- **⑥ Estado, idioma, tema y compilación**: Comprueba la píldora verde **`• Valid`** (pasa el cursor para ver cualquier error de validación), cambia **`KO / EN`** y **`Dark / Light`** del entorno de Studio, o ve directo a **`Build Setup.exe`**.

---

### B. Copia de seguridad Time-Machine / instantánea (pestaña `Backup (.tpbak)`)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_backup_manual.png" width="880" alt="Manual anotado de copia de seguridad de TinPack Studio" />
</p>

- **① Activación y disparadores automáticos**: Activa o desactiva la **copia de seguridad `.tpbak`**. Cuando esté activa, elige si guardar instantáneas automáticas **antes de actualizar**, **antes de desinstalar** y si **incluir archivos de base de datos**.
- **② Carpeta de almacenamiento y límite de retención**: Define la carpeta de copias por defecto (por ejemplo, `${scope_program_data}\${app_id}\backups`) y cuántas instantáneas conservar (`3` / `5` / `10` / `All`).
- **③ Permisos de la interfaz para el usuario final**: Decide si los usuarios finales pueden cambiar la carpeta de copias o la cantidad de retención dentro de la interfaz del instalador.
- **④ Vista previa en vivo `Installed → Backup`**: Comprueba exactamente cómo los usuarios guardarán puntos de restauración con nombre, bloquearán instantáneas importantes, compararán diferencias, restaurarán o exportarán/importarán archivos `.tpbak` sin conexión.

---

### C. Actualización automática delta firmada (pestaña `Auto-Update`)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_update_manual.png" width="880" alt="Manual anotado de actualización automática de TinPack Studio" />
</p>

- **① URL de la fuente y canal**: Activa la pestaña **Update**, introduce la URL de tu fuente estática de versiones (`HTTPS`, `\\UNC`, `file://` o carpeta local) y selecciona un canal como `stable`.
- **② Clave de firma Ed25519 y empaquetado del actualizador**: Pega tu clave pública en Base64 — o haz clic en **`Generate Ed25519 Keypair`** para crear `release.key` / `release.pub` en una carpeta y rellenar automáticamente la clave pública. Mantén marcado **Bundle updater sidecar** para incluir `tinpack-updater.exe`.
- **③ Selector de subpantallas en estado instalado**: Cambia entre **`Manage`**, **`Options`**, **`Backup`**, **`Update`** y **`Diff`** para revisar cada pantalla que verá un usuario existente.
- **④ Vista previa en vivo `Installed → Update`**: Confirma la tarjeta de actualización, el botón **`View Changes`**, el interruptor de copia automática previa a la actualización y el enlace para comprobar un instalador local sin conexión.

---

### D. Empaquetado y compilación en un clic (pestaña `Build & TOML`)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_build_manual.png" width="880" alt="Manual anotado de compilación y TOML de TinPack Studio" />
</p>

- **① Ajustes de empaquetado**: Selecciona **`Stub EXE`** (`tinpack-stub.exe`), el **`Updater EXE`** opcional (`tinpack-updater.exe`) y la ruta de salida **`Setup.exe`**. Ajusta el **nivel de compresión Zstd** y, opcionalmente, añade un comando externo de firma Authenticode.
- **② Vista previa en vivo de `tinpack.toml` y copia**: Revisa el manifiesto exacto que se empaquetará y haz clic en **`Copy`** para compartirlo o guardarlo en Git.
- **③ Registro de compilación**: Sigue en vivo los pasos de compilación en segundo plano, la verificación SHA-256 y los mensajes de finalización o error.
- **④ Vista previa flotante `Orb`**: Cambia a **`Orb`** para comprobar la píldora de progreso contraída **`156×64`** que ven los usuarios mientras instalan o actualizan.
- **⑤ Botón `Build Setup.exe` en un clic**: Haz clic para validar, empaquetar y verificar tu único `Setup.exe` autoextraíble.

---

## 2. Diseño y barra superior

- **Barra de herramientas superior**: `New`, `Open`, `Save`, `Save As`, una píldora activa **`Valid` / `Invalid`** que muestra los errores de validación al pasar el cursor, selector en vivo **`KO / EN`**, interruptor de aspecto **`Dark / Light`** y el botón principal **`Build Setup.exe`**.
- **Barra lateral izquierda (`172px`)**: alterna entre las 6 pestañas de edición.
- **Editor central**: paneles de formulario desplazables con controles alineados en 2 columnas y cuadros de diálogo nativos del Explorador de Windows (`rfd`).
- **Panel derecho de vista previa en vivo (`448px`)**: incrusta el renderizador real `tinpack-ui` Floating UI en modo seguro `embedded_preview` (las acciones de arrastrar ventana, cerrar o iniciar quedan deshabilitadas dentro de Studio).

---

## 3. Seis pestañas de edición

| # | Pestaña | Ajustes principales |
|---|---|---|
| 1 | **App y marca** | ID de la aplicación, nombre, versión SemVer, editor, EXE de inicio, 6 muestras de color de acento predefinidas + selector hexadecimal, tema del manifiesto, idioma por defecto, modo de UI (`Floating Pod` / `Classic`), `always_on_top`, `auto_collapse_on_run` y rutas de archivos EULA KO/EN. |
| 2 | **Archivos y componentes** | Modo de ámbito de instalación, ámbito por defecto, espacio requerido en disco (MB) y lista dinámica `[[components]]` (añadir/quitar, ID, nombres KO/EN, selector de carpeta de origen y banderas *required* y *default-selected*). |
| 3 | **Configuración y DB** | Entradas dinámicas `[[config_updates]]` (`json`, `yaml`, `toml`, `ini`, `xml`) y `[[db_migrations]]` (`sqlite`, `external`) con ruta de destino y selectores de archivo/carpeta de origen. |
| 4 | **Copia de seguridad Time-Machine / instantánea (`.tpbak`)** | Activar/desactivar la función de copia de seguridad, copia automática previa a actualización/desinstalación, interruptor para incluir base de datos, carpeta de almacén de copias, retención máxima de instantáneas (`All` o N) e interruptores que controlan si el usuario final puede cambiar la carpeta de almacén / retención en la interfaz. |
| 5 | **Actualización automática** | Activar/desactivar la pestaña de actualización automática, URL de la fuente, canal, clave pública Ed25519 en Base64, interruptor para empaquetar el componente auxiliar del actualizador y un botón de un clic **`Generate Ed25519 Keypair`** que escribe `release.key` y `release.pub` en la carpeta elegida y rellena automáticamente `public_key_ed25519`. |
| 6 | **Compilación y TOML** | Ruta al EXE *stub*, ruta opcional al EXE del actualizador (`FLAG_HAS_UPDATER`), ruta de salida `Setup.exe`, nivel de compresión Zstd, comando opcional de firma Authenticode, **vista previa en vivo de solo lectura de `tinpack.toml`** con botón Copiar (`[app]` siempre encabeza limpiamente) y progreso + registro de compilación en segundo plano en tiempo real. |

---

## 4. Vista previa Floating UI integrada en vivo

El panel derecho de vista previa ejecuta el renderizador real `crates/ui` con `egui::Visuals` aislado por ámbito para que una vista previa de interfaz flotante Oscura se muestre limpiamente incluso cuando el aspecto exterior de Studio esté en modo Claro (y viceversa).

### Modos de vista previa
- **Fresh**: simula una instalación en un equipo limpio (`Install`, `Options`).
- **Installed**: simula un producto ya instalado (`Manage`, `Options` y `Backup` / `Update` / `Diff` de forma adaptativa cuando están habilitados en el manifiesto).
- **Orb**: muestra la píldora contraída **`156×64` Aura Orb** en ejecución sobre un escenario con cuadrícula de puntos.

Cualquier función no configurada (como `backup` o `update` desactivados) desaparece inmediatamente de las pantallas de vista previa, coincidiendo con la visibilidad adaptativa en tiempo de ejecución.

---

## 5. Compilación de `Setup.exe` en un clic

Al hacer clic en **`Build Setup.exe`** se ejecuta un hilo en segundo plano conectado mediante un canal `mpsc` para mantener la interfaz fluida:
1. Valida el manifiesto y recopila los archivos de los componentes más los archivos auxiliares (`config_updates`, `db_migrations`, marca/EULA).
2. Opcionalmente incluye `tinpack-updater.exe` en la raíz de instalación y establece `FLAG_HAS_UPDATER`.
3. Crea el archivo de carga útil `tar+zstd` (`build_payload_archive_with_aux`) y lo empaqueta sobre `tinpack-stub.exe` (`pack_single_exe`).
4. Verifica el SHA-256 de salida (`verify_payload_sha256`).
5. Ejecuta el comando externo opcional de firma de código (`run_sign_command`).
6. Transmite líneas de estado y una notificación de finalización directamente dentro de la pestaña **Compilación y TOML**.

---

## 6. Opciones CLI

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
