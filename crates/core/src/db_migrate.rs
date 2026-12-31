//! Transactional SQLite and external RDBMS migration engine.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{Result, TinPackError};
use crate::journal::{Action, ActionOutcome, ExecutionContext};
use crate::logging::now_unix;
use crate::manifest::DbMigrationDef;

const MIGRATIONS_TABLE: &str = "_tinpack_migrations";

const CREATE_MIGRATIONS_TABLE_SQL: &str = "
CREATE TABLE IF NOT EXISTS _tinpack_migrations (
    id TEXT PRIMARY KEY,
    filename TEXT NOT NULL,
    sha256 TEXT NOT NULL,
    applied_at_unix INTEGER NOT NULL
);
";

/// Kind of schema or script change reported by [`preview_db_migration`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DbDiffKind {
    CreateTable,
    AlterTable,
    CreateIndex,
    DataChange,
    MigrationScript,
    Other,
}

/// One schema or script change entry in [`DbMigrationPreview`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DbDiffEntry {
    pub object_name: String,
    pub kind: DbDiffKind,
    pub detail: String,
}

/// Dry-run preview of pending database migrations.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbMigrationPreview {
    pub id: String,
    pub engine: String,
    pub pending_scripts: Vec<String>,
    pub entries: Vec<DbDiffEntry>,
}

/// Create a transactionally consistent snapshot of a SQLite database via WAL checkpoint and
/// `VACUUM INTO`.
pub fn backup_sqlite_safe(db_path: &Path, dest_path: &Path) -> Result<()> {
    if !db_path.exists() {
        return Err(TinPackError::DbMigration(format!(
            "SQLite database not found: {}",
            db_path.display()
        )));
    }
    if let Some(parent) = dest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    if dest_path.exists() {
        fs::remove_file(dest_path).map_err(|e| TinPackError::io(dest_path, e))?;
    }

    let dest_str = dest_path.to_str().ok_or_else(|| {
        TinPackError::DbMigration(format!(
            "non-UTF-8 SQLite backup destination path: {}",
            dest_path.display()
        ))
    })?;

    let conn = Connection::open(db_path).map_err(|e| map_sqlite_err(db_path, e))?;
    if let Err(err) = conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);") {
        eprintln!(
            "tinpack: warning: WAL checkpoint skipped for {}: {err}",
            db_path.display()
        );
    }
    conn.execute("VACUUM INTO ?1", params![dest_str])
        .map_err(|e| map_sqlite_err(dest_path, e))?;
    Ok(())
}

/// Dry-run pending migrations without modifying `db_path`.
///
/// For `engine == "sqlite"`, copies `db_path` (plus `-wal`/`-shm` when present) into a temporary
/// directory, applies pending `*.sql` scripts inside transactions on the temp copy, and diffs
/// tables, columns, and indexes before vs after.
pub fn preview_db_migration(
    def: &DbMigrationDef,
    db_path: &Path,
    migrations_dir: &Path,
) -> Result<DbMigrationPreview> {
    let engine = normalize_engine(&def.engine)?;
    let scripts = list_sql_scripts(migrations_dir)?;

    if engine == "external" {
        let pending_scripts: Vec<String> = scripts.iter().map(|(name, _)| name.clone()).collect();
        let entries = pending_scripts
            .iter()
            .map(|name| DbDiffEntry {
                object_name: name.clone(),
                kind: DbDiffKind::MigrationScript,
                detail: format!("external migration script: {name}"),
            })
            .collect();
        return Ok(DbMigrationPreview {
            id: def.id.clone(),
            engine,
            pending_scripts,
            entries,
        });
    }

    let temp_dir = TempDirGuard::new("tinpack-db-preview")?;
    let temp_db = temp_dir.path().join("preview.db");
    if db_path.exists() {
        copy_sqlite_with_companions(db_path, &temp_db)?;
    }

    let mut conn = Connection::open(&temp_db).map_err(|e| map_sqlite_err(&temp_db, e))?;
    let applied = read_applied_migrations(&conn)?;
    let pending: Vec<(String, PathBuf)> = scripts
        .into_iter()
        .filter(|(name, _)| !applied.contains(name))
        .collect();

    if pending.is_empty() {
        return Ok(DbMigrationPreview {
            id: def.id.clone(),
            engine,
            pending_scripts: Vec::new(),
            entries: Vec::new(),
        });
    }

    let before = snapshot_sqlite_schema(&conn)?;
    conn.execute_batch(CREATE_MIGRATIONS_TABLE_SQL)
        .map_err(|e| map_sqlite_err(&temp_db, e))?;

    let mut dml_scripts = Vec::new();
    let pending_scripts: Vec<String> = pending.iter().map(|(name, _)| name.clone()).collect();
    for (filename, script_path) in &pending {
        let sql = fs::read_to_string(script_path).map_err(|e| TinPackError::io(script_path, e))?;
        if looks_like_dml(&sql) {
            dml_scripts.push(filename.clone());
        }
        apply_single_sqlite_migration(&mut conn, script_path, filename, &sql)?;
    }

    let after = snapshot_sqlite_schema(&conn)?;
    let entries = diff_sqlite_schema(&before, &after, &dml_scripts, &pending_scripts);

    Ok(DbMigrationPreview {
        id: def.id.clone(),
        engine,
        pending_scripts,
        entries,
    })
}

