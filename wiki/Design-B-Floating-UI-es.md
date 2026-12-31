<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja">日本語</a></p>

# Interfaz flotante Design B (`crates/ui`)

TinPack incluye una interfaz de escritorio en **Rust puro con `egui`/`eframe` 0.31** (`tinpack-ui`) basada en el diseño **Design B: Aura Orb & Spatial Sheet**. Se inicia directamente desde el único binario `Setup.exe` con **cero dependencias externas en tiempo de ejecución** (sin WebView2, sin Electron y sin VC++ Redistributable).

---

## 1. Galería de capturas de pantalla

### Tema oscuro (las 7 pantallas)

| Instalación (limpia) | Aura Orb flotante (`156×64`) |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_install.png" width="320" alt="Pantalla de instalación de TinPack (Oscuro)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_orb.png" width="180" alt="Aura Orb flotante de TinPack (Oscuro)" /> |
| **Opciones** | **Administrar (ya instalado)** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_options.png" width="320" alt="Pantalla de opciones de TinPack (Oscuro)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_manage.png" width="320" alt="Pantalla de administración de TinPack (Oscuro)" /> |
| **Copia de seguridad Time-Machine / instantánea (`.tpbak`)** | **Actualización** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_backup.png" width="320" alt="Pantalla de copia de seguridad de TinPack (Oscuro)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_update.png" width="320" alt="Pantalla de actualización de TinPack (Oscuro)" /> |
| **Vista previa de cambios (Pre-Flight Diff)** | |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_diff.png" width="320" alt="Modal Pre-Flight Diff de TinPack (Oscuro)" /> | |

### Vista previa del tema claro

| Instalación (Claro) | Copia de seguridad (Claro) | Vista previa de cambios (Claro) |
| :---: | :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_install.png" width="260" alt="Pantalla de instalación de TinPack (Claro)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_backup.png" width="260" alt="Pantalla de copia de seguridad de TinPack (Claro)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_diff.png" width="260" alt="Modal Pre-Flight Diff de TinPack (Claro)" /> |

---

## 2. Guía sencilla paso a paso

### A. Instalación por primera vez
1. **Abre `Setup.exe`**: TinPack muestra la pantalla clara `[Install | Options]` junto con el espacio libre en tiempo real de la unidad de destino.
2. **Elige una carpeta**: Haz clic en **`Change`** para seleccionar tu carpeta de instalación mediante el cuadro de diálogo nativo del Explorador de Windows (TinPack se aparta automáticamente para que el Explorador nunca quede oculto detrás).
3. **Ajusta las opciones (opcional)**: Abre la pestaña **`Options`** para elegir un ajuste preestablecido o activar componentes opcionales.
4. **Inicia y sigue trabajando**: Acepta los términos (si están configurados) y haz clic en **`Install`**. La ventana se contrae automáticamente al **Aura Orb flotante de `156×64`** mostrando el progreso — arrástralo a cualquier lugar donde no moleste mientras sigues trabajando, o haz clic en él para expandirlo.
5. **Inicia la aplicación**: Al finalizar, haz clic en **`Launch`** para abrir la aplicación y cerrar el instalador de forma limpia.

### B. Administración y actualizaciones seguras (después de instalar)
1. **Vuelve a abrir `Setup.exe` (o ábrelo desde Aplicaciones de Windows)**: La barra inferior cambia automáticamente a **`[Manage | Options | Backup | Update]`** (`Install` desaparece).
2. **Revisa los cambios primero**: En la pestaña **`Update`**, haz clic en **`View Changes`** para abrir el modal Diff de 3 pestañas (`Summary | Config | DB`) y revisar cada archivo, ajuste y cambio de base de datos antes de tocar el disco.
3. **Actualiza con seguridad**: Haz clic en **`Update`**. Cuando la copia de seguridad está activada, TinPack crea automáticamente una copia de seguridad Time-Machine / instantánea `.tpbak` antes de aplicar los cambios.

### C. Copia de seguridad Time-Machine / instantánea y restauración (`.tpbak`)
1. **Guarda un punto de restauración**: Abre **`Backup`**, escribe una nota breve (por ejemplo, `before-upgrade`) y haz clic en **`Save`**.
2. **Protege las instantáneas importantes**: Activa el icono de candado en cualquier punto de restauración clave para que los límites automáticos de retención (`3 | 5 | 10 | Unlimited`) nunca lo eliminen.
3. **Restaura con seguridad**: Haz clic en **`Restore`** para volver a una copia anterior. TinPack guarda primero tu estado actual para que incluso una restauración pueda deshacerse.
4. **Mueve entre PC**: Usa **`Export`** / **`Import`** para guardar o cargar archivos de copia de seguridad Time-Machine / instantánea `.tpbak` sin conexión.

### D. Controles de ventana y consejos de vista previa en vivo
- **Asa de arrastre (barra superior central)**: Arrastra la ventana o el Orb contraído a cualquier punto del monitor principal.
- **`KO / EN`**: Cambia al instante el idioma de la interfaz desde el encabezado.
- **`Pin`**: Mantén la ventana flotante siempre encima de otras aplicaciones (o desactívalo para que se comporte como una ventana normal).
- **`—` (Minimizar a Orb)**: Contrae la ventana al compacto Aura Orb de `156×64` en cualquier momento.
- **`×` (Cerrar)**: Sal del instalador de forma segura.
- **Pruébalo sin tocar el disco**:
  ```powershell
  tinpack-stub.exe --ui-demo            # Fresh install preview
  tinpack-stub.exe --ui-demo-installed  # Installed app preview (Manage / Backup / Update)
  ```

