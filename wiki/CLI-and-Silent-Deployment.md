<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ja">日本語</a></p>

# CLI and Silent Deployment

TinPack separates authoring (`tinpack.exe`) from installation/maintenance runtime (`tinpack-stub.exe` / packed `Setup.exe`).

---

## 1. Packer CLI (`tinpack.exe`)

| Command | Description |
|---|---|
| `tinpack init --dir <DIR> --name <NAME>` | Generate a starter `tinpack.toml` manifest |
| `tinpack validate --manifest <FILE>` | Parse and validate manifest rules, versions, and duplicate IDs |
| `tinpack schema [--out <FILE>]` | Print or save JSON Schema generated via `schemars` |
| `tinpack build --manifest <FILE> --stub <EXE> --out <EXE> [--level 6] [--skip-uninstall-stub] [--sign-cmd <CMD>]` | Pack single-EXE installer with optional external signing |
| `tinpack inspect <SETUP_EXE> [--json]` | Inspect PE overlay footer, manifest summary, and payload SHA-256 |

---

## 2. Installer & Maintenance Runtime (`Setup.exe` / `tinpack-stub.exe`)

| Flag | Description |
|---|---|
| `/S`, `-q`, `--quiet` | Run silently without interactive UI |
| `--dir <PATH>` | Override installation directory |
| `--scope <per_user\|per_machine>` | Override install scope |
| `--components <a,b,c>` | Comma-separated optional component IDs |
| `--set <KEY=VAL>` | Override wizard answer (repeatable) |
| `--answers <FILE>` | Load answers from `.toml` or `.json` file |
| `--dry-run` | Print planned execution steps without modifying disk |
| `--diff` | Print unified file/config/DB `ChangePreview` diff |
| `--modify` | Modify installed components without upgrade version gate |
| `--repair` | Verify installed files against receipt hashes and repair mismatches |
| `--uninstall` | Uninstall existing installation (standalone stub defaults to uninstall) |
| `--allow-downgrade` | Allow installing an older version over a newer version |
| `--close-apps` | Gracefully close apps locking target files via Windows Restart Manager |
| `--backup` | Create a manual `.tpbak` snapshot |
| `--backup-dir <PATH>` | Override snapshot storage directory |
| `--backup-tag <TAG>` | Attach label to manual snapshot (default: `manual`) |
| `--backup-lock` | Lock manual snapshot against retention pruning |
| `--restore <ID_OR_PATH>` | Restore from snapshot ID or `.tpbak` file path |
| `--no-auto-backup` | Skip automatic pre-upgrade / pre-uninstall snapshot |
| `--log <PATH>` | Custom JSONL log file path |
| `--json-progress` | Emit structured NDJSON progress/result events to stdout |
| `--ui-demo` | Launch Design B UI preview (fresh install, no disk writes) |
| `--ui-demo-installed` | Launch Design B UI preview (already-installed state) |
| `--theme <dark\|light\|system>` | Override UI theme in demo mode |
| `--lang <ko\|en>` | Override UI locale in demo mode |
| `--force-warp` | Force Microsoft WARP software renderer for the UI |
| `--smoke-exit-ms <MS>` | Auto-close UI after specified milliseconds |
| `--capture-dir <DIR>` | Capture 6 curated RGB PNG screenshots and exit |

---

## 3. Silent Deployment Examples

```powershell
# Preview exact changes before deploying to a production PC
.\MyProduct-Setup-1.4.0.exe --diff --dir "C:\Apps\MyProduct"

# Dry-run plan check
.\MyProduct-Setup-1.4.0.exe --dry-run --scope per_machine --dir "C:\Program Files\MyProduct"

# Unattended install with JSON answers and Restart Manager close-apps
.\MyProduct-Setup-1.4.0.exe /S `
  --dir "C:\Program Files\MyProduct" `
  --answers .\deploy-answers.json `
  --close-apps `
  --json-progress `
  --log "C:\Logs\myproduct-install.jsonl"
```

---

## 4. MSI-Compatible Exit Codes

TinPack exits with standard Windows Installer codes via `std::process::exit` so SCCM, Intune, Ansible, and custom automation scripts handle outcomes accurately:

| Code | Constant | Meaning |
|---:|---|---|
| `0` | `SUCCESS` | Completed cleanly |
| `1602` | `USER_CANCELLED` | Cancelled by user |
| `1603` | `FATAL_ERROR` | Fatal error (journal rolled back where possible) |
| `1618` | `ANOTHER_INSTALL_IN_PROGRESS` | Single-instance mutex held by another installer process |
| `1638` | `HIGHER_VERSION_INSTALLED` | Newer version present (override with `--allow-downgrade`) |
| `3010` | `SUCCESS_REBOOT_REQUIRED` | Succeeded; Windows restart required to finish |
