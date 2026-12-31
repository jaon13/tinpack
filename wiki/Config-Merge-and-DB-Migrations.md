<p align="right">🌐 <strong>English</strong> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ko">한국어</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-es">Español</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-zh-CN">简体中文</a> · <a href="https://github.com/jaon13/tinpack/wiki/Config-Merge-and-DB-Migrations-ja">日本語</a></p>

# Config Merge and DB Migrations

Desktop applications and workstations rarely start from a blank slate during an upgrade. TinPack provides **format-aware deep merging** for configuration files, **WAL-safe SQLite migrations**, and a unified **3-tab Pre-Flight Diff** (`ChangePreview`) before touching disk.

---

## 1. Five-Format Configuration Deep-Merge (`config_merge.rs`)

Supported formats:
- **JSON** (`.json`) — deep recursive object merge with rename/remove rules
- **YAML** (`.yaml`, `.yml`) — nested mapping merge preserving user overrides
- **TOML** (`.toml`) — key-level patching keeping unrelated sections intact
- **INI** (`.ini`, `.cfg`) — preserves user comments and existing values
- **XML** (`.xml`) — recursive element merge matching keyed `<add key="..."/>` entries

### Safety Guarantees
- **User Values Win**: New vendor keys are added; existing user-customized values are preserved unless explicitly migrated.
- **`preserve_if_modified`**: When a user modifies a template/config file outside normal schema rules, TinPack keeps the user's copy and writes the incoming version as a sidecar file for safe inspection.
- **Sensitive Key Masking**: Keys matching password, secret, token, api_key, or credential patterns (case-insensitive) are automatically masked in diff previews and logs.
- **Atomic Journal Rollback**: Every merged config write is recorded inside `ActionJournal`; if a later step fails, original configuration files are restored byte-for-byte.

---

## 2. Database Migrations (`db_migrate.rs`)

### Bundled SQLite Migrations
- Uses bundled `rusqlite` `0.41` (no external `sqlite3.dll` required).
- Tracks executed scripts inside `_tinpack_migrations`.
- Wraps migrations in SQLite transactions so errors roll back cleanly without leaving partial schema changes.
- **Non-Mutating Schema Preview**: `preview_sqlite_migration` inspects pending SQL scripts against a read-only view/copy and lists table/index changes without mutating the live database.
- **Consistent Online Backup**: `backup_sqlite_safe` uses SQLite's online backup API to snapshot active WAL-mode databases safely into `.tpbak` archives.

### External Migration Runner
For PostgreSQL, MySQL, or custom CLI migration tools, TinPack supports previewing sorted SQL scripts and executing configured external command lines with quote/space-safe argument splitting.

---

## 3. Unified 3-Tab Pre-Flight Diff (`diff.rs`)

Both headless CLI (`--diff` / `--json-progress`) and the Floating GUI (`View Changes` modal) share the exact same `ChangePreview` engine:

| Tab | Contents |
|---|---|
| **Summary** | Version transition (`from -> to`), added/modified/removed/preserved file counts, file list |
| **Config** | Color-coded key-level diffs (`Added`, `Modified`, `Kept`, `Removed`) with secret masking |
| **DB** | Pending schema/index/data operations (`CreateTable`, `CreateIndex`, etc.) |

The Diff modal supports two contexts:
- **Install / Upgrade Diff**: compares the packed payload against the currently installed receipt, config files, and database.
- **Restore Diff**: compares a selected `.tpbak` snapshot (local or imported) against the current installation before rolling back.
