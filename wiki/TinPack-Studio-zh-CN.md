<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja">日本語</a></p>

# TinPack Studio

**TinPack Studio**（`tinpack-studio.exe`，`crates/studio`）是一款纯 Rust 可视化 GUI 构建器，用于编写 `tinpack.toml`、在内嵌的 **Design B（Aura Orb & Spatial Sheet）** 实时舞台中预览安装界面、生成 Ed25519 发布签名密钥，并一键构建单个自解压 `Setup.exe`。

它以可调整大小的 `1220×760` 桌面窗口运行（最小 `1040×660`），配备密封罐（Sealed Tin Pack）应用图标、硬件 `wgpu` 渲染以及自动 **Microsoft WARP** 软件渲染回退。

---

## 1. 界面预览

| 应用与品牌（深色） | 自动更新（浅色） |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_branding.png" width="460" alt="TinPack Studio Branding Dark" /><br /><sub>编辑应用名称、版本号、强调色与主题，右侧实时预览 Design B 效果。</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/light/studio_update.png" width="460" alt="TinPack Studio Update Light" /><br /><sub>配置更新源与发布通道，并可一键生成 Ed25519 签名密钥对。</sub> |
| **时间机器备份 / 快照备份 (.tpbak)（深色）** | **构建与 TOML（深色）** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_backup.png" width="460" alt="TinPack Studio Backup Dark" /><br /><sub>设置 `.tpbak` 时间机器备份 / 快照备份、自动备份时机与保留数量上限。</sub> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/en/dark/studio_build.png" width="460" alt="TinPack Studio Build Dark" /><br /><sub>查看实时生成的 `tinpack.toml`，并带进度日志一键构建 `Setup.exe`。</sub> |

---

## 2. 4 步轻松构建你的第一个 `Setup.exe`

1. **填写应用信息与外观（`App & Branding`）**：输入产品名称、App ID、版本号、发布者、强调色和主题，右侧的 Design B 实时预览会立即同步变化。
2. **选择文件与可选功能**：在 **`Files & Components`** 中浏览并选择要打包的文件夹。按需在 **`Config & DB`** 添加安全的配置合并或 SQLite 迁移，在 **`Backup`** 开启时间机器备份 / 快照备份 (`.tpbak`)，或在 **`Auto-Update`** 中配置带签名的自动更新并一键点击 **`Generate Ed25519 Keypair`** 生成密钥对。
3. **实时核对最终用户界面**：在右侧预览栏切换 **`Fresh`**、**`Installed`** 和 **`Orb`**，所见即所得地确认用户实际看到的画面。未开启的功能会自动隐藏，不会出现多余按钮。
4. **一键构建（`Build & TOML`）**：确认顶部状态胶囊为绿色 **`Valid`**，检查或复制生成的 `tinpack.toml`，选择输出的 `Setup.exe` 路径，点击 **`Build Setup.exe`** 即可完成打包。

---

## 3. 布局与顶部工具栏

- **顶部工具栏**：`New`、`Open`、`Save`、`Save As`、实时展示校验错误的 **`Valid` / `Invalid` 悬停胶囊**、实时 **`KO / EN`** 语言切换器、**`Dark / Light`** 外框主题开关，以及主操作按钮 **`Build Setup.exe`**。
- **左侧导航栏（`172px`）**：在 6 个编辑标签页之间切换。
- **中间编辑区**：可滚动的表单面板，采用对齐的双列控件与原生 Windows 资源管理器浏览对话框（`rfd`）。
- **右侧实时预览窗格（`448px`）**：在安全的 `embedded_preview` 模式下内嵌真实的 `tinpack-ui` Design B 渲染器（在 Studio 内禁用窗口拖动/关闭/启动动作）。

---

## 4. 六个编辑标签页