/// Transactional `Action` applying `[[db_migrations]]` for SQLite or external RDBMS runners.
pub struct ApplyDbMigrationAction {
    id: String,
    def: DbMigrationDef,
    db_path: PathBuf,
    migrations_dir: PathBuf,
    backup_path: Option<PathBuf>,
    created_new_db: bool,
    external_backup_file: Option<PathBuf>,
    external_applied: bool,
}

impl ApplyDbMigrationAction {
    #[must_use]
    pub fn new(def: DbMigrationDef, db_path: PathBuf, migrations_dir: PathBuf) -> Self {
        let id = format!("db-migrate:{}", def.id);
        Self {
            id,
            def,
            db_path,
            migrations_dir,
            backup_path: None,
            created_new_db: false,
            external_backup_file: None,
            external_applied: false,
        }
    }

    fn execute_sqlite(&mut self, ctx: &ExecutionContext<'_>) -> Result<()> {
        let scripts = list_sql_scripts(&self.migrations_dir)?;
        if scripts.is_empty() {
            return Ok(());
        }

        let db_existed = self.db_path.exists();
        if db_existed {
            let check_conn =
                Connection::open(&self.db_path).map_err(|e| map_sqlite_err(&self.db_path, e))?;
            let applied = read_applied_migrations(&check_conn)?;
            drop(check_conn);
            if scripts.iter().all(|(name, _)| applied.contains(name)) {
                return Ok(());
            }
            if self.def.backup_before_migrate {
                let bak = ctx
                    .backup_dir
                    .join(format!("db_{}.sqlite.bak", sanitize_slot(&self.def.id)));
                backup_sqlite_safe(&self.db_path, &bak)?;
                self.backup_path = Some(bak);
            }
        } else {
            if let Some(parent) = self.db_path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
            }
            self.created_new_db = true;
        }

