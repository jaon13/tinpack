<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko">한국어</a> · <strong>Español</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja">日本語</a></p>

# Interfaz flotante Design B (`crates/ui`)

TinPack incluye una interfaz de escritorio en **Rust puro con `egui`/`eframe` 0.31** (`tinpack-ui`) basada en el diseño **Design B: Aura Orb & Spatial Sheet**. Evita entornos de ejecución de navegador pesados (cero WebView2, cero Electron) y se inicia directamente desde el único binario `Setup.exe`.

---

## 1. Arquitectura visual

- **Aura Orb contraído (`64×64` o píldora ancha `156×64`)**: flota de manera discreta en pantalla mientras se ejecutan operaciones largas, mostrando un arco orbital giratorio, el porcentaje de progreso y el icono Sealed Tin Pack. Al hacer clic se expande la lámina; al arrastrarlo se recoloca en cualquier punto dentro del área de trabajo del monitor principal.
- **Spatial Sheet expandido (`420×468`, tamaño unificado)**: dimensiones fijas de `420×468` en todas las pestañas **y** ventanas modales (`Diff`, `Log`, `EULA`), de modo que abrir *Ver cambios* o *Registros* nunca salta ni cambia el tamaño de la ventana.
- **Barra inferior fija (*Locked Bottom Dock*)**: la barra de navegación inferior en formato de píldoras permanece fijada en una posición Y constante sin importar la altura del contenido de cada pestaña.
- **Transformación inteligente en 3 etapas según estado**:
  1. `Interactive` (`Install`, `Options`, `Backup`, `Update`, `Maintenance`, `Modify`, `Uninstall`)
  2. `Running` (arco de progreso, estado del paso, minimizar a orbe, visor de registros)
  3. `Attention` (`Lock`, `Error`, `Done` con opción de iniciar y salir o solicitud de reinicio)

---

## 2. Visibilidad estrictamente adaptativa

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

## 3. Controles coherentes y selector nativo del Explorador

- **`folder_card`**: diseño de ruta en dos filas compartido entre `Install Folder`, `Data Folder` y `Backup Folder`. La fila 1 contiene la etiqueta atenuada y las acciones `compact_pill_button` con contorno alineadas a la derecha (`Change`, y opcionalmente `Import`); la fila 2 muestra una ruta de ancho completo en una sola línea truncada con información sobre herramientas (*tooltip*) de la ruta completa al pasar el cursor — evitando superposiciones en rutas de directorio largas.
- **`segmented_pill_track`**: carril redondeado compartido usado de forma coherente en los ajustes preestablecidos de `Options` (`Standard | With Service | Minimal`), la retención de `Backup` (`3 | 5 | 10 | Unlimited`), las pestañas del modal Diff (`Summary | Config | DB`) y la barra inferior.
- **Selector nativo del Explorador de Windows (`rfd::FileDialog`)**: hacer clic en `Change` abre directamente el cuadro de diálogo de carpetas nativo del sistema operativo. `with_native_dialog` desactiva temporalmente `HWND_TOPMOST` mientras el Explorador está abierto y lo restaura al cerrar para que los cuadros de diálogo nunca queden ocultos detrás de la ventana flotante.
- **Controles de ventana dibujados vectorialmente**: los botones circulares vectoriales personalizados `×`, `—` y `Pin` evitan glifos Unicode faltantes en distintas fuentes de Windows.

---

## 4. Garantía sin jerga técnica, temas e idiomas

- **Cambio bilingüe en vivo (`KO / EN`)**: detecta automáticamente la configuración regional de Windows al iniciar y permite al usuario cambiar instantáneamente desde el encabezado.
- **Prueba de cero jerga técnica**: una prueba unitaria en `crates/ui/src/i18n.rs` verifica que las cadenas visibles para el usuario final nunca filtren términos internos (`bsdiff`, `zstd`, `CRC32`, `PE overlay`, etc.).
- **Fuentes dinámicas del sistema**: carga dinámicamente `malgun.ttf` / `segoeui.ttf` (más sus variantes en negrita) en tiempo de ejecución para ofrecer tipografía nítida en coreano y caracteres latinos.
- **Temas Oscuro / Claro / Sistema**: admite los modos explícitos `dark`, `light` o `system` (que sigue al SO) con superficies RGB opacas y recorte redondeado Win32 `CreateRoundRectRgn` / `SetWindowRgn` para evitar esquinas negras de DX12.
- **GPU por hardware + respaldo automático WARP**: inicializa `wgpu` primero en la GPU de hardware; si falla la inicialización del controlador, reintenta automáticamente con renderizado por software Microsoft WARP (`--force-warp` o `TINPACK_FORCE_WARP=1` fuerzan WARP explícitamente).

---

## 5. Captura visual automatizada (`--capture-dir`)

Para documentación, QA y verificación visual en CI, `tinpack-stub.exe` incluye un secuenciador integrado de capturas de pantalla desde el *framebuffer*:

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

Cada ejecución prepara 6 pantallas seleccionadas (`ui_install.png`, `ui_options.png`, `ui_manage.png`, `ui_backup.png`, `ui_update.png`, `ui_diff.png`) más el Aura Orb flotante contraído de `156×64` (`ui_orb.png`), captura archivos PNG nítidos sin pérdida mediante `egui::ViewportCommand::Screenshot` y sale limpiamente.