| # | 标签页 | 核心设置 |
|---|---|---|
| 1 | **应用与品牌（App & Branding）** | App ID、名称、SemVer 版本号、发布者、启动 EXE、6 个预设强调色色块 + 十六进制选择器、清单主题、默认语言、UI 模式（`Floating Pod` / `Classic`）、`always_on_top`、`auto_collapse_on_run`、韩/英 EULA 文件路径。 |
| 2 | **文件与组件（Files & Components）** | 安装范围模式、默认范围、所需磁盘空间（MB）以及动态 `[[components]]` 列表（增/删、ID、韩/英名称、源文件夹选择器、必选与默认勾选标记）。 |
| 3 | **配置与数据库（Config & DB）** | 动态 `[[config_updates]]`（`json`、`yaml`、`toml`、`ini`、`xml`）与 `[[db_migrations]]`（`sqlite`、`external`）条目，支持目标路径与源文件/文件夹选择器。 |
| 4 | **时间机器备份 / 快照备份 (.tpbak)** | 启用/禁用备份功能、升级/卸载前自动备份、包含数据库开关、备份存储目录、最大快照保留数量（`All` 或 N），以及是否允许终端用户在界面中修改存储目录/保留策略的开关。 |
| 5 | **自动更新（Auto-Update）** | 启用/禁用自动更新标签页、更新源 URL、发布通道、Base64 Ed25519 公钥、旁路更新器打包开关，以及一键 **`Generate Ed25519 Keypair`** 按钮（向选定目录写入 `release.key` 与 `release.pub` 并自动填充 `public_key_ed25519`）。 |
| 6 | **构建与 TOML（Build & TOML）** | Stub EXE 路径、可选 Updater EXE 路径（`FLAG_HAS_UPDATER`）、输出 `Setup.exe` 路径、Zstd 压缩级别、可选 Authenticode 签名命令、带复制按钮的实时只读 **`tinpack.toml` 预览**（`[app]` 始终清晰置于开头），以及流式后台构建进度与日志输出。 |

---

## 5. 实时内嵌 Design B 预览

右侧预览窗格运行真实的 `crates/ui` 渲染器，并通过隔离作用域的 `egui::Visuals` 进行渲染，因此即使 Studio 外框设为浅色，深色 Design B 预览也能清晰呈现（反之亦然）。

### 预览模式
- **Fresh（全新安装）**：模拟干净机器上的安装界面（`Install`、`Options`）。
- **Installed（已安装）**：模拟已安装产品界面（`Manage`、`Options`，并按清单启用情况自适应显示 `Backup` / `Update` / `Diff`）。
- **Orb（悬浮球）**：在点阵舞台上渲染折叠态 **`156×64` Aura Orb** 运行中胶囊。

任何未配置的功能（例如禁用 `backup` 或 `update`）都会立即从预览画面中消失，与运行时的自适应可见性保持完全一致。

---

## 6. 一键构建 `Setup.exe`

点击 **`Build Setup.exe`** 会通过 `mpsc` 通道在后台线程执行打包，确保界面始终保持流畅响应：
1. 校验清单并收集组件文件及附加文件（`config_updates`、`db_migrations`、品牌/EULA）。
2. 可选将 `tinpack-updater.exe` 打包至安装根目录并置位 `FLAG_HAS_UPDATER`。
3. 构建 `tar+zstd` 负载归档（`build_payload_archive_with_aux`）并将其打包到 `tinpack-stub.exe` 上（`pack_single_exe`）。
4. 校验输出文件的 SHA-256（`verify_payload_sha256`）。
5. 运行可选的外部代码签名命令（`run_sign_command`）。
6. 在 **Build & TOML** 标签页内直接流式显示状态行与完成提示。

---

## 7. CLI 参数

```powershell
tinpack-studio.exe `
  --open .\my-app\tinpack.toml `
  --theme dark `
  --lang en
```

| 参数 | 默认值 | 说明 |
|---|---|---|
| `--open <PATH>` | *（演示清单）* | 启动时打开现有的 `tinpack.toml` 文件。 |
| `--theme <dark\|light\|system>` | `dark` | 初始 Studio 外框主题。 |
| `--lang <ko\|en>` | `ko` | 初始 Studio 界面语言（同时作为演示清单 `default_locale` 的初始值）。 |
| `--force-warp` | `false` | 强制使用 Microsoft WARP 软件渲染而非硬件 GPU（也可通过 `TINPACK_FORCE_WARP=1` 启用）。 |
| `--smoke-exit-ms <MS>` | *（无）* | 在 `N` 毫秒后自动干净退出（用于自动化冒烟测试）。 |
| `--capture-dir <DIR>` | *（无）* | 捕获 4 张无损 PNG 截图（`studio_branding.png`、`studio_backup.png`、`studio_update.png`、`studio_build.png`）到 `<DIR>` 并干净退出。 |

### 截图捕获示例
```powershell
tinpack-studio.exe --lang en --theme dark --force-warp --capture-dir .\docs\screenshots\studio\en\dark
tinpack-studio.exe --lang ko --theme light --force-warp --capture-dir .\docs\screenshots\studio\ko\light
```
