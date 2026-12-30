<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Home">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Home-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Home-ja">日本語</a></p>

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/assets/tinpack.svg" width="96" height="96" alt="TinPack 密封盒图标" />
</p>

<h1 align="center">TinPack</h1>

<p align="center">
  <strong>纯 Rust 原生 Windows 标准安装程序、时间机器备份 / 快照备份（<code>.tpbak</code>）与增量自动更新器</strong><br />
  单个自解压 <code>Setup.exe</code> · 5 种格式配置深度合并 · SQLite WAL 安全迁移 · 悬浮 Design B 界面 · <code>TinPack Studio</code>
</p>

<p align="center">
  <a href="https://github.com/jaon13/tinpack/releases/latest"><img src="https://img.shields.io/github/v/release/jaon13/tinpack?style=flat-square&color=10b981&label=release" alt="Latest Release" /></a>
  <a href="https://crates.io/crates/tinpack"><img src="https://img.shields.io/crates/v/tinpack?style=flat-square&color=0ea5e9&label=tinpack" alt="crates.io tinpack" /></a>
  <a href="https://crates.io/crates/tinpack-studio"><img src="https://img.shields.io/crates/v/tinpack-studio?style=flat-square&color=0ea5e9&label=tinpack-studio" alt="crates.io tinpack-studio" /></a>
  <a href="https://github.com/jaon13/tinpack/blob/main/LICENSE-MIT"><img src="https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-f59e0b?style=flat-square" alt="License" /></a>
  <a href="https://jaon13.github.io/tinpack/"><img src="https://img.shields.io/badge/site-GitHub%20Pages-6366f1?style=flat-square" alt="Official Site" /></a>
  <img src="https://img.shields.io/badge/built%20with-Rust-0ea5e9?style=flat-square" alt="Built with Rust" />
</p>

<p align="center">
  <a href="https://jaon13.github.io/tinpack/"><strong>官方网站</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Quickstart-and-Authoring-zh-CN"><strong>快速开始</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-zh-CN"><strong>Design B 界面</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-zh-CN"><strong>增量更新器</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-zh-CN"><strong>TinPack Studio</strong></a> ·
  <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-zh-CN"><strong>架构</strong></a>
</p>

<p align="center">
  <a href="https://youtu.be/Fm0Mc_HBOAE">
    <img src="https://img.youtube.com/vi/Fm0Mc_HBOAE/maxresdefault.jpg" width="680" alt="在 YouTube 观看 TinPack 24 秒发布演示" />
  </a>
  <br />
  <sub>🎬 <strong>24 秒发布演示：</strong> <a href="https://youtu.be/Fm0Mc_HBOAE"><strong>English</strong></a> · <a href="https://youtu.be/WAKdZBBhHw4"><strong>한국어</strong></a></sub>
</p>

---

