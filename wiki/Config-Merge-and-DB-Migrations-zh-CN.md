<p align="right">🌐 <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations">English</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-es">Español</a> · <strong>简体中文</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ja">日本語</a></p>

# 配置合并与数据库迁移

桌面应用程序与工作站在升级时很少从零开始。TinPack 在写入磁盘之前提供**格式感知的配置文件深度合并**、**WAL 安全的 SQLite 迁移**，以及统一的 **3 标签页执行前差异预览（Pre-Flight Diff，`ChangePreview`）**。

---

## 1. 五种配置格式深度合并（`config_merge.rs`）

支持的格式：
- **JSON**（`.json`）— 支持重命名/移除规则的深层递归对象合并
- **YAML**（`.yaml`、`.yml`）— 保留用户覆盖项的嵌套映射合并
- **TOML**（`.toml`）— 键级修补，保持无关配置节完整不变
- **INI**（`.ini`、`.cfg`）— 保留用户注释与现有取值
- **XML**（`.xml`）— 基于键匹配 `<add key="..."/>` 条目的递归元素合并

### 安全保障
- **用户值优先**：新增厂商提供的默认键；除非明确执行迁移，否则保留用户已自定义的值。
- **`preserve_if_modified`**：当用户在常规模式规则之外手动修改了模板/配置文件时，TinPack 会保留用户副本，并将新版本作为旁路（sidecar）文件写出以便安全比对。
- **敏感键脱敏**：匹配 password、secret、token、api_key 或 credential 模式（不区分大小写）的键会在差异预览和日志中自动脱敏掩码。
- **原子日志回滚**：每次合并后的配置写入都会记录在 `ActionJournal` 中；若后续步骤失败，原始配置文件将按字节精确还原。

---

## 2. 数据库迁移（`db_migrate.rs`）

### 内置 SQLite 迁移
- 内置编译 `rusqlite` `0.41`（无需外部 `sqlite3.dll`）。
- 在 `_tinpack_migrations` 表中追踪已执行的脚本。
- 将迁移包裹在 SQLite 事务中，发生错误时干净回滚，不会留下部分变更的数据库结构。
- **无副作用结构预览**：`preview_sqlite_migration` 通过只读视图/副本检查待执行的 SQL 脚本，在不修改生产数据库的情况下列出表和索引变更。
- **一致性在线备份**：`backup_sqlite_safe` 调用 SQLite 在线备份 API，将运行中的 WAL 模式数据库安全快照至 `.tpbak` 归档中。

### 外部迁移执行器
针对 PostgreSQL、MySQL 或自定义 CLI 迁移工具，TinPack 支持预览按序排列的 SQL 脚本，并执行所配置的外部命令行（安全解析引号与空格参数）。

---

## 3. 统一的 3 标签页执行前差异预览（`diff.rs`）

无头 CLI（`--diff` / `--json-progress`）与 Design B 图形界面（*查看变更*弹窗）共享同一套 `ChangePreview` 引擎：

| 标签页 | 内容 |
|---|---|
| **Summary（摘要）** | 版本变更（`from -> to`）、新增/修改/移除/保留文件计数及文件列表 |
| **Config（配置）** | 着色区分的键级差异（`Added`、`Modified`、`Kept`、`Removed`），敏感项自动脱敏 |
| **DB（数据库）** | 待执行的架构/索引/数据操作（`CreateTable`、`CreateIndex` 等） |

差异预览弹窗支持两种上下文：
- **安装 / 升级差异**：将打包负载与当前已安装记录（receipt）、配置文件及数据库进行对比。
- **还原差异**：在执行回滚前，将选中的 `.tpbak` 快照（本地或导入）与当前安装环境进行对比。
