<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja">日本語</a></p>

# TinPack Studio

**TinPack Studio** (`tinpack-studio.exe`, `crates/studio`) is the pure-Rust visual GUI builder for authoring `tinpack.toml`, previewing your installer live inside an embedded **Design B (Aura Orb & Spatial Sheet)** stage, generating Ed25519 release signing keys, and building a single self-extracting `Setup.exe` in one click.

It runs as a resizable `1220×760` desktop window (minimum `1040×660`) with the Sealed Tin Pack app icon, hardware `wgpu` rendering, and automatic **Microsoft WARP** software fallback.

---

## 1. Visual Preview

| App & Branding (Dark) | Auto-Update (Light) |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_branding.png" width="460" alt="TinPack Studio Branding Dark" /><br /><sub>Edit app name, version, accent swatches, and theme with live Design B preview.</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/light/studio_update.png" width="460" alt="TinPack Studio Update Light" /><br /><sub>Configure update feed, channel, and generate Ed25519 signing keys in one click.</sub> |
| **Backup (`.tpbak`) (Dark)** | **Build & TOML (Dark)** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_backup.png" width="460" alt="TinPack Studio Backup Dark" /><br /><sub>Toggle `.tpbak` snapshots, auto-backup triggers, and retention limits.</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_build.png" width="460" alt="TinPack Studio Build Dark" /><br /><sub>Inspect generated `tinpack.toml` and build `Setup.exe` with live progress logs.</sub> |

---

## 2. Build Your First `Setup.exe` in 4 Easy Steps

1. **Fill App Info & Look (`App & Branding`)**: Enter your product name, App ID, version, publisher, accent color, and theme — the live Design B preview on the right updates immediately.
2. **Pick Files & Optional Features**: In **`Files & Components`**, browse to your payload folder. Optionally add safe config merges or SQLite migrations (**`Config & DB`**), turn on `.tpbak` snapshots (**`Backup`**), or configure signed updates with one-click **`Generate Ed25519 Keypair`** (**`Auto-Update`**).
3. **Verify the End-User UI Live**: Switch the right-hand preview between **`Fresh`**, **`Installed`**, and **`Orb`** to see exactly what users will get. Any feature you leave off stays automatically hidden.
4. **Build in One Click (`Build & TOML`)**: Confirm the green **`Valid`** pill in the top bar, review or copy the generated `tinpack.toml`, choose your output `Setup.exe` path, and click **`Build Setup.exe`**.

---

## 3. Layout & Top Bar

- **Top Toolbar**: `New`, `Open`, `Save`, `Save As`, a live **`Valid` / `Invalid` hover pill** showing validation errors, live **`KO / EN`** switcher, **`Dark / Light`** chrome toggle, and the primary **`Build Setup.exe`** CTA.
- **Left Sidebar (`172px`)**: Switches between the 6 editor tabs.
- **Center Editor**: Scrollable form panels with aligned 2-column controls and native Windows Explorer browse dialogs (`rfd`).
- **Right Live Preview Pane (`448px`)**: Embeds the actual `tinpack-ui` Design B renderer in safe `embedded_preview` mode (window dragging/closing/launching actions are disabled inside Studio).

---

## 4. Six Editor Tabs

