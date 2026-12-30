<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/CLI-and-Silent-Deployment-ja">日本語</a></p>

# CLI 与静默部署

TinPack 将打包构建工具（`tinpack.exe`）与安装/维护运行时（`tinpack-stub.exe` / 打包后的 `Setup.exe`）分离。

---

## 1. 打包器 CLI（`tinpack.exe`）

| 命令 | 说明 |
|---|---|
| `tinpack init --dir <DIR> --name <NAME>` | 生成示例 `tinpack.toml` 清单文件 |
| `tinpack validate --manifest <FILE>` | 解析并校验清单规则、版本号与重复 ID |
| `tinpack schema [--out <FILE>]` | 打印或保存通过 `schemars` 生成的 JSON Schema |
| `tinpack build --manifest <FILE> --stub <EXE> --out <EXE> [--level 6] [--skip-uninstall-stub] [--sign-cmd <CMD>]` | 打包单文件 EXE 安装程序，可选外部代码签名 |
| `tinpack inspect <SETUP_EXE> [--json]` | 检查 PE overlay 页脚、清单摘要以及负载 SHA-256 |

---

## 2. 安装与维护运行时（`Setup.exe` / `tinpack-stub.exe`）

| 参数 | 说明 |
|---|---|
| `/S`, `-q`, `--quiet` | 无交互界面静默运行 |
| `--dir <PATH>` | 覆盖安装目录 |
| `--scope <per_user\|per_machine>` | 覆盖安装范围 |
| `--components <a,b,c>` | 逗号分隔的可选组件 ID 列表 |
| `--set <KEY=VAL>` | 覆盖向导答案（可重复指定） |
| `--answers <FILE>` | 从 `.toml` 或 `.json` 文件加载预设答案 |
| `--dry-run` | 仅打印计划执行的步骤，不修改磁盘 |
| `--diff` | 打印统一的文件/配置/数据库 `ChangePreview` 差异 |
| `--modify` | 修改已安装组件，不触发升级版本门禁 |
| `--repair` | 根据安装记录哈希校验已安装文件并修复不匹配项 |
| `--uninstall` | 卸载现有安装（独立 stub 默认为卸载操作） |
| `--allow-downgrade` | 允许将旧版本安装覆盖到新版本之上 |
| `--close-apps` | 通过 Windows Restart Manager 优雅关闭占用目标文件的应用 |
| `--backup` | 手动创建 `.tpbak` 快照 |
| `--backup-dir <PATH>` | 覆盖快照存储目录 |
| `--backup-tag <TAG>` | 为手动快照附加标签（默认：`manual`） |
| `--backup-lock` | 锁定手动快照，免于保留策略自动清理 |
| `--restore <ID_OR_PATH>` | 从快照 ID 或 `.tpbak` 文件路径还原 |
| `--no-auto-backup` | 跳过升级前 / 卸载前自动快照 |
| `--log <PATH>` | 自定义 JSONL 日志文件路径 |
| `--json-progress` | 向标准输出（stdout）发送结构化 NDJSON 进度/结果事件 |
| `--ui-demo` | 启动 Design B 界面预览（全新安装，不写入磁盘） |
| `--ui-demo-installed` | 启动 Design B 界面预览（已安装状态） |
| `--theme <dark\|light\|system>` | 在演示模式下覆盖界面主题 |
| `--lang <ko\|en>` | 在演示模式下覆盖界面语言 |
| `--force-warp` | 强制界面使用 Microsoft WARP 软件渲染器 |
| `--smoke-exit-ms <MS>` | 在指定毫秒数后自动关闭界面 |
| `--capture-dir <DIR>` | 捕获 6 张精选 RGB PNG 截图并退出 |

---

## 3. 静默部署示例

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

## 4. MSI 兼容退出码

TinPack 通过 `std::process::exit` 返回标准 Windows Installer 退出码，以便 SCCM、Intune、Ansible 及自定义自动化脚本准确处理执行结果：

| 退出码 | 常量 | 含义 |
|---:|---|---|
| `0` | `SUCCESS` | 正常完成 |
| `1602` | `USER_CANCELLED` | 用户取消 |
| `1603` | `FATAL_ERROR` | 致命错误（在可能的情况下已通过日志回滚） |
| `1618` | `ANOTHER_INSTALL_IN_PROGRESS` | 单实例互斥锁已被另一个安装进程持有 |
| `1638` | `HIGHER_VERSION_INSTALLED` | 检测到更高版本（可通过 `--allow-downgrade` 覆盖） |
| `3010` | `SUCCESS_REBOOT_REQUIRED` | 执行成功；需要重启 Windows 以完成最后步骤 |
