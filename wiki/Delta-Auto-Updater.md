<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ja">日本語</a></p>

# Delta Auto-Updater

TinPack ships a complete static-feed, Ed25519-verified, `bsdiff+zstd` delta auto-update pipeline in `crates/update` (`tinpack-update`), exposed through **`tinpack.exe` (`keygen`, `release`, `build --updater`)** and the standalone **`tinpack-updater.exe`** CLI/JSON sidecar runtime.

No dynamic update server or database is required: host static files on HTTPS object storage, a Windows `\\UNC` network share, `file://`, or a local directory.

---

## 1. Release Signing Keys (`tinpack keygen`)

Generate an Ed25519 keypair with the OS cryptographic RNG:

```powershell
tinpack.exe keygen --out .\keys
```

This creates two Base64-encoded key files:
- `keys\release.key` — 32-byte Ed25519 **secret key** (keep offline / in CI secrets; never ship in installers).
- `keys\release.pub` — 32-byte Ed25519 **public key** (embed in `tinpack.toml` under `[update].public_key_ed25519`).

The CLI also prints a ready-to-paste `public_key_ed25519 = "..."` line.

---

## 2. Publishing Signed Releases (`tinpack release`)

Build a signed static release bundle in one command:

```powershell
tinpack.exe release `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --prev-dir .\releases\v1.0.0 `
  --prev-version 1.0.0 `
  --sign-key .\keys\release.key `
  --out .\feed `
  --channel stable `
  --notes-ko "안정성 개선 및 델타 업데이트 지원" `
  --notes-en "Stability improvements and delta update support" `
  --level 6
```

### Key Options
| Flag | Description |
|---|---|
| `--manifest <TOML>` | Path to `tinpack.toml` (defaults to `tinpack.toml`) |
| `--stub <EXE>` | Pre-built `tinpack-stub.exe` runtime |
| `--updater <EXE>` | Optional `tinpack-updater.exe` bundled as `tinpack-updater.exe` with `FLAG_HAS_UPDATER` |
| `--prev-dir <DIR>` / `--prev-version <VER>` | Optional pair; generates a `bsdiff+zstd` delta patch from that previous version |
| `--sign-key <KEY>` | Path to `release.key` for detached Ed25519 signing |
| `--out <DIR>` | Output static feed directory |
| `--channel <NAME>` | Release channel (default: `stable`) |
| `--notes-ko` / `--notes-en` | Localized release notes stored inside `releases.json` |
| `--level <N>` | Zstd compression level (default: `6`) |
| `--sign-cmd <CMD>` | Optional external Authenticode signing command template |

### Generated Static Feed Layout
```text
feed/
├── Setup-1.1.0.exe                         # Single self-extracting installer
├── releases.json                           # Schema v1 static feed metadata
├── releases.json.sig                       # Detached Base64 Ed25519 signature
└── 1.1.0/
    ├── MyProduct-1.1.0-full.tar.zst        # Full fallback archive
    └── delta-1.0.0-to-1.1.0.tar.zst        # Optional bsdiff+zstd delta archive
```

---

## 3. Feed Schema & Ed25519 Signature Verification

`releases.json` (`schema_version = 1`) declares release metadata, release notes, the full archive descriptor, and optional per-version delta descriptors:

```json
{
  "schema_version": 1,
  "app_id": "com.example.myproduct",
  "channel": "stable",
  "latest_version": "1.1.0",
  "published_at_utc": "2027-01-10T06:00:00Z",
  "min_supported_version": "1.0.0",
  "notes_ko": "안정성 개선 및 델타 업데이트 지원",
  "notes_en": "Stability improvements and delta update support",
  "full": {
    "url": "1.1.0/MyProduct-1.1.0-full.tar.zst",
    "sha256": "...",
    "size": 48234496
  },
  "deltas": [
    {
      "from_version": "1.0.0",
      "algo": "bsdiff+zstd",
      "url": "1.1.0/delta-1.0.0-to-1.1.0.tar.zst",
      "sha256": "...",
      "size": 1945600
    }
  ]
}
```

> **Security invariant:** `fetch_verified_feed` verifies the detached Base64 Ed25519 signature (`releases.json.sig`) **before** parsing `releases.json`. Any tampered JSON, wrong signing key, or missing `.sig` file is rejected immediately with `SignatureInvalid`.

---

## 4. `bsdiff+zstd` Delta & Automatic Full Fallback

Every delta archive contains a `delta-manifest.json` recording per-file operations: `added`, `patched`, `deleted`, and `unchanged`.

