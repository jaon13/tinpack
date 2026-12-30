<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Troubleshooting-and-FAQ-ja">日本語</a></p>

# 故障排查与常见问题

### 1. 在没有 GPU 驱动的虚拟机 / 无头 PC 上 GUI 无法打开或崩溃
TinPack 会优先在硬件 GPU 上初始化 `wgpu`，失败时自动回退至 **Microsoft WARP** 软件渲染。你也可以显式强制使用软件渲染：

```powershell
Setup.exe --force-warp
# or via environment variable:
$env:TINPACK_FORCE_WARP = "1"
.\Setup.exe
```

### 2. 因其他程序占用文件导致安装失败
TinPack 使用 Windows **Restart Manager** 识别占用文件的进程：
- 在 **Design B 界面**中，**Lock（锁定）**界面会列出阻塞进程，并提供**关闭应用并继续（Close Apps & Continue）**操作。
- 在**静默 CLI 模式**下，传入 `--close-apps`。

### 3. 退出码 `1638`（“已安装更高版本”）
当 `existing_receipt.version > package.version` 时，TinPack 会阻止意外降级。若确实需要通过旧版安装包进行回滚，请传入 `--allow-downgrade`（或使用 **Backup（备份）** 标签页中的 `.tpbak` 时间机器备份 / 快照备份还原功能）。

### 4. 退出码 `1618`（“另一个安装进程正在进行中”）
`SingleInstanceGuard` 检测到同一 `app.id` 存在活跃的安装互斥锁。请等待另一个安装程序/更新器窗口完成后重试。

### 5. 原生 Windows 资源管理器文件夹选择器出现在安装窗口后面
在 `always_on_top` 悬浮模式下，TinPack 会在调用 `rfd::FileDialog` 前通过 `with_native_dialog` 临时取消 `HWND_TOPMOST`，并在关闭后立即恢复。请确认你使用的是 M3 及以上版本的 `tinpack-ui`。

### 6. `.tpbak` 还原因完整性校验不匹配被拒绝
每个 `.tpbak` 归档都为 `snapshot.json`、每个归档文件以及外部归档本体保存了 SHA-256 摘要。如果文件在传输过程中被截断或被手动编辑，TinPack 会拒绝还原以保护你的安装环境。请重新导出归档或选择其他快照。

### 7. 安装日志保存在哪里？
默认情况下，TinPack 通过 `default_log_path("tinpack-stub")` 将结构化 JSONL 日志写入用户的临时/应用数据日志目录。你可以通过 `--log C:\path\to\install.jsonl` 显式指定路径，或在 Design B 界面的运行中/错误页面点击**查看日志（View Logs）**。

### 8. TinPack 是否需要 WebView2、.NET 或 VC++ 运行库？
不需要。`tinpack.exe` 与 `tinpack-stub.exe`（包含 Design B 界面）均以纯 Rust 编译，并内置了 SQLite（`rusqlite` `bundled` 特性），零外部框架依赖。
