<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/TinPack-Studio-ja">日本語</a></p>

# TinPack Studio

**TinPack Studio**（`tinpack-studio.exe`，`crates/studio`）是一款纯 Rust 可视化 GUI 构建器，用于编写 `tinpack.toml`、在内嵌的 **悬浮界面（Aura Orb & Spatial Sheet）** 实时舞台中预览安装界面、生成 Ed25519 发布签名密钥，并一键构建单个自解压 `Setup.exe`。

它以可调整大小的 `1220×760` 桌面窗口运行（最小 `1040×660`），配备密封罐（Sealed Tin Pack）应用图标、硬件 `wgpu` 渲染以及自动 **Microsoft WARP** 软件渲染回退。

---

## 1. 可视化操作指南

按照下图中的橙色编号标注，几分钟即可轻松创建你的第一个 `Setup.exe`。

### A. 应用与品牌（`App & Branding` 标签页）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_branding_manual.png" width="880" alt="TinPack Studio 应用与品牌标注指南" />
</p>

- **① 文件工具栏（`New / Open / Save / Save As`）**：新建清单、打开已有的 `tinpack.toml` 或保存当前修改。
- **② 6 个编辑标签页侧栏**：按从上到下的顺序依次配置 `App & Branding` → `Files & Components` → `Config & DB` → `Backup (.tpbak)` → `Auto-Update` → `Build & TOML`。
- **③ 应用标识信息**：填写唯一的 **App ID**（反向域名格式，例如 `com.example.myapp`）、应用名称（**Name**）、版本号（**Version**，SemVer 格式）、发布者（**Publisher**）和启动程序（**Launch EXE**）。
- **④ 外观与行为**：选择强调色色块（或输入十六进制色值）、默认主题（**Theme**：`system` / `dark` / `light`）、默认语言（**Default Locale**：`ko` / `en`）、界面模式（**UI Mode**：`Floating Pod` / `Classic`），以及**置顶显示（Always on top）**和**运行时自动折叠（Auto-collapse on run）**等开关。
- **⑤ 实时悬浮界面预览**：无需打包，每项修改都会实时呈现在右侧舞台中。点击顶部按钮可在 **`Fresh`**（全新安装）、**`Installed`**（已安装）和 **`Orb`**（悬浮球）模式之间切换。
- **⑥ 状态、语言、主题与构建**：查看绿色 **`• Valid`** 校验胶囊（悬停可查看校验问题详情），切换 **`KO / EN`** 界面语言和 **`Dark / Light`** 外框主题，或直接点击 **`Build Setup.exe`** 开始打包。

---

### B. 时间机器备份 / 快照备份 (.tpbak)（`Backup (.tpbak)` 标签页）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_backup_manual.png" width="880" alt="TinPack Studio 时间机器备份 / 快照备份 (.tpbak) 标注指南" />
</p>

- **① 备份开关与自动触发时机**：启用或关闭 **`.tpbak` 时间机器备份 / 快照备份**。开启后，可选择是否在**升级前**、**卸载前**自动创建快照，以及是否**包含数据库文件**。
- **② 存储目录与保留数量上限**：设置默认备份目录模板（例如 `${scope_program_data}\${app_id}\backups`），并选择保留的快照数量（`3` / `5` / `10` / `All`）。
- **③ 终端用户界面权限**：决定是否允许最终用户在安装程序界面中自行更改备份目录或保留数量。
- **④ 实时 `Installed → Backup` 预览**：直观确认用户如何保存命名还原点、锁定重要快照、对比差异、执行还原，以及离线导出或导入 `.tpbak` 文件。

---

### C. 带签名的增量自动更新（`Auto-Update` 标签页）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_update_manual.png" width="880" alt="TinPack Studio 自动更新标注指南" />
</p>

- **① 更新源 URL 与发布通道**：启用 **Update** 标签页，输入静态发布源地址（支持 `HTTPS`、`\\UNC`、`file://` 或本地文件夹），并选择发布通道（如 `stable`）。
- **② Ed25519 签名密钥与旁路更新器打包**：粘贴 Base64 公钥——或直接点击 **`Generate Ed25519 Keypair`** 在指定目录生成 `release.key` / `release.pub` 并自动填入公钥。保持勾选 **Bundle updater sidecar** 以一并打包 `tinpack-updater.exe`。
- **③ 已安装状态子界面切换器**：在 **`Manage`**、**`Options`**、**`Backup`**、**`Update`** 和 **`Diff`** 之间切换，全面检查老用户看到的每一个画面。
- **④ 实时 `Installed → Update` 预览**：核对更新卡片、**`View Changes`** 变更说明按钮、更新前自动备份开关以及离线本地安装包检查入口。

---

### D. 打包配置与一键构建（`Build & TOML` 标签页）

<p align="center">
  <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/studio/annotated/en/studio_build_manual.png" width="880" alt="TinPack Studio 构建与 TOML 标注指南" />
</p>

