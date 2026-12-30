<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja">日本語</a></p>

# Design B Floating UI (`crates/ui`)

TinPack ships a pure-Rust **`egui`/`eframe` 0.31** desktop interface (`tinpack-ui`) using the **Design B: Aura Orb & Spatial Sheet** layout. It avoids heavyweight browser runtimes (zero WebView2, zero Electron) and launches straight from the single `Setup.exe` binary.

---

## 1. Visual Architecture

- **Collapsed Aura Orb (`64×64` or `156×64` wide pill)**: Floats unobtrusively on screen while long operations run, showing a rotating orbit arc, progress percentage, and Sealed Tin Pack icon. Clicking expands the sheet; dragging repositions it anywhere inside the primary monitor work area.
- **Expanded Spatial Sheet (`420×468` unified size)**: Fixed `420×468` dimensions across every tab **and** modal (`Diff`, `Log`, `EULA`) so opening *View Changes* or *Logs* never jumps or resizes the window.
- **Locked Bottom Dock**: The bottom pill-track navigation bar stays pinned at a fixed Y-position regardless of tab content height.
- **3-Stage State-Driven Smart Morphing**:
  1. `Interactive` (`Install`, `Options`, `Backup`, `Update`, `Maintenance`, `Modify`, `Uninstall`)
  2. `Running` (progress arc, step status, minimize-to-orb, log viewer)
  3. `Attention` (`Lock`, `Error`, `Done` with launch-and-exit or reboot prompt)

---

## 2. Strict Adaptive Visibility

TinPack never clutters end-user screens with irrelevant controls:

| Installation State | Visible Bottom Dock Tabs | Auto-Backup Toggle |
|---|---|---|
| **Fresh Install** (`existing_receipt == None`) | `[Install \| Options]` | Hidden |
| **Already Installed** (`existing_receipt.is_some()`) | `[Manage \| Options \| Backup? \| Update?]` | Shown when `backup.enabled = true` |

Manifest-level adaptation:
- `config_updates` empty → Config merge toggle & Diff `Config` tab hidden
- `db_migrations` empty → DB migration toggles & Diff `DB` tab hidden
- `services` empty → Port configuration row hidden
- `license_ko` & `license_en` empty → EULA checkbox & modal hidden
- `backup.enabled = false` → `Backup` tab & toggles hidden
- `update.enabled = false` → `Update` tab hidden

---

## 3. Consistent Controls & Native Explorer Picker

- **`folder_card`**: Two-row path layout shared across `Install Folder`, `Data Folder`, and `Backup Folder`. Row 1 holds the muted label and right-aligned outlined `compact_pill_button` action(s) (`Change`, optional `Import`); Row 2 displays a full-width single-line truncated path with full-path hover tooltip — preventing overlap on long directory paths.
- **`segmented_pill_track`**: Shared rounded pill track used consistently across `Options` presets (`Standard | With Service | Minimal`), `Backup` retention (`3 | 5 | 10 | Unlimited`), Diff modal tabs (`Summary | Config | DB`), and the bottom dock.
- **Native Windows Explorer Picker (`rfd::FileDialog`)**: Clicking `Change` opens the native OS folder dialog directly. `with_native_dialog` temporarily drops `HWND_TOPMOST` while Explorer is open and restores it on close so dialogs never hide behind the floating window.
- **Painter-Drawn Window Controls**: Custom circular vector `×`, `—`, and `Pin` buttons avoid missing Unicode glyph boxes across Windows fonts.

---

## 4. Zero-Jargon Guarantee, Themes & Languages

- **Bilingual Live Toggle (`KO / EN`)**: Auto-detects Windows UI locale on startup and lets users switch instantly in the header.
- **Zero Technical Jargon Test**: A unit test in `crates/ui/src/i18n.rs` asserts that end-user strings never leak internal terms (`bsdiff`, `zstd`, `CRC32`, `PE overlay`, etc.).
- **Dynamic System Fonts**: Loads `malgun.ttf` / `segoeui.ttf` (plus bold variants) dynamically at runtime for crisp Korean and Latin typography.
- **Dark / Light / System Themes**: Supports explicit `dark`, `light`, or OS-following `system` mode with opaque RGB surfaces and Win32 `CreateRoundRectRgn` / `SetWindowRgn` rounded clipping to avoid DX12 black corner artifacts.
- **Hardware GPU + Automatic WARP Fallback**: Initializes `wgpu` on the hardware GPU first; if driver initialization fails, automatically retries on Microsoft WARP software rendering (`--force-warp` or `TINPACK_FORCE_WARP=1` forces WARP explicitly).

---

## 5. Automated Visual Capture (`--capture-dir`)

For documentation, QA, and CI visual verification, `tinpack-stub.exe` includes a built-in framebuffer screenshot sequencer:

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

Each run stages 6 curated screens (`ui_install.png`, `ui_options.png`, `ui_manage.png`, `ui_backup.png`, `ui_update.png`, `ui_diff.png`) plus the collapsed `156×64` floating Aura Orb (`ui_orb.png`), captures crisp lossless PNGs via `egui::ViewportCommand::Screenshot`, and exits cleanly.
