<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ja">日本語</a></p>

# Troubleshooting and FAQ

### 1. GUI fails to open or crashes on a VM / headless PC without a GPU driver
TinPack initializes `wgpu` on hardware first and automatically falls back to **Microsoft WARP** software rendering. You can force software rendering explicitly:

```powershell
Setup.exe --force-warp
# or via environment variable:
$env:TINPACK_FORCE_WARP = "1"
.\Setup.exe
```

### 2. Installation fails because another program is locking files
TinPack uses the Windows **Restart Manager** to identify locking processes:
- In the **Floating UI**, the **Lock** screen lists blocking applications with a **Close Apps & Continue** action.
- In **silent CLI mode**, pass `--close-apps`.

### 3. Exit code `1638` ("Higher version installed")
TinPack prevents accidental downgrades when `existing_receipt.version > package.version`. To intentionally roll back via an older installer package, pass `--allow-downgrade` (or use the **Backup** tab's `.tpbak` time-machine restore).

### 4. Exit code `1618` ("Another install is in progress")
`SingleInstanceGuard` detected an active installer mutex for the same `app.id`. Wait for the other installer/updater window to finish before retrying.

### 5. Native Windows Explorer folder picker appeared behind the installer window
In `always_on_top` floating mode, TinPack calls `with_native_dialog` to temporarily drop `HWND_TOPMOST` before invoking `rfd::FileDialog` and restores it immediately after closing. Verify you are on an M3+ build of `tinpack-ui`.

### 6. `.tpbak` restore rejected due to integrity mismatch
Every `.tpbak` archive stores SHA-256 digests for `snapshot.json`, every archived file, and the outer archive. If a file was truncated during transfer or edited manually, TinPack refuses to restore it to protect your installation. Re-export the archive or pick another snapshot.

### 7. Where are installer logs saved?
By default, TinPack writes structured JSONL logs via `default_log_path("tinpack-stub")` under the user's temp/app-data log folder. Override the path explicitly with `--log C:\path\to\install.jsonl`, or click **View Logs** inside the Floating UI's running/error screens.

### 8. Does TinPack require WebView2, .NET, or VC++ Redistributable?
No. Both `tinpack.exe` and `tinpack-stub.exe` (including the Floating UI) are compiled in pure Rust with bundled SQLite (`rusqlite` `bundled` feature). Zero external frameworks are required.