        let run_result = self.apply_pending_sqlite_scripts(&scripts);
        if let Err(err) = run_result {
            if let Err(rb_err) = self.rollback_sqlite() {
                eprintln!(
                    "tinpack: warning: SQLite rollback failed after error for '{}': {rb_err}",
                    self.def.id
                );
            }
            return Err(err);
        }
        Ok(())
    }

    fn apply_pending_sqlite_scripts(&self, scripts: &[(String, PathBuf)]) -> Result<()> {
        let mut conn =
            Connection::open(&self.db_path).map_err(|e| map_sqlite_err(&self.db_path, e))?;
        conn.execute_batch(CREATE_MIGRATIONS_TABLE_SQL)
            .map_err(|e| map_sqlite_err(&self.db_path, e))?;
        let applied = read_applied_migrations(&conn)?;

        for (filename, script_path) in scripts {
            if applied.contains(filename) {
                continue;
            }
            let sql =
                fs::read_to_string(script_path).map_err(|e| TinPackError::io(script_path, e))?;
            apply_single_sqlite_migration(&mut conn, script_path, filename, &sql)?;
        }
        Ok(())
    }

    fn rollback_sqlite(&mut self) -> Result<()> {
        if let Some(bak) = self.backup_path.take() {
            remove_sqlite_companions(&self.db_path)?;
            if let Some(parent) = self.db_path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
            }
            fs::copy(&bak, &self.db_path).map_err(|e| TinPackError::io(&self.db_path, e))?;
        } else if self.created_new_db {
            if self.db_path.exists() {
                fs::remove_file(&self.db_path).map_err(|e| TinPackError::io(&self.db_path, e))?;
            }
            remove_sqlite_companions(&self.db_path)?;
            self.created_new_db = false;
        }
        Ok(())
    }

    fn execute_external(&mut self, ctx: &ExecutionContext<'_>) -> Result<()> {
        let backup_file = ctx
            .backup_dir
            .join(format!("db_{}.dump", sanitize_slot(&self.def.id)));
        let backup_str = backup_file.to_string_lossy().into_owned();

        if !self.def.pre_dump_cmd.trim().is_empty() {
            fs::create_dir_all(&ctx.backup_dir)
                .map_err(|e| TinPackError::io(&ctx.backup_dir, e))?;
            let cmd = self.def.pre_dump_cmd.replace("${backup_file}", &backup_str);
            run_command_line(&cmd, "pre_dump_cmd")?;
            self.external_backup_file = Some(backup_file);
        }

        let runner = self
            .def
            .runner_program
            .replace("${backup_file}", &backup_str);
        if let Err(err) = run_command_line(&runner, "runner_program") {
            self.external_applied = true;
            if let Err(rb_err) = self.rollback_external() {
                eprintln!(
                    "tinpack: warning: external DB rollback failed for '{}': {rb_err}",
                    self.def.id
                );
            }
            return Err(err);
        }
        self.external_applied = true;
        Ok(())
    }

    fn rollback_external(&mut self) -> Result<()> {
        if self.external_applied && !self.def.rollback_cmd.trim().is_empty() {
            let backup_str = self
                .external_backup_file
                .as_deref()
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default();
            let cmd = self.def.rollback_cmd.replace("${backup_file}", &backup_str);
            run_command_line(&cmd, "rollback_cmd")?;
        }
        self.external_applied = false;
        Ok(())
    }
}

impl Action for ApplyDbMigrationAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!("migrate database {} ({})", self.def.id, self.def.engine)
    }

    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        let engine = normalize_engine(&self.def.engine)?;
        if engine == "external" && self.def.runner_program.trim().is_empty() {
            return Err(TinPackError::DbMigration(format!(
                "external migration '{}' requires runner_program",
                self.def.id
            )));
        }
        Ok(())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let engine = normalize_engine(&self.def.engine)?;
        if engine == "sqlite" {
            self.execute_sqlite(ctx)?;
        } else {
            self.execute_external(ctx)?;
        }
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        let engine = normalize_engine(&self.def.engine)?;
        if engine == "sqlite" {
            self.rollback_sqlite()
        } else {
            self.rollback_external()
        }
    }
}

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Result<Self> {
        static COUNTER: AtomicU64 = AtomicU64::new(0);
        let pid = std::process::id();
        let seq = COUNTER.fetch_add(1, Ordering::Relaxed);
        let ts = now_unix();
        let path = std::env::temp_dir().join(format!("{prefix}-{pid}-{ts}-{seq}"));
        fs::create_dir_all(&path).map_err(|e| TinPackError::io(&path, e))?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        if self.path.exists()
            && let Err(err) = fs::remove_dir_all(&self.path)
        {
            eprintln!(
                "tinpack: warning: failed to remove temp dir {}: {err}",
                self.path.display()
            );
        }
    }
}

struct SqliteSchemaSnapshot {
    tables: BTreeMap<String, Vec<String>>,
    indexes: BTreeSet<String>,
}

fn normalize_engine(raw: &str) -> Result<String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "sqlite" => Ok("sqlite".to_owned()),
        "external" => Ok("external".to_owned()),
        other => Err(TinPackError::DbMigration(format!(
            "unsupported database engine '{other}'"
        ))),
    }
}

