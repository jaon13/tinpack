<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Delta-Auto-Updater-ja">日本語</a></p>

# 增量自动更新器

TinPack 在 `crates/update`（`tinpack-update`）中内置了一套完整的静态更新源、Ed25519 验签、`bsdiff+zstd` 增量自动更新管线，并通过 **`tinpack.exe`（`keygen`、`release`、`build --updater`）** 以及独立的 **`tinpack-updater.exe`** CLI/JSON 旁路运行时对外提供。

无需动态更新服务器或数据库：只需将静态文件托管在 HTTPS 对象存储、Windows `\\UNC` 网络共享、`file://` 或本地目录即可。

---

## 1. 发布签名密钥（`tinpack keygen`）

使用操作系统加密随机数生成器生成 Ed25519 密钥对：

```powershell
tinpack.exe keygen --out .\keys
```

该命令会生成两个 Base64 编码的密钥文件：
- `keys\release.key` — 32 字节 Ed25519 **私钥**（请离线保存或放入 CI 机密变量中；切勿打包进安装程序）。
- `keys\release.pub` — 32 字节 Ed25519 **公钥**（嵌入 `tinpack.toml` 的 `[update].public_key_ed25519` 字段中）。

CLI 同时会打印可直接粘贴的 `public_key_ed25519 = "..."` 配置行。

---

## 2. 发布签名版本（`tinpack release`）

通过一条命令构建带签名的静态发布包：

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

### 主要参数
| 参数 | 说明 |
|---|---|
| `--manifest <TOML>` | `tinpack.toml` 路径（默认为 `tinpack.toml`） |
| `--stub <EXE>` | 预编译的 `tinpack-stub.exe` 运行时 |
| `--updater <EXE>` | 可选的 `tinpack-updater.exe`，以 `tinpack-updater.exe` 打包并置位 `FLAG_HAS_UPDATER` |
| `--prev-dir <DIR>` / `--prev-version <VER>` | 可选参数对；基于该上一版本生成 `bsdiff+zstd` 增量补丁 |
| `--sign-key <KEY>` | 用于分离式 Ed25519 签名的 `release.key` 路径 |
| `--out <DIR>` | 输出静态更新源目录 |
| `--channel <NAME>` | 发布通道（默认：`stable`） |
| `--notes-ko` / `--notes-en` | 存储在 `releases.json` 中的本地化发布说明 |
| `--level <N>` | Zstd 压缩级别（默认：`6`） |
| `--sign-cmd <CMD>` | 可选的外部 Authenticode 签名命令模板 |

### 生成的静态更新源目录结构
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

## 3. 更新源 Schema 与 Ed25519 签名验证

`releases.json`（`schema_version = 1`）声明了发布元数据、发布说明、全量归档描述符以及可选的分版本增量描述符：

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

> **安全不变量：** `fetch_verified_feed` 会在解析 `releases.json` **之前**验证分离式 Base64 Ed25519 签名（`releases.json.sig`）。任何被篡改的 JSON、错误的签名密钥或缺失的 `.sig` 文件都会立即被拒绝并返回 `SignatureInvalid`。

---

## 4. `bsdiff+zstd` 增量更新与自动全量回退

每个增量归档都包含一个 `delta-manifest.json`，用于记录每个文件的操作类型：`added`、`patched`、`deleted` 和 `unchanged`。

在暂存更新（`stage_update`）时：
1. TinPack 调用 `feed.find_delta_for(current_version)` 查找匹配的 `bsdiff+zstd` 制品。
2. 对每个 `patched` 条目，TinPack 会对照 `old_sha256` 校验已安装的基础文件 SHA-256，应用 `bsdiff::patch`，并对照 `new_sha256` 校验输出文件。
3. 路径穿越尝试（例如 `../escape.txt`）会被拒绝并返回 `UnsafePath`。
4. 若当前已安装版本没有对应的增量包，或任一已安装基础文件未通过 SHA-256 校验（`BaseHashMismatch`），TinPack 会**自动回退至下载并解压已签名的全量归档**（`fell_back_to_full: true`）。
5. 受保护的内部文件（如 `tinpack-updater.exe` 与 `install-receipt.json`）在更新期间会被保留。

---

## 5. 支持的更新源传输协议