When staging an update (`stage_update`):
1. TinPack checks `feed.find_delta_for(current_version)` for a matching `bsdiff+zstd` artifact.
2. For each `patched` entry, TinPack verifies the installed base file's SHA-256 against `old_sha256`, applies `bsdiff::patch`, and verifies the output against `new_sha256`.
3. Path traversal attempts (e.g., `../escape.txt`) are rejected with `UnsafePath`.
4. If no delta exists for the installed version, or if any installed base file fails SHA-256 verification (`BaseHashMismatch`), TinPack **automatically falls back to downloading and extracting the signed full archive** (`fell_back_to_full: true`).
5. Protected internal files (such as `tinpack-updater.exe` and `install-receipt.json`) are preserved during updates.

---

## 5. Supported Feed Transports

`FeedSource::parse` accepts any of the following static sources:
- **HTTP / HTTPS**: `https://updates.example.com/myproduct` (or direct link to `.../releases.json`; 4 MiB metadata limit, 512 MiB artifact limit, 120s timeout).
- **Windows UNC share**: `\\nas\share\updates\myproduct`
- **`file://` URI**: `file:///E:/updates/my%20app` or `file://nas/share/updates`
- **Local directory**: `D:\Releases\MyProduct`

### Offline Installer Check (`--installer`)
For air-gapped environments, pass `--installer <Setup.exe>` to `check`, `diff`, or `apply`. `check_installer_exe` inspects the PE overlay footer (`TNPK`) and reads the embedded manifest **without executing** the installer binary.

---

## 6. `tinpack-updater.exe` CLI & JSON Contract

When `--dir` is omitted, `tinpack-updater.exe` defaults to the directory containing `tinpack-updater.exe`. Add `--json` to any command for structured JSON output; errors exit non-zero and print `error: ...` to `stderr`.

### Update Lifecycle Commands

| Command | Flags | Behavior |
|---|---|---|
| `check` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--json` | Verifies feed signature (or PE overlay) and reports whether a newer version is available, mode (`delta`/`full`), byte size, and localized notes. |
| `diff` | `--dir`, `--source` \| `--installer` \| `--snapshot`, `--pubkey`, `--backup-dir`, `--json` | Outputs a unified `ChangePreview` before updating or restoring a snapshot. Defaults to staged metadata if present. |
| `stage` | `--dir`, `--source`, `--pubkey`, `--json` | Downloads, verifies, and extracts the update into `.tinpack-staging/` (prefers delta, falls back to full). JSON output includes `"staged": true` plus `StagedUpdateMeta`. |
| `apply` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--wait-pid`, `--now`, `--relaunch`, `--no-backup`, `--backup-dir`, `--allow-downgrade`, `--json` | Waits for `--wait-pid`, optionally closes locking apps via Restart Manager (`--now`), creates an automatic pre-upgrade `.tpbak` snapshot unless `--no-backup`, performs an atomic `ActionJournal` swap, updates `install-receipt.json`, and optionally relaunches the app. |
| `rollback` | `--dir`, `--backup-dir`, `--json` | Restores the most recent `.tpbak` snapshot from the backup store. |

### Snapshot Backup Subcommands (`tinpack-updater backup`)

All `backup` subcommands accept `--dir`, `--backup-dir`, and `--json`.

| Subcommand | Example |
|---|---|
| `create` | `tinpack-updater.exe backup create --tag "pre-patch" --lock --json` |
| `list` | `tinpack-updater.exe backup list --json` |
| `lock` | `tinpack-updater.exe backup lock <ID> --json` |
| `unlock` | `tinpack-updater.exe backup unlock <ID> --json` |
| `restore` | `tinpack-updater.exe backup restore <ID_OR_TPBAK_FILE> --json` |
| `export` | `tinpack-updater.exe backup export <ID> --out D:\usb --json` |
| `import` | `tinpack-updater.exe backup import D:\usb\snapshot.tpbak --json` |

### End-to-End Update Workflow Example

```powershell
# 1. Check for updates
.\tinpack-updater.exe check --dir "C:\Apps\MyProduct" --json

# 2. Preview file/config/DB changes
.\tinpack-updater.exe diff --dir "C:\Apps\MyProduct" --json

# 3. Stage in the background (delta with automatic full fallback)
.\tinpack-updater.exe stage --dir "C:\Apps\MyProduct" --json

# 4. Close locking processes, auto-backup to .tpbak, swap atomically, and relaunch
.\tinpack-updater.exe apply --dir "C:\Apps\MyProduct" --now --relaunch --json

# 5. If needed, roll back to the previous .tpbak snapshot
.\tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json
```

### Bundling `tinpack-updater.exe` into `Setup.exe`
Pass `--updater` to `tinpack build` (or `tinpack release`):

```powershell
tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --out .\dist\MyProduct-Setup-1.0.0.exe
```

This bundles `tinpack-updater.exe` directly into the installation root and sets `FLAG_HAS_UPDATER` in the 64-byte `TNPK` PE overlay footer. When `manifest.update.enabled` is true, `install-receipt.json` records `update_feed_url`, `update_channel`, and `update_public_key_ed25519` so `tinpack-updater.exe` can run later with zero extra flags.