fn list_sql_scripts(migrations_dir: &Path) -> Result<Vec<(String, PathBuf)>> {
    if !migrations_dir.exists() {
        return Ok(Vec::new());
    }
    let mut scripts = Vec::new();
    let entries = fs::read_dir(migrations_dir).map_err(|e| TinPackError::io(migrations_dir, e))?;
    for entry in entries {
        let entry = entry.map_err(|e| TinPackError::io(migrations_dir, e))?;
        let path = entry.path();
        let is_sql = path.is_file()
            && path
                .extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("sql"));
        if is_sql && let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            scripts.push((name.to_owned(), path));
        }
    }
    scripts.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(scripts)
}

fn read_applied_migrations(conn: &Connection) -> Result<BTreeSet<String>> {
    let exists: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = ?1",
            params![MIGRATIONS_TABLE],
            |row| row.get(0),
        )
        .map_err(|e| {
            TinPackError::DbMigration(format!("failed to inspect migrations table: {e}"))
        })?;
    if exists == 0 {
        return Ok(BTreeSet::new());
    }
    let mut stmt = conn
        .prepare("SELECT id FROM _tinpack_migrations")
        .map_err(|e| TinPackError::DbMigration(format!("failed to query migrations table: {e}")))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|e| TinPackError::DbMigration(format!("failed to iterate migrations: {e}")))?;
    let mut applied = BTreeSet::new();
    for row in rows {
        applied.insert(
            row.map_err(|e| {
                TinPackError::DbMigration(format!("failed to read migration id: {e}"))
            })?,
        );
    }
    Ok(applied)
}

fn apply_single_sqlite_migration(
    conn: &mut Connection,
    script_path: &Path,
    filename: &str,
    sql: &str,
) -> Result<()> {
    let sha = sha256_hex(sql.as_bytes());
    let applied_at = i64::try_from(now_unix()).unwrap_or(i64::MAX);
    let tx = conn
        .transaction()
        .map_err(|e| map_sqlite_err(script_path, e))?;
    tx.execute_batch(sql)
        .map_err(|e| map_sqlite_err(script_path, e))?;
    tx.execute(
        "INSERT INTO _tinpack_migrations (id, filename, sha256, applied_at_unix) VALUES (?1, ?2, ?3, ?4)",
        params![filename, filename, sha, applied_at],
    )
    .map_err(|e| map_sqlite_err(script_path, e))?;
    tx.commit().map_err(|e| map_sqlite_err(script_path, e))?;
    Ok(())
}

fn snapshot_sqlite_schema(conn: &Connection) -> Result<SqliteSchemaSnapshot> {
    let mut tables = BTreeMap::new();
    let mut indexes = BTreeSet::new();

    let mut stmt = conn
        .prepare(
            "SELECT type, name FROM sqlite_master \
             WHERE type IN ('table', 'index') \
             AND name NOT LIKE 'sqlite_%' \
             AND name != ?1 \
             ORDER BY type, name",
        )
        .map_err(|e| TinPackError::DbMigration(format!("failed to query sqlite_master: {e}")))?;
    let objects: Vec<(String, String)> = stmt
        .query_map(params![MIGRATIONS_TABLE], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(|e| TinPackError::DbMigration(format!("failed to read sqlite_master: {e}")))?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| TinPackError::DbMigration(format!("failed to decode sqlite_master: {e}")))?;
    drop(stmt);

    for (obj_type, name) in objects {
        if obj_type == "table" {
            let cols = read_table_columns(conn, &name)?;
            tables.insert(name, cols);
        } else if obj_type == "index" {
            indexes.insert(name);
        }
    }
    Ok(SqliteSchemaSnapshot { tables, indexes })
}

fn read_table_columns(conn: &Connection, table_name: &str) -> Result<Vec<String>> {
    let quoted = table_name.replace('"', "\"\"");
    let pragma = format!("PRAGMA table_info(\"{quoted}\")");
    let mut stmt = conn.prepare(&pragma).map_err(|e| {
        TinPackError::DbMigration(format!("failed to inspect table '{table_name}': {e}"))
    })?;
    let cols = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| {
            TinPackError::DbMigration(format!("failed to read columns of '{table_name}': {e}"))
        })?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(|e| {
            TinPackError::DbMigration(format!("failed to decode column of '{table_name}': {e}"))
        })?;
    Ok(cols)
}

