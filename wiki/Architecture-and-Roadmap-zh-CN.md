<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Architecture-and-Roadmap-ja">日本語</a></p>

# 架构与路线图

TinPack 采用模块化 Rust 工作区结构（`edition = "2024"`、`resolver = "3"`、`license = "MIT OR Apache-2.0"`）。

---

## 1. 工作区 Crates

| Crate | 路径 | 职责 |
|---|---|---|
| `tinpack-core` | `crates/core` | PE overlay 容器（`TNPK`）、清单解析/Schema、`InstallReceipt`、`tar+zstd` 归档、`ActionJournal` 回滚、5 种格式配置深度合并、SQLite/外部数据库迁移、`.tpbak` 备份引擎、`ChangePreview` 差异预览、Win32 集成、JSONL 日志器 |
| `tinpack-packer` | `crates/packer` | `tinpack.exe` CLI（`init`、`validate`、`schema`、`build` 支持 `--updater`、`keygen`、`release`、`inspect`、`--sign-cmd`） |
| `tinpack-ui` | `crates/ui` | 纯 Rust `egui`/`eframe` 0.31 Design B 悬浮界面（Aura Orb & Spatial Sheet、弹窗、原生 `rfd` 资源管理器对话框、`i18n`、`theme`、`capture`、内嵌预览支持） |
| `tinpack-stub` | `crates/stub` | `tinpack-stub.exe` 自解压安装程序与独立维护运行时（GUI + 静默 CLI） |
| `tinpack-update` | `crates/update` | Ed25519 签名/验签、`releases.json` + `.sig` 静态更新源传输（`https`、`\\UNC`、`file://`、本地目录）、带自动全量回退的 `bsdiff+zstd` 增量引擎、更新协调器（`check`、`diff`、`stage`、`apply`、`rollback_last`） |
| `tinpack-updater` | `crates/updater` | `tinpack-updater.exe` 语言无关的 CLI/JSON 旁路更新器与 `.tpbak` 备份管理工具 |
| `tinpack-studio` | `crates/studio` | `tinpack-studio.exe` 可视化 GUI 构建器，支持编写 `tinpack.toml`、实时内嵌 Design B 预览、Ed25519 密钥生成与一键打包 `Setup.exe` |

---

## 2. 单文件 EXE PE Overlay 容器（`container.rs`）

无需为每次客户构建重新编译 Rust，`tinpack build` 会将压缩后的负载字节直接追加到预编译的 `tinpack-stub.exe` 末尾，并紧跟一个固定 **64 字节的 `TNPK` 页脚**：

```text
+--------------------------------------+
| tinpack-stub.exe (PE binary)         |
+--------------------------------------+
| Payload archive (tar + zstd)         |  <- manifest, files, aux configs/migrations
+--------------------------------------+
| 64-byte TNPK Footer                  |  <- magic, version, flags, offset, len, CRC32, SHA-256
+--------------------------------------+
| [Optional PE Authenticode CertTable] |  <- skipped cleanly by inspect_container()
+--------------------------------------+
```

- **CRC32 与 SHA-256 校验**：被篡改的头部或被修改的负载都会被立即拒绝。
- **Authenticode 感知检查**：`inspect_container` 会读取 PE Data Directory 证书表项，因此构建后执行 `signtool.exe` 签名绝不会破坏页脚定位。

---

## 3. 原子回滚（`ActionJournal`）

每个会产生副作用的步骤都实现了 `Action` trait，并将撤销元数据追加到 `ActionJournal`。若任一步骤在中途失败（文件复制错误、DLL 被占用、SQLite 迁移失败、配置合并失败），TinPack 会按逆序展开并撤销已执行的步骤：
- 删除新创建的文件与目录。
- 从临时备份还原被覆盖的二进制文件与已合并的配置文件。
- 回退本次运行创建的注册表项、环境变量、快捷方式与钩子。

---

## 4. Win32 原生集成（`win32.rs`）

所有 `unsafe` 代码块均隔离在 `crates/core/src/win32.rs` 中，并强制启用 `#![deny(clippy::undocumented_unsafe_blocks)]` 与 `// SAFETY:` 文档说明：
- `SingleInstanceGuard` 互斥锁（`1618` 并发保护）
- Windows Restart Manager（`find_locking_processes`，配合 `--close-apps` 优雅关闭）
- 注册表（`REG_SZ`、`REG_DWORD`、`REG_MULTI_SZ`、树清理）与环境变量
- `.lnk` 快捷方式创建与移除
- UAC 提权（`ShellExecuteW` `runas` 移交）
- 自删除助手（`--self-delete --wait-pid`）
- 逻辑驱动器可用空间探测、UI 区域设置检测、`SetWindowRgn` 圆角裁剪、工作区居中以及 `HWND_TOPMOST` 切换

---

## 5. 治理与安全性

工作区 lint 规则强制实施严格的生产安全约束：
- `unwrap_used = "deny"`、`panic = "deny"`、`todo = "deny"`、`unimplemented = "deny"`、`dbg_macro = "deny"`
- `unsafe_op_in_unsafe_fn = "deny"`、`undocumented_unsafe_blocks = "deny"`、`missing_safety_doc = "deny"`
- `cargo-deny` 许可证策略，仅允许宽松开源许可证（`MIT`、`Apache-2.0`、`BSD`、`BSL-1.0`、`OFL-1.1`、`Ubuntu-font-1.0` 等）

---

## 6. 里程碑路线图

**7 个 crate 工作区**中的全部 5 个里程碑（**M1–M5**）均已**完成**（**70/70 测试**通过）。

- **M1（已完成）**：工作区基础、`tinpack.toml`、`TNPK` 单文件 EXE overlay、`ActionJournal`、静默 CLI 生命周期（`e2e_m1`）。
- **M2（已完成）**：5 种格式配置深度合并、SQLite WAL 安全迁移、`.tpbak` 备份/还原、`ChangePreview` 差异预览、Win32 服务/注册表/快捷方式/钩子/Restart Manager（`e2e_m2`）。
- **M3（已完成）**：Design B 纯 Rust `egui`/`eframe` 界面（`Aura Orb` + `420×468` `Spatial Sheet`）、自适应底栏、原生资源管理器选择器、深色/浅色/跟随系统主题、韩/英切换、WARP 回退、自动 PNG 截图。
- **M4（已完成）**：`crates/update`（`bsdiff+zstd` 增量补丁 + 自动全量回退 + Ed25519 签名静态更新源）+ `crates/updater`（`tinpack-updater.exe`）+ `tinpack keygen/release`（`e2e_m4`）。
- **M5（已完成）**：`crates/studio`（`TinPack Studio` 可视化 GUI 构建器，包含 6 个编辑标签页、实时内嵌 Design B 预览、Ed25519 密钥生成与一键打包 `Setup.exe`）。
