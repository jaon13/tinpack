<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Design-B-Floating-UI-ja">日本語</a></p>

# Design B 悬浮界面（`crates/ui`）

TinPack 提供了基于 **Design B：Aura Orb & Spatial Sheet** 布局的纯 Rust **`egui`/`eframe` 0.31** 桌面界面（`tinpack-ui`）。它直接从单个 `Setup.exe` 二进制文件启动，**零外部运行时依赖**（无 WebView2、无 Electron、无 VC++ Redistributable）。

---

## 1. 界面截图展示

### 深色主题（全部 7 个界面）

| 全新安装 | 悬浮 Aura Orb（`156×64`） |
| :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_install.png" width="320" alt="TinPack Install screen (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_orb.png" width="180" alt="TinPack Floating Aura Orb (Dark)" /> |
| **选项（Options）** | **管理（已安装）** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_options.png" width="320" alt="TinPack Options screen (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_manage.png" width="320" alt="TinPack Manage screen (Dark)" /> |
| **时间机器备份 / 快照备份 (.tpbak)** | **更新（Update）** |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_backup.png" width="320" alt="TinPack Backup screen (Dark)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_update.png" width="320" alt="TinPack Update screen (Dark)" /> |
| **变更预览（Pre-Flight Diff）** | |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/dark/ui_diff.png" width="320" alt="TinPack Pre-Flight Diff modal (Dark)" /> | |

### 浅色主题预览

| 安装（浅色） | 时间机器备份 / 快照备份 (.tpbak)（浅色） | 变更预览（浅色） |
| :---: | :---: | :---: |
| <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_install.png" width="260" alt="TinPack Install screen (Light)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_backup.png" width="260" alt="TinPack Backup screen (Light)" /> | <img src="https://raw.githubusercontent.com/jaon13/tinpack/main/docs/screenshots/en/light/ui_diff.png" width="260" alt="TinPack Pre-Flight Diff modal (Light)" /> |

---

## 2. 简易分步指南

### A. 首次安装
1. **打开 `Setup.exe`**：TinPack 会展示简洁的 `[Install | Options]` 界面，并实时显示目标磁盘的可用空间。
2. **选择安装位置**：点击 **`Change`**，通过 Windows 原生文件夹对话框选择目录（TinPack 会自动让开置顶状态，避免对话框被遮挡）。
3. **调整选项（可选）**：切换到 **`Options`** 标签页，选择预设方案或勾选需要的功能组件。
4. **开始安装并继续工作**：阅读并同意协议（如有配置）后点击 **`Install`**。窗口会自动收缩为 **`156×64` 悬浮 Aura Orb** 显示进度——你可以把它拖到屏幕任意角落不碍事的地方，随时单击即可重新展开。
5. **启动应用**：安装完成后，点击 **`Launch`** 即可打开应用并干净退出安装程序。

### B. 管理与安全更新（安装后）
1. **重新打开 `Setup.exe`（或从 Windows“应用”中打开）**：底部栏会自动切换为 **`[Manage | Options | Backup | Update]`**（`Install` 按钮自动隐藏）。
2. **先预览再动手**：在 **`Update`** 标签页点击 **`View Changes`**，打开三标签变更预览弹窗（`Summary | Config | DB`），在写入磁盘前提前看清每一个文件、配置和数据库变化。
3. **安全更新**：点击 **`Update`**。若已启用备份，TinPack 会在应用更新前自动创建一份 `.tpbak` 快照。

### C. 时间机器备份 / 快照备份与还原 (.tpbak)
1. **保存还原点**：打开 **`Backup`** 标签页，填写简短备注（例如 `before-upgrade`），然后点击 **`Save`**。
2. **锁定重要快照**：点击任意关键还原点旁的锁形图标进行保护，这样即使达到自动保留上限（`3 | 5 | 10 | Unlimited`）也不会被清理。
3. **放心还原**：点击 **`Restore`** 即可回到之前的快照。TinPack 会先自动保存当前状态，因此连“还原”本身也可以随时撤销。
4. **跨电脑迁移**：使用 **`Export`** / **`Import`** 可以离线导出或导入 `.tpbak` 快照文件。

### D. 窗口控制与无风险预览技巧
- **顶部拖拽条（顶部居中横条）**：可将主面板或折叠后的悬浮球拖到主显示器任意位置。
- **`KO / EN`**：在标题栏即时切换界面语言。
- **`Pin`**：让悬浮窗始终置顶在其他应用上方（取消固定则恢复为普通窗口）。
- **`—`（最小化为悬浮球）**：随时收起为小巧的 `156×64` Aura Orb。
- **`×`（关闭）**：安全退出安装程序。
- **不写入磁盘直接体验**：
  ```powershell
  tinpack-stub.exe --ui-demo            # Fresh install preview
  tinpack-stub.exe --ui-demo-installed  # Installed app preview (Manage / Backup / Update)
  ```

---

## 3. 视觉架构与智能变形

- **折叠态 Aura Orb（`64×64` 或 `156×64` 宽胶囊）**：在耗时操作期间展示旋转轨迹弧、进度百分比以及密封罐（Sealed Tin Pack）图标。
- **展开态 Spatial Sheet（统一尺寸 `420×468`）**：所有标签页**以及**弹窗（`Diff`、`Log`、`EULA`）均保持固定的 `420×468` 尺寸，因此打开*查看变更（View Changes）*或*日志（Logs）*时窗口不会跳动或改变大小。
- **锁定底栏（Locked Bottom Dock）**：底部胶囊轨道导航栏固定在恒定的 Y 坐标位置，不受标签页内容高度影响。
- **三阶段状态驱动智能变形**：`Interactive`（`Install`、`Options`、`Backup`、`Update`、`Manage`、`Modify`、`Uninstall`）→ `Running`（自动收起为悬浮球、步骤状态、日志查看器）→ `Attention`（`Lock`、`Error`、`Done`，支持启动并退出或重启提示）。

---

## 4. 严格的自适应可见性

TinPack 绝不会用无关控件堆满终端用户界面：

| 安装状态 | 可见的底部导航标签 | 自动备份开关 |
|---|---|---|
| **全新安装**（`existing_receipt == None`） | `[Install \| Options]` | 隐藏 |
| **已安装**（`existing_receipt.is_some()`） | `[Manage \| Options \| Backup? \| Update?]` | 当 `backup.enabled = true` 时显示 |

清单级自适应规则：
- `config_updates` 为空 → 隐藏配置合并开关与差异预览 `Config` 标签页
- `db_migrations` 为空 → 隐藏数据库迁移开关与差异预览 `DB` 标签页
- `services` 为空 → 隐藏端口配置行
- `license_ko` 与 `license_en` 均为空 → 隐藏 EULA 复选框与弹窗
- `backup.enabled = false` → 隐藏 `Backup` 标签页及相关开关
- `update.enabled = false` → 隐藏 `Update` 标签页

---

## 5. 一致性控件、主题与无障碍

- **`folder_card`**：在 `Install Folder`、`Data Folder` 与 `Backup Folder` 之间共用的双行路径布局。第一行包含浅色标签和右对齐的描边按钮（`Change`，以及可选的 `Import`）；第二行以整宽单行截断显示路径并提供完整路径悬停提示。
- **`segmented_pill_track`**：统一的圆角胶囊轨道控件，贯穿用于 `Options` 预设、`Backup` 保留策略（`3 | 5 | 10 | Unlimited`）、差异弹窗标签页（`Summary | Config | DB`）以及底部导航栏。
- **原生 Windows 资源管理器选择器（`rfd::FileDialog`）**：`with_native_dialog` 会在资源管理器打开期间临时取消 `HWND_TOPMOST`，并在关闭后恢复，确保对话框不会被悬浮窗口遮挡。
- **自绘窗口控制按钮**：采用自定义圆形矢量 `×`、`—` 与 `Pin` 按钮，避免不同 Windows 字体下出现 Unicode 缺字方块。
- **零术语保证**：`crates/ui/src/i18n.rs` 中的单元测试会断言面向终端用户的文案绝不会泄露内部技术术语（如 `bsdiff`、`zstd`、`CRC32`、`PE overlay` 等）。
- **动态系统字体加载**：运行时动态加载 `malgun.ttf` / `segoeui.ttf`（含粗体变体），确保韩文与拉丁字母排版清晰锐利。
- **深色 / 浅色 / 跟随系统主题**：支持显式 `dark`、`light` 或跟随操作系统的 `system` 模式，配合不透明 RGB 表面以及 Win32 `CreateRoundRectRgn` / `SetWindowRgn` 圆角裁剪，避免 DX12 黑色圆角伪影。
- **硬件 GPU + 自动 WARP 回退**：优先在硬件 GPU 上初始化 `wgpu`，若驱动初始化失败则自动回退到 Microsoft WARP 软件渲染（也可通过 `--force-warp` 或 `TINPACK_FORCE_WARP=1` 启用）。

---

## 6. 自动化视觉截图（`--capture-dir`）

为便于文档编写、QA 与 CI 视觉回归验证，`tinpack-stub.exe` 内置了帧缓冲截图序列器：

```powershell
tinpack-stub.exe --ui-demo --lang ko --theme dark --capture-dir .\docs\screenshots\ko\dark
tinpack-stub.exe --ui-demo --lang ko --theme light --capture-dir .\docs\screenshots\ko\light
tinpack-stub.exe --ui-demo --lang en --theme dark --capture-dir .\docs\screenshots\en\dark
tinpack-stub.exe --ui-demo --lang en --theme light --capture-dir .\docs\screenshots\en\light
```

每次运行都会依次呈现 6 个精选画面（`ui_install.png`、`ui_options.png`、`ui_manage.png`、`ui_backup.png`、`ui_update.png`、`ui_diff.png`）以及折叠态 `156×64` 悬浮 Aura Orb（`ui_orb.png`），通过 `egui::ViewportCommand::Screenshot` 捕获清晰的无损 PNG，然后干净退出。