**TinPack** 是一款从零编写的**纯 Rust** 原生 Windows 标准安装程序、时间机器备份 / 快照备份（`.tpbak`）与增量自动更新器——也是 [tinbox](https://github.com/jaon13/tinbox) 的姊妹工具。

它通过 PE overlay 容器（`TNPK` 页脚、CRC32 + SHA-256）将应用程序打包为**单个自解压 `Setup.exe`**，可在不丢失用户设置的前提下对 **5 种配置格式**进行深度合并，执行 **WAL 安全的 SQLite 迁移**并提供统一的 3 标签页**执行前差异预览（Pre-Flight Diff）**，保存防篡改校验的 **`.tpbak` 快照**，并呈现**零外部运行时依赖**的悬浮 **Design B（Aura Orb & Spatial Sheet）** 原生 `egui`/`eframe` 界面。

---

## 安装矩阵（`v0.1.0`）

| 方式 | 命令 / 下载 | 说明 |
|---|---|---|
| **Windows 安装程序 (`Setup.exe`)** | [`tinpack-v0.1.0-x86_64-pc-windows-msvc-setup.exe`](https://github.com/jaon13/tinpack/releases/latest) | TinPack 自打包安装程序（`+crt-static`），支持单用户/全局安装、`PATH` 和开始菜单 `TinPack Studio` |
| **WinGet** | `winget install jaon13.TinPack` | PR [#522101](https://github.com/microsoft/winget-pkgs/pull/522101) 已提交（等待审核） |
| **Cargo (`crates.io`)** | `cargo install tinpack tinpack-stub tinpack-updater tinpack-studio` | 从源码安装 CLI、stub、更新器和可视化 Studio |
| **便携 ZIP** | [GitHub Releases](https://github.com/jaon13/tinpack/releases/latest) | 全部 4 个静态 CRT 二进制文件（`+crt-static`）+ 许可证 + `SHA256SUMS` |

> [!TIP]
> 发布二进制文件采用 MSVC CRT 静态链接（`+crt-static`）— **无需安装 `VCRUNTIME140.dll` 或 Visual C++ 运行库。**

---

## 功能与状态矩阵

| 领域 | 状态 | 亮点 |
|---|---|---|
| **M1：基础架构与单文件 EXE 容器** | 已实现并通过测试 | `tinpack.toml` 模式定义、`TNPK` 64 字节 PE overlay、`ActionJournal` 原子回滚、静默 `/S` 运行时 |
| **M2：核心动作、合并、数据库、备份、差异预览** | 已实现并通过测试 | JSON/YAML/TOML/INI/XML 深度合并、SQLite WAL 安全迁移、`.tpbak` 快照、`ChangePreview` 差异预览、Win32 服务/快捷方式/注册表/Restart Manager |
| **M3：Design B 悬浮原生界面（`crates/ui`）** | 已实现并通过测试 | `420×468` Aura Orb & Spatial Sheet、自适应安装状态底栏、原生资源管理器选择器、深色/浅色/跟随系统主题、韩/英实时切换、自动 WARP 回退 |
| **M4：增量自动更新器（`crates/update`、`crates/updater`）** | 已实现并通过测试 | `bsdiff+zstd` 增量补丁及自动全量回退、Ed25519 签名静态更新源（`releases.json` + `.sig`）、`tinpack keygen/release`、`tinpack-updater.exe` |
| **M5：可视化构建器（`TinPack Studio`、`crates/studio`）** | 已实现并通过测试 | 面向 `tinpack.toml` 的 6 标签页可视化 GUI 构建器、实时内嵌 Design B 预览（`Fresh`/`Installed`/`Orb`）、Ed25519 密钥生成、一键构建 `Setup.exe` |

---

## 常用命令速查表

| 任务 | 命令 |
|---|---|
| 初始化示例清单 | `tinpack init --dir ./app --name MyProduct` |
| 校验 `tinpack.toml` | `tinpack validate --manifest tinpack.toml` |
| 导出 JSON Schema | `tinpack schema --out tinpack.schema.json` |
| 构建单文件 `Setup.exe` | `tinpack build --manifest tinpack.toml --stub tinpack-stub.exe --out Setup.exe` |
| 检查已打包的 EXE | `tinpack inspect Setup.exe --json` |
| 预览 Design B 界面（全新安装） | `tinpack-stub.exe --ui-demo` |
| 预览 Design B 界面（已安装状态） | `tinpack-stub.exe --ui-demo-installed` |
| 静默无人值守安装 | `Setup.exe /S --dir "C:\Apps\MyProduct" --answers answers.toml` |
| 手动创建快照备份 | `Setup.exe --backup --dir "C:\Apps\MyProduct" --backup-tag "golden" --backup-lock` |
| 生成 Ed25519 密钥对 | `tinpack keygen --out ./keys` |
| 构建签名增量发布包 | `tinpack release --manifest tinpack.toml --stub tinpack-stub.exe --updater tinpack-updater.exe --prev-dir ./v1.0.0 --prev-version 1.0.0 --sign-key ./keys/release.key --out ./feed` |
| 检查/应用更新（JSON） | `tinpack-updater.exe check --source https://updates.example.com/app --json` |
| 回滚至最近一次快照 | `tinpack-updater.exe rollback --dir "C:\Apps\MyProduct" --json` |
| 启动 TinPack Studio | `tinpack-studio.exe --open tinpack.toml --lang en --theme dark` |

---

## Wiki 页面

1. **[[快速开始与打包指南|Quickstart-and-Authoring-zh-CN]]** — 从源码构建、`tinpack.toml` 参考、打包、检查以及 `--sign-cmd` Authenticode 签名。
2. **[[Design B 悬浮界面|Design-B-Floating-UI-zh-CN]]** — Aura Orb & Spatial Sheet（`420×468`）、智能变形（Smart Morphing）、自适应底栏可见性、原生资源管理器集成、深色/浅色与韩/英切换。
3. **[[配置合并与数据库迁移|Config-Merge-and-DB-Migrations-zh-CN]]** — 5 种格式深度合并、敏感键脱敏、SQLite 迁移以及统一的 3 标签页差异预览。
4. **[[时间机器备份与还原|Time-Machine-Backup-and-Restore-zh-CN]]** — `.tpbak` 归档结构、SQLite 在线备份、黄金快照锁定、保留策略清理以及离线导出/导入。
5. **[[CLI 与静默部署|CLI-and-Silent-Deployment-zh-CN]]** — 完整的 `tinpack` 与 `tinpack-stub` CLI 参考、MSI 兼容退出码以及 JSONL 日志。
6. **[[增量自动更新器|Delta-Auto-Updater-zh-CN]]** — `tinpack keygen/release`、`releases.json` + Ed25519 `.sig` 验签、`bsdiff+zstd` 增量与全量回退，以及 `tinpack-updater.exe` CLI/JSON 契约。
7. **[[TinPack Studio|TinPack-Studio-zh-CN]]** — 可视化 GUI 构建器（`tinpack-studio.exe`）、6 个编辑标签页、实时内嵌 Design B 预览、Ed25519 密钥生成、一键构建 `Setup.exe` 与 CLI 参数。
8. **[[架构与路线图|Architecture-and-Roadmap-zh-CN]]** — 7 个 crate 结构、PE overlay 二进制格式、`ActionJournal` 回滚、Win32 集成与 M1–M5 路线图（71/71 测试通过）。
9. **[[故障排查与常见问题|Troubleshooting-and-FAQ-zh-CN]]** — Restart Manager 文件锁定、WARP 回退、UAC 提权、降级保护与快照完整性校验。
