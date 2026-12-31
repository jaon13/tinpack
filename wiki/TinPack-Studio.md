<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja">日本語</a></p>

# TinPack Studio

**TinPack Studio** (`tinpack-studio.exe`, `crates/studio`) is the pure-Rust visual GUI builder for authoring `tinpack.toml`, previewing your installer live inside an embedded **Floating UI (Aura Orb & Spatial Sheet)** stage, generating Ed25519 release signing keys, and building a single self-extracting `Setup.exe` in one click.

It runs as a resizable `1220×760` desktop window (minimum `1040×660`) with the Sealed Tin Pack app icon, hardware `wgpu` rendering, and automatic **Microsoft WARP** software fallback.

---

## 1. Visual Manual Walkthrough

Follow the numbered orange callouts below to create your first `Setup.exe` in minutes.

### A. App & Branding (`App & Branding` Tab)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_branding_manual.png" width="880" alt="TinPack Studio App & Branding annotated manual" />
</p>

- **① File Toolbar (`New / Open / Save / Save As`)**: Create a new manifest, open an existing `tinpack.toml`, or save your changes.
- **② 6 Editor Tabs Sidebar**: Move top-to-bottom through `App & Branding` → `Files & Components` → `Config & DB` → `Backup (.tpbak)` → `Auto-Update` → `Build & TOML`.
- **③ Application Identity**: Fill in your unique **App ID** (reverse-domain format such as `com.example.myapp`), **Name**, **Version** (SemVer), **Publisher**, and **Launch EXE**.
- **④ Appearance & Behavior**: Pick an accent color swatch (or hex code), default **Theme** (`system` / `dark` / `light`), **Default Locale** (`ko` / `en`), **UI Mode** (`Floating Pod` / `Classic`), and toggles like **Always on top** and **Auto-collapse on run**.
- **⑤ Live Floating UI Preview**: See every edit reflected in real time without building. Toggle between **`Fresh`**, **`Installed`**, and **`Orb`** modes at the top.
- **⑥ Status, Language, Theme & Build**: Check the green **`• Valid`** pill (hover to inspect any validation issues), toggle **`KO / EN`** and **`Dark / Light`** Studio chrome, or jump straight into **`Build Setup.exe`**.

---

### B. Time-Machine Backup (`Backup (.tpbak)` Tab)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_backup_manual.png" width="880" alt="TinPack Studio Backup annotated manual" />
</p>

- **① Backup Enable & Auto Triggers**: Turn **`.tpbak` backup** on or off. When enabled, choose whether to save automatic snapshots **before upgrade**, **before uninstall**, and whether to **include database files**.
- **② Storage Folder & Retention Limit**: Set the default backup folder template (for example `${scope_program_data}\${app_id}\backups`) and choose how many snapshots to keep (`3` / `5` / `10` / `All`).
- **③ End-User UI Permissions**: Decide whether end users are allowed to change the backup folder or retention count inside the installer UI.
- **④ Live `Installed → Backup` Preview**: Verify exactly how users will save named restore points, lock important snapshots, compare diffs, restore, or export/import `.tpbak` files offline.

---

### C. Signed Delta Auto-Update (`Auto-Update` Tab)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_update_manual.png" width="880" alt="TinPack Studio Auto-Update annotated manual" />
</p>

- **① Feed URL & Channel**: Enable the **Update** tab, enter your static release feed URL (`HTTPS`, `\\UNC`, `file://`, or local folder), and select a release channel such as `stable`.
- **② Ed25519 Signing Key & Sidecar Bundling**: Paste your Base64 public key — or click **`Generate Ed25519 Keypair`** to create `release.key` / `release.pub` in a folder and auto-fill the public key. Keep **Bundle updater sidecar** checked to include `tinpack-updater.exe`.
- **③ Installed-State Sub-Screen Switcher**: Jump between **`Manage`**, **`Options`**, **`Backup`**, **`Update`**, and **`Diff`** to inspect every screen an existing user sees.
- **④ Live `Installed → Update` Preview**: Confirm the update card, **`View Changes`** button, pre-update auto-backup switch, and offline local installer check link.

---

### D. Packaging & One-Click Build (`Build & TOML` Tab)

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_build_manual.png" width="880" alt="TinPack Studio Build & TOML annotated manual" />
</p>