- **① 打包设置**：浏览选择 **`Stub EXE`**（`tinpack-stub.exe`）、可选的 **`Updater EXE`**（`tinpack-updater.exe`）以及输出 **`Setup.exe`** 的路径；调整 **Zstd 压缩级别**，也可按需填写外部 Authenticode 签名命令。
- **② 实时 `tinpack.toml` 预览与复制**：查看即将写入安装包的完整清单，点击 **`Copy`** 即可复制分享或提交到 Git 仓库。
- **③ 构建日志**：实时显示后台打包步骤、SHA-256 校验结果以及完成或错误提示。
- **④ 悬浮球（`Orb`）预览**：切换至 **`Orb`** 模式，确认用户在安装或更新期间看到的 **`156×64`** 折叠态进度胶囊。
- **⑤ 一键构建 `Build Setup.exe`**：点击即可自动完成校验、打包与完整性校验，生成单个自解压 `Setup.exe`。

---

## 2. 布局与顶部工具栏

- **顶部工具栏**：`New`、`Open`、`Save`、`Save As`、实时展示校验错误的 **`Valid` / `Invalid` 悬停胶囊**、实时 **`KO / EN`** 语言切换器、**`Dark / Light`** 外框主题开关，以及主操作按钮 **`Build Setup.exe`**。
- **左侧导航栏（`172px`）**：在 6 个编辑标签页之间切换。
- **中间编辑区**：可滚动的表单面板，采用对齐的双列控件与原生 Windows 资源管理器浏览对话框（`rfd`）。
- **右侧实时预览窗格（`448px`）**：在安全的 `embedded_preview` 模式下内嵌真实的 `tinpack-ui` 悬浮界面 渲染器（在 Studio 内禁用窗口拖动/关闭/启动动作）。

---

## 3. 六个编辑标签页

| # | 标签页 | 核心设置 |
|---|---|---|
| 1 | **应用与品牌（App & Branding）** | App ID、名称、SemVer 版本号、发布者、启动 EXE、6 个预设强调色色块 + 十六进制选择器、清单主题、默认语言、UI 模式（`Floating Pod` / `Classic`）、`always_on_top`、`auto_collapse_on_run`、韩/英 EULA 文件路径。 |
| 2 | **文件与组件（Files & Components）** | 安装范围模式、默认范围、所需磁盘空间（MB）以及动态 `[[components]]` 列表（增/删、ID、韩/英名称、源文件夹选择器、必选与默认勾选标记）。 |
| 3 | **配置与数据库（Config & DB）** | 动态 `[[config_updates]]`（`json`、`yaml`、`toml`、`ini`、`xml`）与 `[[db_migrations]]`（`sqlite`、`external`）条目，支持目标路径与源文件/文件夹选择器。 |
| 4 | **时间机器备份 / 快照备份 (.tpbak)** | 启用/禁用备份功能、升级/卸载前自动备份、包含数据库开关、备份存储目录、最大快照保留数量（`All` 或 N），以及是否允许终端用户在界面中修改存储目录/保留策略的开关。 |
| 5 | **自动更新（Auto-Update）** | 启用/禁用自动更新标签页、更新源 URL、发布通道、Base64 Ed25519 公钥、旁路更新器打包开关，以及一键 **`Generate Ed25519 Keypair`** 按钮（向选定目录写入 `release.key` 与 `release.pub` 并自动填充 `public_key_ed25519`）。 |
| 6 | **构建与 TOML（Build & TOML）** | Stub EXE 路径、可选 Updater EXE 路径（`FLAG_HAS_UPDATER`）、输出 `Setup.exe` 路径、Zstd 压缩级别、可选 Authenticode 签名命令、带复制按钮的实时只读 **`tinpack.toml` 预览**（`[app]` 始终清晰置于开头），以及流式后台构建进度与日志输出。 |

---

## 4. 实时内嵌 悬浮界面预览

右侧预览窗格运行真实的 `crates/ui` 渲染器，并通过隔离作用域的 `egui::Visuals` 进行渲染，因此即使 Studio 外框设为浅色，深色 悬浮界面预览也能清晰呈现（反之亦然）。

### 预览模式
- **Fresh（全新安装）**：模拟干净机器上的安装界面（`Install`、`Options`）。
- **Installed（已安装）**：模拟已安装产品界面（`Manage`、`Options`，并按清单启用情况自适应显示 `Backup` / `Update` / `Diff`）。
- **Orb（悬浮球）**：在点阵舞台上渲染折叠态 **`156×64` Aura Orb** 运行中胶囊。

任何未配置的功能（例如禁用 `backup` 或 `update`）都会立即从预览画面中消失，与运行时的自适应可见性保持完全一致。

---

## 5. 一键构建 `Setup.exe`

点击 **`Build Setup.exe`** 会通过 `mpsc` 通道在后台线程执行打包，确保界面始终保持流畅响应：
1. 校验清单并收集组件文件及附加文件（`config_updates`、`db_migrations`、品牌/EULA）。
2. 可选将 `tinpack-updater.exe` 打包至安装根目录并置位 `FLAG_HAS_UPDATER`。
3. 构建 `tar+zstd` 负载归档（`build_payload_archive_with_aux`）并将其打包到 `tinpack-stub.exe` 上（`pack_single_exe`）。
4. 校验输出文件的 SHA-256（`verify_payload_sha256`）。
5. 运行可选的外部代码签名命令（`run_sign_command`）。
6. 在 **Build & TOML** 标签页内直接流式显示状态行与完成提示。

---

## 6. CLI 参数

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