fn diff_sqlite_schema(
    before: &SqliteSchemaSnapshot,
    after: &SqliteSchemaSnapshot,
    dml_scripts: &[String],
    pending_scripts: &[String],
) -> Vec<DbDiffEntry> {
    let mut entries = Vec::new();
    for (table, after_cols) in &after.tables {
        match before.tables.get(table) {
            None => entries.push(DbDiffEntry {
                object_name: table.clone(),
                kind: DbDiffKind::CreateTable,
                detail: format!("create table ({})", after_cols.join(", ")),
            }),
            Some(before_cols) if before_cols != after_cols => {
                let added: Vec<&str> = after_cols
                    .iter()
                    .filter(|c| !before_cols.contains(c))
                    .map(String::as_str)
                    .collect();
                let removed: Vec<&str> = before_cols
                    .iter()
                    .filter(|c| !after_cols.contains(c))
                    .map(String::as_str)
                    .collect();
                let mut parts = Vec::new();
                if !added.is_empty() {
                    parts.push(format!("add columns: {}", added.join(", ")));
                }
                if !removed.is_empty() {
                    parts.push(format!("drop columns: {}", removed.join(", ")));
                }
                entries.push(DbDiffEntry {
                    object_name: table.clone(),
                    kind: DbDiffKind::AlterTable,
                    detail: if parts.is_empty() {
                        "reorder columns".to_owned()
                    } else {
                        parts.join("; ")
                    },
                });
            }
            Some(_) => {}
        }
    }

    for idx in &after.indexes {
        if !before.indexes.contains(idx) {
            entries.push(DbDiffEntry {
                object_name: idx.clone(),
                kind: DbDiffKind::CreateIndex,
                detail: format!("create index {idx}"),
            });
        }
    }

    for script in dml_scripts {
        entries.push(DbDiffEntry {
            object_name: script.clone(),
            kind: DbDiffKind::DataChange,
            detail: format!("data change in {script}"),
        });
    }

    if entries.is_empty() {
        for script in pending_scripts {
            entries.push(DbDiffEntry {
                object_name: script.clone(),
                kind: DbDiffKind::MigrationScript,
                detail: format!("migration script {script}"),
            });
        }
    }

    entries
}