- **① Packaging Settings**: Browse to your **`Stub EXE`** (`tinpack-stub.exe`), optional **`Updater EXE`** (`tinpack-updater.exe`), and output **`Setup.exe`** path. Adjust the **Zstd compression level** and optionally add an external Authenticode signing command.
- **② Live `tinpack.toml` Preview & Copy**: Inspect the exact manifest that will be packed and click **`Copy`** to share or commit it to Git.
- **③ Build Log**: Watch live background build steps, SHA-256 verification, and completion or error messages here.
- **④ Floating `Orb` Preview**: Switch to **`Orb`** to verify the collapsed **`156×64`** progress pill shown while users install or update.
- **⑤ One-Click `Build Setup.exe`**: Click to validate, pack, and verify your single self-extracting `Setup.exe`.

---

## 2. Layout & Top Bar

- **Top Toolbar**: `New`, `Open`, `Save`, `Save As`, a live **`Valid` / `Invalid` hover pill** showing validation errors, live **`KO / EN`** switcher, **`Dark / Light`** chrome toggle, and the primary **`Build Setup.exe`** CTA.
- **Left Sidebar (`172px`)**: Switches between the 6 editor tabs.
- **Center Editor**: Scrollable form panels with aligned 2-column controls and native Windows Explorer browse dialogs (`rfd`).
- **Right Live Preview Pane (`448px`)**: Embeds the actual `tinpack-ui` Floating UI renderer in safe `embedded_preview` mode (window dragging/closing/launching actions are disabled inside Studio).

---

## 3. Six Editor Tabs

| # | Tab | Key Settings |
|---|---|---|
| 1 | **App & Branding** | App ID, name, SemVer version, publisher, launch EXE, 6 preset accent swatches + hex picker, manifest theme, default locale, UI mode (`Floating Pod` / `Classic`), `always_on_top`, `auto_collapse_on_run`, KO/EN EULA file paths. |
| 2 | **Files & Components** | Install scope mode, default scope, required disk space (MB), and dynamic `[[components]]` list (add/remove, ID, KO/EN names, source folder picker, required & default-selected flags). |
| 3 | **Config & DB** | Dynamic `[[config_updates]]` (`json`, `yaml`, `toml`, `ini`, `xml`) and `[[db_migrations]]` (`sqlite`, `external`) entries with target path, source file/folder pickers. |
| 4 | **Backup (`.tpbak`)** | Enable/disable backup feature, auto-backup before upgrade/uninstall, include database toggle, backup store folder, max snapshots retention (`All` or N), and toggles controlling whether end users can change store dir / retention in the UI. |
| 5 | **Auto-Update** | Enable/disable auto-update tab, feed URL, channel, Base64 Ed25519 public key, updater sidecar bundling toggle, and a one-click **`Generate Ed25519 Keypair`** button that writes `release.key` & `release.pub` into a chosen folder and auto-fills `public_key_ed25519`. |
| 6 | **Build & TOML** | Stub EXE path, optional Updater EXE path (`FLAG_HAS_UPDATER`), output `Setup.exe` path, Zstd compression level, optional Authenticode sign command, live read-only **`tinpack.toml` preview** with Copy button (`[app]` always leads cleanly), and streaming background build progress + log output. |

---

## 4. Live Embedded Floating UI Preview

The right-hand preview pane runs the real `crates/ui` renderer with isolated scoped `egui::Visuals` so a Dark Floating UI preview renders cleanly even when Studio's outer chrome is set to Light (and vice versa).

### Preview Modes
- **Fresh**: Simulates a clean machine install (`Install`, `Options`).
- **Installed**: Simulates an already-installed product (`Manage`, `Options`, and `Backup` / `Update` / `Diff` adaptively when enabled in the manifest).
- **Orb**: Renders the collapsed **`156×64` Aura Orb** running pill on a dot-grid stage.

Any unconfigured feature (such as `backup` or `update` disabled) immediately disappears from the preview screens, matching runtime adaptive visibility.

---

## 5. One-Click `Setup.exe` Build

Clicking **`Build Setup.exe`** runs a background thread connected via an `mpsc` channel so the UI remains responsive:
1. Validates the manifest and collects component files plus auxiliary files (`config_updates`, `db_migrations`, branding/EULA).
2. Optionally bundles `tinpack-updater.exe` into the install root and sets `FLAG_HAS_UPDATER`.
3. Builds the `tar+zstd` payload archive (`build_payload_archive_with_aux`) and packs it onto `tinpack-stub.exe` (`pack_single_exe`).
4. Verifies the output SHA-256 (`verify_payload_sha256`).
5. Runs the optional external code-signing command (`run_sign_command`).
6. Streams status lines and completion toast directly inside the **Build & TOML** tab.

---

## 6. CLI Flags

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