| # | Tab | Key Settings |
|---|---|---|
| 1 | **App & Branding** | App ID, name, SemVer version, publisher, launch EXE, 6 preset accent swatches + hex picker, manifest theme, default locale, UI mode (`Floating Pod` / `Classic`), `always_on_top`, `auto_collapse_on_run`, KO/EN EULA file paths. |
| 2 | **Files & Components** | Install scope mode, default scope, required disk space (MB), and dynamic `[[components]]` list (add/remove, ID, KO/EN names, source folder picker, required & default-selected flags). |
| 3 | **Config & DB** | Dynamic `[[config_updates]]` (`json`, `yaml`, `toml`, `ini`, `xml`) and `[[db_migrations]]` (`sqlite`, `external`) entries with target path, source file/folder pickers. |
| 4 | **Backup (`.tpbak`)** | Enable/disable backup feature, auto-backup before upgrade/uninstall, include database toggle, backup store folder, max snapshots retention (`All` or N), and toggles controlling whether end users can change store dir / retention in the UI. |
| 5 | **Auto-Update** | Enable/disable auto-update tab, feed URL, channel, Base64 Ed25519 public key, updater sidecar bundling toggle, and a one-click **`Generate Ed25519 Keypair`** button that writes `release.key` & `release.pub` into a chosen folder and auto-fills `public_key_ed25519`. |
| 6 | **Build & TOML** | Stub EXE path, optional Updater EXE path (`FLAG_HAS_UPDATER`), output `Setup.exe` path, Zstd compression level, optional Authenticode sign command, live read-only **`tinpack.toml` preview** with Copy button (`[app]` always leads cleanly), and streaming background build progress + log output. |

---

## 5. Live Embedded Design B Preview

The right-hand preview pane runs the real `crates/ui` renderer with isolated scoped `egui::Visuals` so a Dark Design B preview renders cleanly even when Studio's outer chrome is set to Light (and vice versa).

### Preview Modes
- **Fresh**: Simulates a clean machine install (`Install`, `Options`).
- **Installed**: Simulates an already-installed product (`Manage`, `Options`, and `Backup` / `Update` / `Diff` adaptively when enabled in the manifest).
- **Orb**: Renders the collapsed **`156×64` Aura Orb** running pill on a dot-grid stage.

Any unconfigured feature (such as `backup` or `update` disabled) immediately disappears from the preview screens, matching runtime adaptive visibility.

---

## 6. One-Click `Setup.exe` Build

Clicking **`Build Setup.exe`** runs a background thread connected via an `mpsc` channel so the UI remains responsive:
1. Validates the manifest and collects component files plus auxiliary files (`config_updates`, `db_migrations`, branding/EULA).
2. Optionally bundles `tinpack-updater.exe` into the install root and sets `FLAG_HAS_UPDATER`.
3. Builds the `tar+zstd` payload archive (`build_payload_archive_with_aux`) and packs it onto `tinpack-stub.exe` (`pack_single_exe`).
4. Verifies the output SHA-256 (`verify_payload_sha256`).
5. Runs the optional external code-signing command (`run_sign_command`).
6. Streams status lines and completion toast directly inside the **Build & TOML** tab.

---

## 7. CLI Flags

```powershell
tinpack-studio.exe `
  --open .\my-app\tinpack.toml `
  --theme dark `
  --lang en
```

| Flag | Default | Description |
|---|---|---|
| `--open <PATH>` | *(demo manifest)* | Open an existing `tinpack.toml` file on launch. |
| `--theme <dark\|light\|system>` | `dark` | Initial outer Studio chrome theme. |
| `--lang <ko\|en>` | `ko` | Initial Studio UI locale (also seeds the demo manifest's `default_locale`). |
| `--force-warp` | `false` | Force software Microsoft WARP rendering instead of hardware GPU (also enabled by `TINPACK_FORCE_WARP=1`). |
| `--smoke-exit-ms <MS>` | *(none)* | Auto-exit cleanly after `N` milliseconds (automated smoke testing). |
| `--capture-dir <DIR>` | *(none)* | Capture 4 lossless PNG screenshots (`studio_branding.png`, `studio_backup.png`, `studio_update.png`, `studio_build.png`) into `<DIR>` and exit cleanly. |

### Example Screenshot Capture
```powershell
tinpack-studio.exe --lang en --theme dark --force-warp --capture-dir .\docs\screenshots\studio\en\dark
tinpack-studio.exe --lang ko --theme light --force-warp --capture-dir .\docs\screenshots\studio\ko\light
```