fn looks_like_dml(sql: &str) -> bool {
    let lower = sql.to_ascii_lowercase();
    lower.contains("insert ") || lower.contains("update ") || lower.contains("delete ")
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

fn map_sqlite_err(path: &Path, err: rusqlite::Error) -> TinPackError {
    TinPackError::DbMigration(format!("SQLite error at {}: {err}", path.display()))
}

fn sqlite_companion_path(db_path: &Path, suffix: &str) -> PathBuf {
    let mut os = db_path.as_os_str().to_os_string();
    os.push(suffix);
    PathBuf::from(os)
}

fn copy_sqlite_with_companions(src: &Path, dst: &Path) -> Result<()> {
    fs::copy(src, dst).map_err(|e| TinPackError::io(dst, e))?;
    for suffix in ["-wal", "-shm"] {
        let src_comp = sqlite_companion_path(src, suffix);
        if src_comp.exists() {
            let dst_comp = sqlite_companion_path(dst, suffix);
            fs::copy(&src_comp, &dst_comp).map_err(|e| TinPackError::io(&dst_comp, e))?;
        }
    }
    Ok(())
}

fn remove_sqlite_companions(db_path: &Path) -> Result<()> {
    for suffix in ["-wal", "-shm"] {
        let comp = sqlite_companion_path(db_path, suffix);
        if comp.exists() {
            fs::remove_file(&comp).map_err(|e| TinPackError::io(&comp, e))?;
        }
    }
    Ok(())
}

fn sanitize_slot(raw: &str) -> String {
    raw.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

fn run_command_line(cmdline: &str, label: &str) -> Result<()> {
    let argv = split_command_line(cmdline);
    let Some((program, args)) = argv.split_first() else {
        return Err(TinPackError::DbMigration(format!(
            "{label} command is empty"
        )));
    };
    let mut cmd = Command::new(program);
    cmd.args(args);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let status = cmd.status().map_err(|e| {
        TinPackError::DbMigration(format!("failed to start {label} '{program}': {e}"))
    })?;
    if !status.success() {
        let code = status.code().unwrap_or(-1);
        return Err(TinPackError::DbMigration(format!(
            "{label} '{program}' exited with code {code}"
        )));
    }
    Ok(())
}

fn split_command_line(input: &str) -> Vec<String> {
    let mut args = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut quote_char = '"';
    let mut token_started = false;

    for ch in input.chars() {
        if in_quotes {
            if ch == quote_char {
                in_quotes = false;
            } else {
                cur.push(ch);
            }
        } else if ch == '"' || ch == '\'' {
            in_quotes = true;
            quote_char = ch;
            token_started = true;
        } else if ch.is_whitespace() {
            if token_started {
                args.push(std::mem::take(&mut cur));
                token_started = false;
            }
        } else {
            cur.push(ch);
            token_started = true;
        }
    }
    if token_started {
        args.push(cur);
    }
    args
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::ActionJournal;
    use crate::logging::RunLogger;

    fn make_sqlite_def() -> DbMigrationDef {
        DbMigrationDef {
            id: "main-db".to_owned(),
            engine: "sqlite".to_owned(),
            db_path: "data/app.db".to_owned(),
            migrations_dir: "migrations".to_owned(),
            backup_before_migrate: true,
            connection_env: String::new(),
            runner_program: String::new(),
            pre_dump_cmd: String::new(),
            rollback_cmd: String::new(),
            component: "core".to_owned(),
        }
    }

    #[test]
    fn backup_sqlite_safe_creates_consistent_copy_and_overwrites_dest() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("source.db");
        let dest_path = dir.path().join("backups/copy.db");

        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA journal_mode=WAL; CREATE TABLE items (id INTEGER PRIMARY KEY, name TEXT); INSERT INTO items (name) VALUES ('alpha');",
        )
        .unwrap();
        drop(conn);

        backup_sqlite_safe(&db_path, &dest_path).unwrap();
        assert!(dest_path.exists());

        // Overwrite an existing destination cleanly.
        backup_sqlite_safe(&db_path, &dest_path).unwrap();

        let bak_conn = Connection::open(&dest_path).unwrap();
        let name: String = bak_conn
            .query_row("SELECT name FROM items WHERE id = 1", [], |r| r.get(0))
            .unwrap();
        assert_eq!(name, "alpha");
    }

    #[test]
    fn preview_sqlite_migration_reports_schema_diffs_without_mutating_db() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("app.db");
        let mig_dir = dir.path().join("migrations");
        fs::create_dir_all(&mig_dir).unwrap();

        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch("CREATE TABLE users (id INTEGER PRIMARY KEY, name TEXT);")
            .unwrap();
        drop(conn);

        fs::write(
            mig_dir.join("0001_alter_and_new.sql"),
            "ALTER TABLE users ADD COLUMN email TEXT;\nCREATE TABLE alarms (id INTEGER PRIMARY KEY, code TEXT);\nCREATE INDEX idx_alarms_code ON alarms(code);\n",
        )
        .unwrap();

        let preview = preview_db_migration(&make_sqlite_def(), &db_path, &mig_dir).unwrap();
        assert_eq!(preview.pending_scripts, vec!["0001_alter_and_new.sql"]);
        assert!(preview.entries.iter().any(|e| {
            e.kind == DbDiffKind::AlterTable
                && e.object_name == "users"
                && e.detail.contains("email")
        }));
        assert!(
            preview
                .entries
                .iter()
                .any(|e| { e.kind == DbDiffKind::CreateTable && e.object_name == "alarms" })
        );
        assert!(
            preview.entries.iter().any(|e| {
                e.kind == DbDiffKind::CreateIndex && e.object_name == "idx_alarms_code"
            })
        );

        // Original DB remains untouched.
        let check = Connection::open(&db_path).unwrap();
        let cols = read_table_columns(&check, "users").unwrap();
        assert_eq!(cols, vec!["id", "name"]);
        let applied = read_applied_migrations(&check).unwrap();
        assert!(applied.is_empty());
    }

    #[test]
    fn apply_sqlite_migration_tracks_history_and_rolls_back_on_error() {
        let dir = tempfile::tempdir().unwrap();
        let db_path = dir.path().join("app.db");
        let mig_dir = dir.path().join("migrations");
        let backup_dir = dir.path().join("backup");
        fs::create_dir_all(&mig_dir).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();

        let conn = Connection::open(&db_path).unwrap();
        conn.execute_batch("CREATE TABLE settings (k TEXT PRIMARY KEY, v TEXT); INSERT INTO settings VALUES ('port', '8080');")
            .unwrap();
        drop(conn);

        fs::write(
            mig_dir.join("0001_ok.sql"),
            "CREATE TABLE events (id INTEGER PRIMARY KEY, msg TEXT);",
        )
        .unwrap();
        fs::write(
            mig_dir.join("0002_bad.sql"),
            "CREATE TABLE temp_bad (id INTEGER); THIS IS INVALID SQL;",
        )
        .unwrap();

        let logger = RunLogger::silent();
        let mut ctx = ExecutionContext {
            install_dir: dir.path().to_path_buf(),
            backup_dir: backup_dir.clone(),
            dry_run: false,
            logger: &logger,
        };
        let mut action =
            ApplyDbMigrationAction::new(make_sqlite_def(), db_path.clone(), mig_dir.clone());
        assert!(action.execute(&mut ctx).is_err());

        // Backup restored so neither 0001_ok nor 0002_bad leaked into db_path.
        let verify = Connection::open(&db_path).unwrap();
        let snap = snapshot_sqlite_schema(&verify).unwrap();
        assert!(snap.tables.contains_key("settings"));
        assert!(!snap.tables.contains_key("events"));
        assert!(!snap.tables.contains_key("temp_bad"));
        drop(verify);

        // Fix 0002_bad and run through ActionJournal.
        fs::write(
            mig_dir.join("0002_bad.sql"),
            "CREATE TABLE events_archive (id INTEGER PRIMARY KEY);",
        )
        .unwrap();
        let actions: Vec<Box<dyn Action>> = vec![Box::new(ApplyDbMigrationAction::new(
            make_sqlite_def(),
            db_path.clone(),
            mig_dir.clone(),
        ))];
        let _ = ActionJournal::execute_plan(actions, &mut ctx).unwrap();

        let verify2 = Connection::open(&db_path).unwrap();
        let applied = read_applied_migrations(&verify2).unwrap();
        assert_eq!(applied.len(), 2);
        assert!(applied.contains("0001_ok.sql"));
        assert!(applied.contains("0002_bad.sql"));

        // Second preview reports zero pending scripts.
        drop(verify2);
        let preview2 = preview_db_migration(&make_sqlite_def(), &db_path, &mig_dir).unwrap();
        assert!(preview2.pending_scripts.is_empty());
        assert!(preview2.entries.is_empty());
    }

    #[test]
    fn preview_external_migration_lists_sorted_sql_scripts() {
        let dir = tempfile::tempdir().unwrap();
        let mig_dir = dir.path().join("ext_mig");
        fs::create_dir_all(&mig_dir).unwrap();
        fs::write(mig_dir.join("0002_b.sql"), "SELECT 2;").unwrap();
        fs::write(mig_dir.join("0001_a.sql"), "SELECT 1;").unwrap();
        fs::write(mig_dir.join("README.txt"), "ignore me").unwrap();

        let mut def = make_sqlite_def();
        def.engine = "external".to_owned();
        let preview = preview_db_migration(&def, Path::new("unused"), &mig_dir).unwrap();
        assert_eq!(preview.pending_scripts, vec!["0001_a.sql", "0002_b.sql"]);
        assert_eq!(preview.entries.len(), 2);
        assert!(
            preview
                .entries
                .iter()
                .all(|e| e.kind == DbDiffKind::MigrationScript)
        );
    }

    #[test]
    fn split_command_line_handles_quotes_and_spaces() {
        let parsed =
            split_command_line(r#""C:\Program Files\App\dump.exe" --out 'C:\temp\a b.sql' --fast"#);
        assert_eq!(
            parsed,
            vec![
                r"C:\Program Files\App\dump.exe",
                "--out",
                r"C:\temp\a b.sql",
                "--fast",
            ]
        );
    }
}