`FeedSource::parse` 支持以下任意静态源：
- **HTTP / HTTPS**：`https://updates.example.com/myproduct`（或直接指向 `.../releases.json`；元数据上限 4 MiB，制品上限 512 MiB，超时 120 秒）。
- **Windows UNC 共享**：`\\nas\share\updates\myproduct`
- **`file://` URI**：`file:///E:/updates/my%20app` 或 `file://nas/share/updates`
- **本地目录**：`D:\Releases\MyProduct`

### 离线安装包检查（`--installer`）
在物理隔离（air-gapped）环境中，可向 `check`、`diff` 或 `apply` 传入 `--installer <Setup.exe>`。`check_installer_exe` 会直接检查 PE overlay 页脚（`TNPK`）并读取内嵌清单，**无需执行**安装程序二进制文件。

---

## 6. `tinpack-updater.exe` CLI 与 JSON 契约

省略 `--dir` 时，`tinpack-updater.exe` 默认使用其自身所在的目录。向任意命令添加 `--json` 即可输出结构化 JSON；发生错误时返回非零退出码并向 `stderr` 打印 `error: ...`。

### 更新生命周期命令

| 命令 | 参数 | 行为 |
|---|---|---|
| `check` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--json` | 验证更新源签名（或 PE overlay），报告是否有新版本、更新模式（`delta`/`full`）、字节大小与本地化发布说明。 |
| `diff` | `--dir`, `--source` \| `--installer` \| `--snapshot`, `--pubkey`, `--backup-dir`, `--json` | 在更新或还原快照前输出统一的 `ChangePreview`。若存在已暂存元数据，则默认对比该元数据。 |
| `stage` | `--dir`, `--source`, `--pubkey`, `--json` | 下载、校验并将更新解压至 `.tinpack-staging/`（优先增量，失败自动回退全量）。JSON 输出包含 `"staged": true` 与 `StagedUpdateMeta`。 |
| `apply` | `--dir`, `--source` \| `--installer`, `--pubkey`, `--wait-pid`, `--now`, `--relaunch`, `--no-backup`, `--backup-dir`, `--allow-downgrade`, `--json` | 等待 `--wait-pid` 退出，可选通过 Restart Manager 关闭占用进程（`--now`），除非指定 `--no-backup` 否则自动创建升级前 `.tpbak` 快照，通过 `ActionJournal` 执行原子切换，更新 `install-receipt.json`，并可选重新启动应用。 |
| `rollback` | `--dir`, `--backup-dir`, `--json` | 从备份仓库还原最近一次 `.tpbak` 快照。 |

### 快照备份子命令（`tinpack-updater backup`）

所有 `backup` 子命令均接受 `--dir`、`--backup-dir` 与 `--json`。

| 子命令 | 示例 |
|---|---|
| `create` | `tinpack-updater.exe backup create --tag "pre-patch" --lock --json` |
| `list` | `tinpack-updater.exe backup list --json` |
| `lock` | `tinpack-updater.exe backup lock <ID> --json` |
| `unlock` | `tinpack-updater.exe backup unlock <ID> --json` |
| `restore` | `tinpack-updater.exe backup restore <ID_OR_TPBAK_FILE> --json` |
| `export` | `tinpack-updater.exe backup export <ID> --out D:\usb --json` |
| `import` | `tinpack-updater.exe backup import D:\usb\snapshot.tpbak --json` |

### 端到端更新工作流示例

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

### 将 `tinpack-updater.exe` 打包进 `Setup.exe`
向 `tinpack build`（或 `tinpack release`）传入 `--updater`：

```powershell
tinpack.exe build `
  --manifest .\my-app\tinpack.toml `
  --stub .\target\release\tinpack-stub.exe `
  --updater .\target\release\tinpack-updater.exe `
  --out .\dist\MyProduct-Setup-1.0.0.exe
```

这会将 `tinpack-updater.exe` 直接打包到安装根目录，并在 64 字节 `TNPK` PE overlay 页脚中置位 `FLAG_HAS_UPDATER`。当 `manifest.update.enabled` 为 true 时，`install-receipt.json` 会记录 `update_feed_url`、`update_channel` 与 `update_public_key_ed25519`，以便 `tinpack-updater.exe` 后续无需额外参数即可直接运行。