---

## 3. Arquitectura visual y transformación inteligente

- **Aura Orb contraído (`64×64` o píldora ancha `156×64`)**: muestra un arco orbital giratorio, el porcentaje de progreso y el icono Sealed Tin Pack durante operaciones largas.
- **Spatial Sheet expandido (`420×468`, tamaño unificado)**: dimensiones fijas en todas las pestañas **y** ventanas modales (`Diff`, `Log`, `EULA`), de modo que abrir *View Changes* o *Logs* nunca salta ni cambia el tamaño de la ventana.
- **Barra inferior fija (*Locked Bottom Dock*)**: la barra de navegación inferior en formato de píldoras permanece fijada en una posición Y constante sin importar la altura del contenido de cada pestaña.
- **Transformación inteligente en 3 etapas según estado**: `Interactive` (`Install`, `Options`, `Backup`, `Update`, `Manage`, `Modify`, `Uninstall`) → `Running` (contracción a Orb, estado del paso, visor de registros) → `Attention` (`Lock`, `Error`, `Done` con opción de iniciar y salir o solicitud de reinicio).

---

## 4. Visibilidad estrictamente adaptativa

TinPack nunca satura las pantallas del usuario final con controles irrelevantes:

| Estado de instalación | Pestañas visibles en la barra inferior | Interruptor de copia automática |
|---|---|---|
| **Instalación limpia** (`existing_receipt == None`) | `[Install \| Options]` | Oculto |
| **Ya instalado** (`existing_receipt.is_some()`) | `[Manage \| Options \| Backup? \| Update?]` | Visible cuando `backup.enabled = true` |

Adaptación según manifiesto:
- `config_updates` vacío → se ocultan el interruptor de fusión de configuración y la pestaña `Config` del Diff
- `db_migrations` vacío → se ocultan los interruptores de migración de DB y la pestaña `DB` del Diff
- `services` vacío → se oculta la fila de configuración de puertos
- `license_ko` y `license_en` vacíos → se ocultan la casilla y el modal de EULA
- `backup.enabled = false` → se ocultan la pestaña `Backup` y sus interruptores
- `update.enabled = false` → se oculta la pestaña `Update`

---

## 5. Controles coherentes, temas y accesibilidad

- **`folder_card`**: diseño de ruta en dos filas compartido entre `Install Folder`, `Data Folder` y `Backup Folder`. La fila 1 contiene la etiqueta atenuada y los botones con contorno alineados a la derecha (`Change`, y opcionalmente `Import`); la fila 2 muestra una ruta de ancho completo en una sola línea truncada con información sobre herramientas (*tooltip*) de la ruta completa al pasar el cursor.
- **`segmented_pill_track`**: carril redondeado compartido usado en los ajustes preestablecidos de `Options`, la retención de `Backup` (`3 | 5 | 10 | Unlimited`), las pestañas del modal Diff (`Summary | Config | DB`) y la barra inferior.
- **Selector nativo del Explorador de Windows (`rfd::FileDialog`)**: `with_native_dialog` desactiva temporalmente `HWND_TOPMOST` mientras el Explorador está abierto y lo restaura al cerrar.
- **Controles de ventana dibujados vectorialmente**: los botones circulares vectoriales personalizados `×`, `—` y `Pin` evitan glifos Unicode faltantes en distintas fuentes de Windows.
- **Garantía sin jerga técnica**: una prueba unitaria en `crates/ui/src/i18n.rs` verifica que las cadenas visibles para el usuario final nunca filtren términos internos (`bsdiff`, `zstd`, `CRC32`, `PE overlay`, etc.).
- **Fuentes dinámicas del sistema**: carga dinámicamente `malgun.ttf` / `segoeui.ttf` (más sus variantes en negrita) en tiempo de ejecución para ofrecer tipografía nítida en coreano y caracteres latinos.
- **Temas Oscuro / Claro / Sistema**: admite los modos explícitos `dark`, `light` o `system` (que sigue al SO) con superficies RGB opacas y recorte redondeado Win32 `CreateRoundRectRgn` / `SetWindowRgn` para evitar esquinas negras de DX12.
- **GPU por hardware + respaldo automático WARP**: inicializa `wgpu` primero en la GPU de hardware y recurre automáticamente al renderizado por software Microsoft WARP (`--force-warp` o `TINPACK_FORCE_WARP=1`).

---

## 6. Captura visual automatizada (`--capture-dir`)

Para documentación, QA y verificación visual en CI, `tinpack-stub.exe` incluye un secuenciador integrado de capturas de pantalla desde el *framebuffer*:

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

Cada ejecución prepara 6 pantallas seleccionadas (`ui_install.png`, `ui_options.png`, `ui_manage.png`, `ui_backup.png`, `ui_update.png`, `ui_diff.png`) más el Aura Orb flotante contraído de `156×64` (`ui_orb.png`), captura archivos PNG nítidos sin pérdida mediante `egui::ViewportCommand::Screenshot` y sale limpiamente.
