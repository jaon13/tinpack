<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja">日本語</a></p>

# Design B Floating UI (`crates/ui`)

TinPack ships a pure-Rust **`egui`/`eframe` 0.31** desktop interface (`tinpack-ui`) using the **Design B: Aura Orb & Spatial Sheet** layout. It launches straight from the single `Setup.exe` binary with **zero external runtime dependencies** (no WebView2, no Electron, no VC++ Redistributable).

---

## 1. Screenshot Gallery

### Dark Theme (All 7 Screens)

| Install (Fresh) | Floating Aura Orb (`156×64`) |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_install.png" width="320" alt="TinPack Install screen (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_orb.png" width="180" alt="TinPack Floating Aura Orb (Dark)" /> |
| **Options** | **Manage (Already Installed)** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_options.png" width="320" alt="TinPack Options screen (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_manage.png" width="320" alt="TinPack Manage screen (Dark)" /> |
| **Time-Machine Backup (`.tpbak`)** | **Update** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_backup.png" width="320" alt="TinPack Backup screen (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_update.png" width="320" alt="TinPack Update screen (Dark)" /> |
| **Pre-Flight Diff Preview** | |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_diff.png" width="320" alt="TinPack Pre-Flight Diff modal (Dark)" /> | |

### Light Theme Preview

| Install (Light) | Backup (Light) | Pre-Flight Diff (Light) |
| :---: | :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_install.png" width="260" alt="TinPack Install screen (Light)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_backup.png" width="260" alt="TinPack Backup screen (Light)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_diff.png" width="260" alt="TinPack Pre-Flight Diff modal (Light)" /> |

---

## 2. Easy Step-by-Step Guide

### A. First-Time Install
1. **Open `Setup.exe`**: TinPack shows the clean `[Install | Options]` screen with live free space on the target drive.
2. **Choose a Folder**: Click **`Change`** to pick your install folder using the native Windows Explorer dialog (TinPack steps aside automatically so Explorer never hides behind it).
3. **Adjust Options (Optional)**: Open the **`Options`** tab to pick a preset or toggle optional components.
4. **Start & Keep Working**: Agree to terms (if configured) and click **`Install`**. The window automatically shrinks into the **`156×64` Floating Aura Orb** showing progress — drag it anywhere out of your way while you keep working, or click it to expand.
5. **Launch**: When finished, click **`Launch`** to open the app and close the installer cleanly.

### B. Managing & Safe Updates (After Install)
1. **Re-open `Setup.exe` (or open from Windows Apps)**: The bottom bar automatically switches to **`[Manage | Options | Backup | Update]`** (`Install` disappears).
2. **Preview Changes First**: In the **`Update`** tab, click **`View Changes`** to open the 3-tab Diff modal (`Summary | Config | DB`) and inspect every file, setting, and database change before touching disk.
3. **Update Safely**: Click **`Update`**. When backup is enabled, TinPack automatically creates a `.tpbak` snapshot before applying changes.

### C. Time-Machine Backup & Restore (`.tpbak`)
1. **Save a Restore Point**: Open **`Backup`**, enter a short note (for example, `before-upgrade`), and click **`Save`**.
2. **Protect Important Snapshots**: Toggle the lock icon on any key restore point so automatic retention limits (`3 | 5 | 10 | Unlimited`) never delete it.
3. **Restore Safely**: Click **`Restore`** to roll back to a previous snapshot. TinPack saves your current state first so even a restore can be undone.
4. **Move Between PCs**: Use **`Export`** / **`Import`** to save or load `.tpbak` snapshot files offline.

### D. Window Controls & Live Preview Tips
- **Drag Handle (top center bar)**: Drag the sheet or collapsed Orb anywhere on the primary monitor.
- **`KO / EN`**: Switch UI language instantly in the header.
- **`Pin`**: Keep the floating window on top of other apps (or unpin to behave like a normal window).
- **`—` (Minimize to Orb)**: Collapse into the compact `156×64` Aura Orb anytime.
- **`×` (Close)**: Exit the installer safely.
- **Try without touching disk**:
  ```powershell
  tinpack-stub.exe --ui-demo            # Fresh install preview
  tinpack-stub.exe --ui-demo-installed  # Installed app preview (Manage / Backup / Update)
  ```

---

## 3. Visual Architecture & Smart Morphing

- **Collapsed Aura Orb (`64×64` or `156×64` wide pill)**: Shows a rotating orbit arc, progress percentage, and Sealed Tin Pack icon during long operations.
- **Expanded Spatial Sheet (`420×468` unified size)**: Fixed dimensions across every tab **and** modal (`Diff`, `Log`, `EULA`) so opening *View Changes* or *Logs* never jumps or resizes the window.
- **Locked Bottom Dock**: The bottom pill-track navigation bar stays pinned at a fixed Y-position regardless of tab content height.
- **3-Stage State-Driven Morphing**: `Interactive` (`Install`, `Options`, `Backup`, `Update`, `Manage`, `Modify`, `Uninstall`) → `Running` (Orb collapse, step status, log viewer) → `Attention` (`Lock`, `Error`, `Done` with launch-and-exit or reboot prompt).

---

## 4. Strict Adaptive Visibility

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

## 5. Consistent Controls, Themes & Accessibility

- **`folder_card`**: Two-row path layout shared across `Install Folder`, `Data Folder`, and `Backup Folder`. Row 1 holds the muted label and right-aligned outlined buttons (`Change`, optional `Import`); Row 2 displays a full-width single-line truncated path with full-path hover tooltip.
- **`segmented_pill_track`**: Shared rounded pill track used across `Options` presets, `Backup` retention (`3 | 5 | 10 | Unlimited`), Diff modal tabs (`Summary | Config | DB`), and the bottom dock.
- **Native Windows Explorer Picker (`rfd::FileDialog`)**: `with_native_dialog` temporarily drops `HWND_TOPMOST` while Explorer is open and restores it on close.
- **Painter-Drawn Window Controls**: Custom circular vector `×`, `—`, and `Pin` buttons avoid missing Unicode glyph boxes across Windows fonts.
- **Zero-Jargon Guarantee**: A unit test in `crates/ui/src/i18n.rs` asserts that end-user strings never leak internal terms (`bsdiff`, `zstd`, `CRC32`, `PE overlay`, etc.).
- **Dynamic System Fonts**: Loads `malgun.ttf` / `segoeui.ttf` (plus bold variants) at runtime for crisp Korean and Latin typography.
- **Dark / Light / System Themes**: Supports explicit `dark`, `light`, or OS-following `system` mode with opaque RGB surfaces and Win32 `CreateRoundRectRgn` / `SetWindowRgn` rounded clipping to avoid DX12 black corner artifacts.
- **Hardware GPU + Automatic WARP Fallback**: Initializes `wgpu` on the hardware GPU first and falls back to Microsoft WARP software rendering (`--force-warp` or `TINPACK_FORCE_WARP=1`).

---

## 6. Automated Visual Capture (`--capture-dir`)

For documentation, QA, and CI visual verification, `tinpack-stub.exe` includes a built-in framebuffer screenshot sequencer:

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

Each run stages 6 curated screens (`ui_install.png`, `ui_options.png`, `ui_manage.png`, `ui_backup.png`, `ui_update.png`, `ui_diff.png`) plus the collapsed `156×64` floating Aura Orb (`ui_orb.png`), captures crisp lossless PNGs via `egui::ViewportCommand::Screenshot`, and exits cleanly.
