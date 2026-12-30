//! Structured config deep-merge engine for JSON, TOML, INI, XML, and YAML.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Result, TinPackError};
use crate::journal::{Action, ActionOutcome, ExecutionContext};
use crate::manifest::ConfigUpdateDef;

/// Kind of change reported for a single configuration key path in [`ConfigMergePreview`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigDiffKind {
    Added,
    Modified,
    Kept,
    Removed,
}

/// One key-level entry in a configuration merge preview (sensitive values are masked).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigDiffEntry {
    pub key_path: String,
    pub kind: ConfigDiffKind,
    pub old_value: Option<String>,
    pub new_value: Option<String>,
}

/// Preview result produced by [`preview_config_update`].
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConfigMergePreview {
    pub id: String,
    pub path: String,
    pub format: String,
    pub strategy: String,
    pub entries: Vec<ConfigDiffEntry>,
    pub merged_content: String,
}

const SENSITIVE_KEYWORDS: &[&str] = &[
    "password",
    "passwd",
    "token",
    "secret",
    "apikey",
    "api_key",
    "connectionstring",
    "connection_string",
];

const MASKED_VALUE: &str = "***";

/// Return `true` when `key_path` appears to hold a secret value that must be masked in diffs.
#[must_use]
pub fn is_sensitive_key(key_path: &str) -> bool {
    let lower = key_path.to_ascii_lowercase();
    SENSITIVE_KEYWORDS.iter().any(|kw| lower.contains(kw))
}

fn mask_value(key_path: &str, value: &str) -> String {
    if is_sensitive_key(key_path) {
        MASKED_VALUE.to_owned()
    } else {
        value.to_owned()
    }
}

/// Compute a structured merge preview between an optional `existing_path` and `source_path`.
///
/// Sensitive values are masked in `entries`, while `merged_content` always retains the real
/// unmasked configuration values.
pub fn preview_config_update(
    def: &ConfigUpdateDef,
    existing_path: &Path,
    source_path: &Path,
) -> Result<ConfigMergePreview> {
    let format = normalize_format(&def.format)?;
    let strategy = normalize_strategy(&def.strategy)?;

    let source_text =
        fs::read_to_string(source_path).map_err(|e| TinPackError::io(source_path, e))?;
    let existing_text = if existing_path.exists() {
        Some(fs::read_to_string(existing_path).map_err(|e| TinPackError::io(existing_path, e))?)
    } else {
        None
    };

    let (entries, merged_content) = match strategy {
        Strategy::PreserveIfModified => {
            preview_preserve(def, format, existing_text.as_deref(), &source_text)?
        }
        Strategy::DeepMerge => {
            merge_by_format(def, format, existing_text.as_deref(), &source_text, false)?
        }
        Strategy::Patch => {
            merge_by_format(def, format, existing_text.as_deref(), &source_text, true)?
        }
    };

    Ok(ConfigMergePreview {
        id: def.id.clone(),
        path: def.path.clone(),
        format: format.as_str().to_owned(),
        strategy: strategy.as_str().to_owned(),
        entries,
        merged_content,
    })
}

/// Transactional `Action` applying a `[[config_updates]]` definition with backup and rollback.
pub struct ApplyConfigUpdateAction {
    id: String,
    def: ConfigUpdateDef,
    source_path: PathBuf,
    backup_path: Option<PathBuf>,
    written_path: Option<PathBuf>,
    created_new: bool,
}

impl ApplyConfigUpdateAction {
    #[must_use]
    pub fn new(def: ConfigUpdateDef, source_path: PathBuf) -> Self {
        let id = format!("config-update:{}", def.id);
        Self {
            id,
            def,
            source_path,
            backup_path: None,
            written_path: None,
            created_new: false,
        }
    }
}

impl Action for ApplyConfigUpdateAction {
    fn id(&self) -> &str {
        &self.id
    }

    fn describe(&self) -> String {
        format!(
            "update config {} ({}/{})",
            self.def.path, self.def.format, self.def.strategy
        )
    }

    fn preflight(&self, _ctx: &ExecutionContext<'_>) -> Result<()> {
        normalize_format(&self.def.format)?;
        normalize_strategy(&self.def.strategy)?;
        if !self.source_path.exists() {
            return Err(TinPackError::ConfigMerge(format!(
                "source config file missing: {}",
                self.source_path.display()
            )));
        }
        Ok(())
    }

    fn execute(&mut self, ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
        let strategy = normalize_strategy(&self.def.strategy)?;
        let target = resolve_target_path(&ctx.install_dir, &self.def.path);

        if strategy == Strategy::PreserveIfModified {
            self.execute_preserve(ctx, &target)?;
            return Ok(ActionOutcome::default());
        }

        let preview = preview_config_update(&self.def, &target, &self.source_path)?;
        if target.exists() {
            let bak = config_backup_slot(&ctx.backup_dir, &self.def.id, &self.def.path);
            copy_with_parents(&target, &bak)?;
            self.backup_path = Some(bak);
        } else {
            self.created_new = true;
        }
        write_atomic_text(&target, &preview.merged_content)?;
        self.written_path = Some(target);
        Ok(ActionOutcome::default())
    }

    fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
        if let Some(bak) = self.backup_path.take()
            && let Some(dest) = self.written_path.take()
        {
            copy_with_parents(&bak, &dest)?;
        } else if self.created_new
            && let Some(dest) = self.written_path.take()
            && dest.exists()
        {
            fs::remove_file(&dest).map_err(|e| TinPackError::io(&dest, e))?;
        }
        Ok(())
    }
}

impl ApplyConfigUpdateAction {
    fn execute_preserve(&mut self, ctx: &ExecutionContext<'_>, target: &Path) -> Result<()> {
        let dest = if target.exists() {
            let sidecar = sidecar_new_path(target);
            if sidecar.exists() {
                let bak = config_backup_slot(
                    &ctx.backup_dir,
                    &self.def.id,
                    &format!("{}.new", self.def.path),
                );
                copy_with_parents(&sidecar, &bak)?;
                self.backup_path = Some(bak);
            } else {
                self.created_new = true;
            }
            sidecar
        } else {
            self.created_new = true;
            target.to_path_buf()
        };
        copy_with_parents(&self.source_path, &dest)?;
        self.written_path = Some(dest);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConfigFormat {
    Json,
    Toml,
    Ini,
    Xml,
    Yaml,
}

impl ConfigFormat {
    fn as_str(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Toml => "toml",
            Self::Ini => "ini",
            Self::Xml => "xml",
            Self::Yaml => "yaml",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Strategy {
    DeepMerge,
    Patch,
    PreserveIfModified,
}

impl Strategy {
    fn as_str(self) -> &'static str {
        match self {
            Self::DeepMerge => "deep_merge",
            Self::Patch => "patch",
            Self::PreserveIfModified => "preserve_if_modified",
        }
    }
}

fn normalize_format(raw: &str) -> Result<ConfigFormat> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "json" => Ok(ConfigFormat::Json),
        "toml" => Ok(ConfigFormat::Toml),
        "ini" => Ok(ConfigFormat::Ini),
        "xml" => Ok(ConfigFormat::Xml),
        "yaml" | "yml" => Ok(ConfigFormat::Yaml),
        other => Err(TinPackError::ConfigMerge(format!(
            "unsupported config format '{other}'"
        ))),
    }
}

fn normalize_strategy(raw: &str) -> Result<Strategy> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "" | "deep_merge" => Ok(Strategy::DeepMerge),
        "patch" => Ok(Strategy::Patch),
        "preserve_if_modified" => Ok(Strategy::PreserveIfModified),
        other => Err(TinPackError::ConfigMerge(format!(
            "unsupported config merge strategy '{other}'"
        ))),
    }
}

fn preview_preserve(
    def: &ConfigUpdateDef,
    format: ConfigFormat,
    existing_text: Option<&str>,
    source_text: &str,
) -> Result<(Vec<ConfigDiffEntry>, String)> {
    let source_map = flatten_by_format(format, source_text)?;
    let Some(existing) = existing_text else {
        let entries = diff_maps(&BTreeMap::new(), &source_map);
        return Ok((entries, source_text.to_owned()));
    };

    let mut entries = Vec::new();
    match flatten_by_format(format, existing) {
        Ok(existing_map) => {
            for (k, v) in &existing_map {
                let masked = mask_value(k, v);
                entries.push(ConfigDiffEntry {
                    key_path: k.clone(),
                    kind: ConfigDiffKind::Kept,
                    old_value: Some(masked.clone()),
                    new_value: Some(masked),
                });
            }
            for (k, v) in &source_map {
                if !existing_map.contains_key(k) {
                    entries.push(ConfigDiffEntry {
                        key_path: k.clone(),
                        kind: ConfigDiffKind::Kept,
                        old_value: None,
                        new_value: Some(mask_value(k, v)),
                    });
                }
            }
        }
        Err(_) => {
            entries.push(ConfigDiffEntry {
                key_path: def.path.clone(),
                kind: ConfigDiffKind::Kept,
                old_value: None,
                new_value: Some(format!("{}.new", def.path)),
            });
        }
    }
    Ok((entries, existing.to_owned()))
}

fn flatten_by_format(format: ConfigFormat, text: &str) -> Result<BTreeMap<String, String>> {
    match format {
        ConfigFormat::Json => {
            let val: serde_json::Value = serde_json::from_str(strip_bom(text))
                .map_err(|e| TinPackError::ConfigMerge(format!("invalid JSON: {e}")))?;
            let mut out = BTreeMap::new();
            flatten_json("", &val, &mut out);
            Ok(out)
        }
        ConfigFormat::Toml => {
            let val: toml::Value = toml::from_str(strip_bom(text))
                .map_err(|e| TinPackError::ConfigMerge(format!("invalid TOML: {e}")))?;
            let mut out = BTreeMap::new();
            flatten_toml("", &val, &mut out);
            Ok(out)
        }
        ConfigFormat::Ini => Ok(IniDoc::parse(text).to_map()),
        ConfigFormat::Xml => {
            let doc = XmlDoc::parse(text)?;
            let mut out = BTreeMap::new();
            doc.flatten(&mut out);
            Ok(out)
        }
        ConfigFormat::Yaml => {
            let val = parse_yaml(text)?;
            let mut out = BTreeMap::new();
            flatten_yaml("", &val, &mut out);
            Ok(out)
        }
    }
}

fn merge_by_format(
    def: &ConfigUpdateDef,
    format: ConfigFormat,
    existing_text: Option<&str>,
    source_text: &str,
    overwrite: bool,
) -> Result<(Vec<ConfigDiffEntry>, String)> {
    match format {
        ConfigFormat::Json => merge_json_doc(def, existing_text, source_text, overwrite),
        ConfigFormat::Toml => merge_toml_doc(def, existing_text, source_text, overwrite),
        ConfigFormat::Ini => Ok(merge_ini_doc(def, existing_text, source_text, overwrite)),
        ConfigFormat::Xml => merge_xml_doc(def, existing_text, source_text, overwrite),
        ConfigFormat::Yaml => merge_yaml_doc(def, existing_text, source_text, overwrite),
    }
}

fn diff_maps(
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) -> Vec<ConfigDiffEntry> {
    let mut keys = BTreeSet::new();
    keys.extend(before.keys().cloned());
    keys.extend(after.keys().cloned());

    let mut entries = Vec::with_capacity(keys.len());
    for key in keys {
        match (before.get(&key), after.get(&key)) {
            (None, Some(new_v)) => entries.push(ConfigDiffEntry {
                kind: ConfigDiffKind::Added,
                old_value: None,
                new_value: Some(mask_value(&key, new_v)),
                key_path: key,
            }),
            (Some(old_v), None) => entries.push(ConfigDiffEntry {
                kind: ConfigDiffKind::Removed,
                old_value: Some(mask_value(&key, old_v)),
                new_value: None,
                key_path: key,
            }),
            (Some(old_v), Some(new_v)) if old_v == new_v => entries.push(ConfigDiffEntry {
                kind: ConfigDiffKind::Kept,
                old_value: Some(mask_value(&key, old_v)),
                new_value: Some(mask_value(&key, new_v)),
                key_path: key,
            }),
            (Some(old_v), Some(new_v)) => entries.push(ConfigDiffEntry {
                kind: ConfigDiffKind::Modified,
                old_value: Some(mask_value(&key, old_v)),
                new_value: Some(mask_value(&key, new_v)),
                key_path: key,
            }),
            (None, None) => {}
        }
    }
    entries
}

fn join_key(prefix: &str, segment: &str) -> String {
    if prefix.is_empty() {
        segment.to_owned()
    } else {
        format!("{prefix}.{segment}")
    }
}

fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

fn resolve_target_path(install_dir: &Path, raw: &str) -> PathBuf {
    let p = Path::new(raw);
    if p.is_absolute() {
        p.to_path_buf()
    } else {
        install_dir.join(p)
    }
}

fn sidecar_new_path(target: &Path) -> PathBuf {
    let mut os = target.as_os_str().to_os_string();
    os.push(".new");
    PathBuf::from(os)
}

fn config_backup_slot(backup_dir: &Path, id: &str, rel_path: &str) -> PathBuf {
    let safe_id = sanitize_slot(id);
    let safe_rel = sanitize_slot(rel_path);
    backup_dir.join(format!("config_{safe_id}_{safe_rel}"))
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

fn copy_with_parents(src: &Path, dest: &Path) -> Result<()> {
    if let Some(parent) = dest.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    fs::copy(src, dest).map_err(|e| TinPackError::io(dest, e))?;
    Ok(())
}

fn write_atomic_text(target: &Path, content: &str) -> Result<()> {
    if let Some(parent) = target.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
    }
    let mut tmp_name = target
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    tmp_name.push(".tinpack.tmp");
    let tmp_path = target.with_file_name(tmp_name);
    fs::write(&tmp_path, content.as_bytes()).map_err(|e| TinPackError::io(&tmp_path, e))?;
    if let Err(err) = fs::rename(&tmp_path, target) {
        if let Err(rm_err) = fs::remove_file(&tmp_path) {
            eprintln!(
                "tinpack: warning: failed to remove temp config {}: {rm_err}",
                tmp_path.display()
            );
        }
        return Err(TinPackError::io(target, err));
    }
    Ok(())
}

// ============================================================================
// JSON merge (via serde_json)
// ============================================================================

fn merge_json_doc(
    def: &ConfigUpdateDef,
    existing_text: Option<&str>,
    source_text: &str,
    overwrite: bool,
) -> Result<(Vec<ConfigDiffEntry>, String)> {
    let source: serde_json::Value = serde_json::from_str(strip_bom(source_text))
        .map_err(|e| TinPackError::ConfigMerge(format!("invalid source JSON: {e}")))?;
    let mut orig_map = BTreeMap::new();
    let mut working = match existing_text {
        Some(text) => {
            let val: serde_json::Value = serde_json::from_str(strip_bom(text))
                .map_err(|e| TinPackError::ConfigMerge(format!("invalid existing JSON: {e}")))?;
            flatten_json("", &val, &mut orig_map);
            val
        }
        None => serde_json::Value::Object(serde_json::Map::new()),
    };

    for (old_k, new_k) in &def.rename_keys {
        if let Some(val) = json_remove_path(&mut working, old_k)
            && json_get_path(&working, new_k).is_none()
        {
            json_set_path(&mut working, new_k, val);
        }
    }
    json_merge_value(&mut working, source, overwrite);
    for key in &def.remove_keys {
        let _ = json_remove_path(&mut working, key);
    }

    let mut merged_map = BTreeMap::new();
    flatten_json("", &working, &mut merged_map);
    let mut rendered = serde_json::to_string_pretty(&working)?;
    rendered.push('\n');
    Ok((diff_maps(&orig_map, &merged_map), rendered))
}

fn json_merge_value(existing: &mut serde_json::Value, source: serde_json::Value, overwrite: bool) {
    match (existing, source) {
        (serde_json::Value::Object(dst), serde_json::Value::Object(src)) => {
            for (k, sv) in src {
                match dst.get_mut(&k) {
                    Some(dv) => json_merge_value(dv, sv, overwrite),
                    None => {
                        dst.insert(k, sv);
                    }
                }
            }
        }
        (dst, src) if overwrite => {
            *dst = src;
        }
        _ => {}
    }
}

fn json_get_path<'a>(root: &'a serde_json::Value, path: &str) -> Option<&'a serde_json::Value> {
    let mut cur = root;
    for seg in path.split('.').filter(|s| !s.is_empty()) {
        cur = cur.as_object()?.get(seg)?;
    }
    Some(cur)
}

fn json_remove_path(root: &mut serde_json::Value, path: &str) -> Option<serde_json::Value> {
    let parts: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let (&last, parents) = parts.split_last()?;
    let mut cur = root;
    for seg in parents {
        cur = cur.as_object_mut()?.get_mut(*seg)?;
    }
    cur.as_object_mut()?.remove(last)
}

fn json_set_path(root: &mut serde_json::Value, path: &str, value: serde_json::Value) {
    let parts: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let Some((&last, parents)) = parts.split_last() else {
        return;
    };
    let mut cur = root;
    for seg in parents {
        if !cur.is_object() {
            *cur = serde_json::Value::Object(serde_json::Map::new());
        }
        if let serde_json::Value::Object(map) = cur {
            cur = map
                .entry((*seg).to_owned())
                .or_insert_with(|| serde_json::Value::Object(serde_json::Map::new()));
        }
    }
    if !cur.is_object() {
        *cur = serde_json::Value::Object(serde_json::Map::new());
    }
    if let serde_json::Value::Object(map) = cur {
        map.insert(last.to_owned(), value);
    }
}

fn flatten_json(prefix: &str, val: &serde_json::Value, out: &mut BTreeMap<String, String>) {
    match val {
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                flatten_json(&join_key(prefix, k), v, out);
            }
        }
        serde_json::Value::String(s) => {
            out.insert(prefix.to_owned(), s.clone());
        }
        other => {
            if let Ok(encoded) = serde_json::to_string(other) {
                out.insert(prefix.to_owned(), encoded);
            }
        }
    }
}

// ============================================================================
// TOML merge (via toml crate)
// ============================================================================

fn merge_toml_doc(
    def: &ConfigUpdateDef,
    existing_text: Option<&str>,
    source_text: &str,
    overwrite: bool,
) -> Result<(Vec<ConfigDiffEntry>, String)> {
    let source: toml::Value = toml::from_str(strip_bom(source_text))
        .map_err(|e| TinPackError::ConfigMerge(format!("invalid source TOML: {e}")))?;
    let mut orig_map = BTreeMap::new();
    let mut working = match existing_text {
        Some(text) => {
            let val: toml::Value = toml::from_str(strip_bom(text))
                .map_err(|e| TinPackError::ConfigMerge(format!("invalid existing TOML: {e}")))?;
            flatten_toml("", &val, &mut orig_map);
            val
        }
        None => toml::Value::Table(toml::map::Map::new()),
    };

    for (old_k, new_k) in &def.rename_keys {
        if let Some(val) = toml_remove_path(&mut working, old_k)
            && toml_get_path(&working, new_k).is_none()
        {
            toml_set_path(&mut working, new_k, val);
        }
    }
    toml_merge_value(&mut working, source, overwrite);
    for key in &def.remove_keys {
        let _ = toml_remove_path(&mut working, key);
    }

    let mut merged_map = BTreeMap::new();
    flatten_toml("", &working, &mut merged_map);
    let rendered = toml::to_string_pretty(&working)
        .map_err(|e| TinPackError::ConfigMerge(format!("failed to serialize TOML: {e}")))?;
    Ok((diff_maps(&orig_map, &merged_map), rendered))
}

fn toml_merge_value(existing: &mut toml::Value, source: toml::Value, overwrite: bool) {
    match (existing, source) {
        (toml::Value::Table(dst), toml::Value::Table(src)) => {
            for (k, sv) in src {
                match dst.get_mut(&k) {
                    Some(dv) => toml_merge_value(dv, sv, overwrite),
                    None => {
                        dst.insert(k, sv);
                    }
                }
            }
        }
        (dst, src) if overwrite => {
            *dst = src;
        }
        _ => {}
    }
}

fn toml_get_path<'a>(root: &'a toml::Value, path: &str) -> Option<&'a toml::Value> {
    let mut cur = root;
    for seg in path.split('.').filter(|s| !s.is_empty()) {
        cur = cur.as_table()?.get(seg)?;
    }
    Some(cur)
}

fn toml_remove_path(root: &mut toml::Value, path: &str) -> Option<toml::Value> {
    let parts: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let (&last, parents) = parts.split_last()?;
    let mut cur = root;
    for seg in parents {
        cur = cur.as_table_mut()?.get_mut(*seg)?;
    }
    cur.as_table_mut()?.remove(last)
}

fn toml_set_path(root: &mut toml::Value, path: &str, value: toml::Value) {
    let parts: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let Some((&last, parents)) = parts.split_last() else {
        return;
    };
    let mut cur = root;
    for seg in parents {
        if !cur.is_table() {
            *cur = toml::Value::Table(toml::map::Map::new());
        }
        if let toml::Value::Table(map) = cur {
            cur = map
                .entry((*seg).to_owned())
                .or_insert_with(|| toml::Value::Table(toml::map::Map::new()));
        }
    }
    if !cur.is_table() {
        *cur = toml::Value::Table(toml::map::Map::new());
    }
    if let toml::Value::Table(map) = cur {
        map.insert(last.to_owned(), value);
    }
}

fn flatten_toml(prefix: &str, val: &toml::Value, out: &mut BTreeMap<String, String>) {
    match val {
        toml::Value::Table(map) => {
            for (k, v) in map {
                flatten_toml(&join_key(prefix, k), v, out);
            }
        }
        toml::Value::String(s) => {
            out.insert(prefix.to_owned(), s.clone());
        }
        other => {
            out.insert(prefix.to_owned(), other.to_string());
        }
    }
}

// ============================================================================
// Pure-Rust INI parser / merger (preserves comments and section order)
// ============================================================================

#[derive(Debug, Clone)]
enum IniLine {
    Raw(String),
    Section(String),
    Entry {
        section: String,
        key: String,
        value: String,
        sep: char,
    },
}

#[derive(Debug, Clone, Default)]
struct IniDoc {
    lines: Vec<IniLine>,
}

impl IniDoc {
    fn parse(text: &str) -> Self {
        let mut lines = Vec::new();
        let mut current_section = String::new();
        for raw_line in strip_bom(text).lines() {
            let line = raw_line.trim_end_matches('\r');
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with(';') || trimmed.starts_with('#') {
                lines.push(IniLine::Raw(line.to_owned()));
            } else if let Some(inner) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']'))
            {
                current_section = inner.trim().to_owned();
                lines.push(IniLine::Section(current_section.clone()));
            } else if let Some((k, v, sep)) = split_ini_kv(line) {
                lines.push(IniLine::Entry {
                    section: current_section.clone(),
                    key: k.trim().to_owned(),
                    value: v.trim().to_owned(),
                    sep,
                });
            } else {
                lines.push(IniLine::Raw(line.to_owned()));
            }
        }
        Self { lines }
    }

    fn entries_ordered(&self) -> Vec<(String, String, String)> {
        self.lines
            .iter()
            .filter_map(|line| match line {
                IniLine::Entry {
                    section,
                    key,
                    value,
                    ..
                } => Some((section.clone(), key.clone(), value.clone())),
                _ => None,
            })
            .collect()
    }

    fn to_map(&self) -> BTreeMap<String, String> {
        let mut map = BTreeMap::new();
        for (sec, key, val) in self.entries_ordered() {
            map.insert(join_key(&sec, &key), val);
        }
        map
    }

    fn contains(&self, section: &str, key: &str) -> bool {
        self.lines.iter().any(|line| {
            matches!(
                line,
                IniLine::Entry { section: s, key: k, .. } if s == section && k == key
            )
        })
    }

    fn remove(&mut self, section: &str, key: &str) -> Option<String> {
        let pos = self.lines.iter().position(|line| {
            matches!(
                line,
                IniLine::Entry { section: s, key: k, .. } if s == section && k == key
            )
        })?;
        match self.lines.remove(pos) {
            IniLine::Entry { value, .. } => Some(value),
            _ => None,
        }
    }

    fn set(&mut self, section: &str, key: &str, value: &str) {
        for line in &mut self.lines {
            if let IniLine::Entry {
                section: s,
                key: k,
                value: v,
                ..
            } = line
                && s == section
                && k == key
            {
                *v = value.to_owned();
                return;
            }
        }

        let new_entry = IniLine::Entry {
            section: section.to_owned(),
            key: key.to_owned(),
            value: value.to_owned(),
            sep: '=',
        };

        if section.is_empty() {
            let insert_at = self
                .lines
                .iter()
                .position(|l| matches!(l, IniLine::Section(_)))
                .unwrap_or(self.lines.len());
            self.lines.insert(insert_at, new_entry);
            return;
        }

        if let Some(sec_idx) = self
            .lines
            .iter()
            .position(|l| matches!(l, IniLine::Section(s) if s == section))
        {
            let mut insert_at = sec_idx + 1;
            let mut last_non_blank = sec_idx + 1;
            while insert_at < self.lines.len() {
                match &self.lines[insert_at] {
                    IniLine::Section(_) => break,
                    IniLine::Raw(r) if r.trim().is_empty() => {}
                    _ => last_non_blank = insert_at + 1,
                }
                insert_at += 1;
            }
            self.lines.insert(last_non_blank, new_entry);
        } else {
            if let Some(last) = self.lines.last()
                && !matches!(last, IniLine::Raw(r) if r.trim().is_empty())
            {
                self.lines.push(IniLine::Raw(String::new()));
            }
            self.lines.push(IniLine::Section(section.to_owned()));
            self.lines.push(new_entry);
        }
    }

    fn render(&self) -> String {
        let mut out = String::new();
        for line in &self.lines {
            match line {
                IniLine::Raw(raw) => out.push_str(raw),
                IniLine::Section(sec) => {
                    out.push('[');
                    out.push_str(sec);
                    out.push(']');
                }
                IniLine::Entry {
                    key, value, sep, ..
                } => {
                    out.push_str(key);
                    if *sep == '=' {
                        out.push_str(" = ");
                    } else {
                        out.push_str(": ");
                    }
                    out.push_str(value);
                }
            }
            out.push('\n');
        }
        out
    }
}

fn split_ini_kv(line: &str) -> Option<(&str, &str, char)> {
    let eq = line.find('=');
    let col = line.find(':');
    match (eq, col) {
        (Some(i), Some(j)) if i <= j => Some((&line[..i], &line[i + 1..], '=')),
        (Some(i), None) => Some((&line[..i], &line[i + 1..], '=')),
        (_, Some(j)) => Some((&line[..j], &line[j + 1..], ':')),
        (None, None) => None,
    }
}

fn split_section_key(full: &str) -> (&str, &str) {
    full.rsplit_once('.').unwrap_or(("", full))
}

fn merge_ini_doc(
    def: &ConfigUpdateDef,
    existing_text: Option<&str>,
    source_text: &str,
    overwrite: bool,
) -> (Vec<ConfigDiffEntry>, String) {
    let source = IniDoc::parse(source_text);
    let mut working = existing_text.map(IniDoc::parse).unwrap_or_default();
    let orig_map = working.to_map();

    for (old_k, new_k) in &def.rename_keys {
        let (old_sec, old_key) = split_section_key(old_k);
        let (new_sec, new_key) = split_section_key(new_k);
        if let Some(val) = working.remove(old_sec, old_key)
            && !working.contains(new_sec, new_key)
        {
            working.set(new_sec, new_key, &val);
        }
    }

    for (sec, key, val) in source.entries_ordered() {
        if overwrite || !working.contains(&sec, &key) {
            working.set(&sec, &key, &val);
        }
    }

    for full in &def.remove_keys {
        let (sec, key) = split_section_key(full);
        let _ = working.remove(sec, key);
    }

    let merged_map = working.to_map();
    (diff_maps(&orig_map, &merged_map), working.render())
}

// ============================================================================
// Pure-Rust YAML subset parser / merger (order-preserving)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum YamlScalarStyle {
    Plain,
    DoubleQuoted,
    SingleQuoted,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum YamlValue {
    Map(Vec<(String, YamlValue)>),
    Seq(Vec<YamlValue>),
    Scalar {
        value: String,
        style: YamlScalarStyle,
    },
    Null,
}

fn parse_yaml(text: &str) -> Result<YamlValue> {
    let mut lines: Vec<(usize, String)> = Vec::new();
    for raw_line in strip_bom(text).lines() {
        let no_cr = raw_line.trim_end_matches('\r');
        let cleaned = strip_yaml_comment(no_cr);
        let trimmed = cleaned.trim();
        if trimmed.is_empty() || trimmed == "---" || trimmed == "..." {
            continue;
        }
        let indent = cleaned.bytes().take_while(|b| *b == b' ').count();
        if no_cr[..indent].contains('\t') {
            return Err(TinPackError::ConfigMerge(
                "YAML indentation must not use tabs".to_owned(),
            ));
        }
        lines.push((indent, trimmed.to_owned()));
    }
    if lines.is_empty() {
        return Ok(YamlValue::Map(Vec::new()));
    }
    let mut pos = 0;
    let base_indent = lines[0].0;
    parse_yaml_block(&lines, &mut pos, base_indent)
}

fn parse_yaml_block(
    lines: &[(usize, String)],
    pos: &mut usize,
    min_indent: usize,
) -> Result<YamlValue> {
    if *pos >= lines.len() {
        return Ok(YamlValue::Null);
    }
    let (_, first) = &lines[*pos];
    if is_yaml_seq_item(first) {
        parse_yaml_seq(lines, pos, min_indent)
    } else if split_yaml_kv(first).is_some() {
        parse_yaml_map(lines, pos, min_indent)
    } else {
        *pos += 1;
        Ok(parse_yaml_scalar(first))
    }
}

fn parse_yaml_seq(
    lines: &[(usize, String)],
    pos: &mut usize,
    seq_indent: usize,
) -> Result<YamlValue> {
    let mut items = Vec::new();
    while *pos < lines.len() {
        let (indent, text) = &lines[*pos];
        if *indent < seq_indent || (*indent == seq_indent && !is_yaml_seq_item(text)) {
            break;
        }
        if *indent != seq_indent {
            return Err(TinPackError::ConfigMerge(format!(
                "unexpected YAML sequence indentation near '{text}'"
            )));
        }
        let rest = text
            .strip_prefix('-')
            .unwrap_or(text)
            .trim_start()
            .to_owned();
        *pos += 1;

        if rest.is_empty() {
            if let Some((next_indent, _)) = lines.get(*pos)
                && *next_indent > seq_indent
            {
                items.push(parse_yaml_block(lines, pos, *next_indent)?);
            } else {
                items.push(YamlValue::Null);
            }
        } else if let Some((k, v)) = split_yaml_kv(&rest) {
            let mut map_entries = Vec::new();
            let first_val = parse_yaml_map_rhs(lines, pos, seq_indent, v)?;
            map_entries.push((unquote_yaml_key(k), first_val));
            if let Some((next_indent, _)) = lines.get(*pos)
                && *next_indent > seq_indent
                && let YamlValue::Map(more) = parse_yaml_map(lines, pos, *next_indent)?
            {
                map_entries.extend(more);
            }
            items.push(YamlValue::Map(map_entries));
        } else {
            items.push(parse_yaml_scalar(&rest));
        }
    }
    Ok(YamlValue::Seq(items))
}

fn parse_yaml_map(
    lines: &[(usize, String)],
    pos: &mut usize,
    map_indent: usize,
) -> Result<YamlValue> {
    let mut entries = Vec::new();
    while *pos < lines.len() {
        let (indent, text) = &lines[*pos];
        if *indent < map_indent {
            break;
        }
        if *indent != map_indent {
            return Err(TinPackError::ConfigMerge(format!(
                "unexpected YAML mapping indentation near '{text}'"
            )));
        }
        if is_yaml_seq_item(text) {
            break;
        }
        let Some((raw_key, rest)) = split_yaml_kv(text) else {
            return Err(TinPackError::ConfigMerge(format!(
                "expected 'key: value' in YAML near '{text}'"
            )));
        };
        let key = unquote_yaml_key(raw_key);
        let rest_owned = rest.to_owned();
        *pos += 1;

        let value = parse_yaml_map_rhs(lines, pos, map_indent, &rest_owned)?;
        if let Some((_, existing_val)) = entries.iter_mut().find(|(k, _)| k == &key) {
            *existing_val = value;
        } else {
            entries.push((key, value));
        }
    }
    Ok(YamlValue::Map(entries))
}

fn parse_yaml_map_rhs(
    lines: &[(usize, String)],
    pos: &mut usize,
    key_indent: usize,
    rest: &str,
) -> Result<YamlValue> {
    let trimmed = rest.trim();
    if !trimmed.is_empty() {
        return Ok(parse_yaml_scalar(trimmed));
    }
    if let Some((next_indent, next_text)) = lines.get(*pos) {
        if *next_indent > key_indent {
            return parse_yaml_block(lines, pos, *next_indent);
        }
        if *next_indent == key_indent && is_yaml_seq_item(next_text) {
            return parse_yaml_seq(lines, pos, *next_indent);
        }
    }
    Ok(YamlValue::Null)
}

fn is_yaml_seq_item(trimmed: &str) -> bool {
    trimmed == "-" || trimmed.starts_with("- ")
}

fn strip_yaml_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_double && b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
            continue;
        }
        if b == b'"' && !in_single {
            in_double = !in_double;
            continue;
        }
        if b == b'#'
            && !in_single
            && !in_double
            && (idx == 0 || bytes[idx - 1] == b' ' || bytes[idx - 1] == b'\t')
        {
            return &line[..idx];
        }
    }
    line
}

fn split_yaml_kv(line: &str) -> Option<(&str, &str)> {
    let bytes = line.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for (idx, &b) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if in_double && b == b'\\' {
            escaped = true;
            continue;
        }
        if b == b'\'' && !in_double {
            in_single = !in_single;
            continue;
        }
        if b == b'"' && !in_single {
            in_double = !in_double;
            continue;
        }
        if b == b':' && !in_single && !in_double {
            let next_is_boundary =
                idx + 1 == bytes.len() || bytes[idx + 1] == b' ' || bytes[idx + 1] == b'\t';
            if next_is_boundary {
                let key = line[..idx].trim();
                let val = line[idx + 1..].trim();
                if !key.is_empty() {
                    return Some((key, val));
                }
            }
        }
    }
    None
}

fn unquote_yaml_key(raw: &str) -> String {
    match parse_yaml_scalar(raw) {
        YamlValue::Scalar { value, .. } => value,
        YamlValue::Null => "null".to_owned(),
        _ => raw.to_owned(),
    }
}

fn parse_yaml_scalar(raw: &str) -> YamlValue {
    let trimmed = raw.trim();
    if trimmed == "{}" {
        return YamlValue::Map(Vec::new());
    }
    if trimmed == "[]" {
        return YamlValue::Seq(Vec::new());
    }
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"'))
        && trimmed.len() >= 2
    {
        return YamlValue::Scalar {
            value: unescape_double_quoted(inner),
            style: YamlScalarStyle::DoubleQuoted,
        };
    }
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
        && trimmed.len() >= 2
    {
        return YamlValue::Scalar {
            value: inner.replace("''", "'"),
            style: YamlScalarStyle::SingleQuoted,
        };
    }
    if trimmed == "null" || trimmed == "~" {
        return YamlValue::Null;
    }
    YamlValue::Scalar {
        value: trimmed.to_owned(),
        style: YamlScalarStyle::Plain,
    }
}

fn unescape_double_quoted(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn format_yaml_scalar(value: &str, style: YamlScalarStyle) -> String {
    match style {
        YamlScalarStyle::DoubleQuoted => {
            let escaped = value
                .replace('\\', "\\\\")
                .replace('"', "\\\"")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
                .replace('\t', "\\t");
            format!("\"{escaped}\"")
        }
        YamlScalarStyle::SingleQuoted => format!("'{}'", value.replace('\'', "''")),
        YamlScalarStyle::Plain => {
            if needs_yaml_quotes(value) {
                let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
                format!("\"{escaped}\"")
            } else {
                value.to_owned()
            }
        }
    }
}

fn needs_yaml_quotes(value: &str) -> bool {
    if value.is_empty() || value.starts_with(' ') || value.ends_with(' ') {
        return true;
    }
    value.contains(": ")
        || value.contains(" #")
        || value.contains('\n')
        || value.contains('\r')
        || value.starts_with(['-', '[', '{', '*', '&', '!', '%', '@', '`', '#', '|', '>'])
}

fn render_yaml(val: &YamlValue) -> String {
    let mut out = String::new();
    render_yaml_inner(val, 0, &mut out);
    if !out.ends_with('\n') {
        out.push('\n');
    }
    out
}

fn render_yaml_inner(val: &YamlValue, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    match val {
        YamlValue::Map(entries) => {
            for (k, v) in entries {
                let key_str = format_yaml_key(k);
                match v {
                    YamlValue::Map(sub) if !sub.is_empty() => {
                        out.push_str(&format!("{pad}{key_str}:\n"));
                        render_yaml_inner(v, indent + 2, out);
                    }
                    YamlValue::Seq(sub) if !sub.is_empty() => {
                        out.push_str(&format!("{pad}{key_str}:\n"));
                        render_yaml_inner(v, indent + 2, out);
                    }
                    YamlValue::Map(_) => out.push_str(&format!("{pad}{key_str}: {{}}\n")),
                    YamlValue::Seq(_) => out.push_str(&format!("{pad}{key_str}: []\n")),
                    YamlValue::Null => out.push_str(&format!("{pad}{key_str}: null\n")),
                    YamlValue::Scalar { value, style } => {
                        out.push_str(&format!(
                            "{pad}{key_str}: {}\n",
                            format_yaml_scalar(value, *style)
                        ));
                    }
                }
            }
        }
        YamlValue::Seq(items) => {
            for item in items {
                match item {
                    YamlValue::Map(sub) if !sub.is_empty() => {
                        let (fk, fv) = &sub[0];
                        let fk_s = format_yaml_key(fk);
                        match fv {
                            YamlValue::Scalar { value, style } => {
                                out.push_str(&format!(
                                    "{pad}- {fk_s}: {}\n",
                                    format_yaml_scalar(value, *style)
                                ));
                            }
                            YamlValue::Null => out.push_str(&format!("{pad}- {fk_s}: null\n")),
                            YamlValue::Map(_) | YamlValue::Seq(_) => {
                                out.push_str(&format!("{pad}- {fk_s}:\n"));
                                render_yaml_inner(fv, indent + 4, out);
                            }
                        }
                        if sub.len() > 1 {
                            render_yaml_inner(&YamlValue::Map(sub[1..].to_vec()), indent + 2, out);
                        }
                    }
                    YamlValue::Seq(sub) if !sub.is_empty() => {
                        out.push_str(&format!("{pad}-\n"));
                        render_yaml_inner(item, indent + 2, out);
                    }
                    YamlValue::Map(_) => out.push_str(&format!("{pad}- {{}}\n")),
                    YamlValue::Seq(_) => out.push_str(&format!("{pad}- []\n")),
                    YamlValue::Null => out.push_str(&format!("{pad}- null\n")),
                    YamlValue::Scalar { value, style } => {
                        out.push_str(&format!("{pad}- {}\n", format_yaml_scalar(value, *style)));
                    }
                }
            }
        }
        YamlValue::Null => out.push_str(&format!("{pad}null\n")),
        YamlValue::Scalar { value, style } => {
            out.push_str(&format!("{pad}{}\n", format_yaml_scalar(value, *style)));
        }
    }
}

fn format_yaml_key(key: &str) -> String {
    if key.is_empty() || key.contains(':') || key.contains(' ') || key.contains('#') {
        format!("\"{}\"", key.replace('\\', "\\\\").replace('"', "\\\""))
    } else {
        key.to_owned()
    }
}

fn merge_yaml_doc(
    def: &ConfigUpdateDef,
    existing_text: Option<&str>,
    source_text: &str,
    overwrite: bool,
) -> Result<(Vec<ConfigDiffEntry>, String)> {
    let source = parse_yaml(source_text)?;
    let mut orig_map = BTreeMap::new();
    let mut working = match existing_text {
        Some(text) => {
            let val = parse_yaml(text)?;
            flatten_yaml("", &val, &mut orig_map);
            val
        }
        None => YamlValue::Map(Vec::new()),
    };

    for (old_k, new_k) in &def.rename_keys {
        if let Some(val) = yaml_remove_path(&mut working, old_k)
            && yaml_get_path(&working, new_k).is_none()
        {
            yaml_set_path(&mut working, new_k, val);
        }
    }
    yaml_merge_value(&mut working, source, overwrite);
    for key in &def.remove_keys {
        let _ = yaml_remove_path(&mut working, key);
    }

    let mut merged_map = BTreeMap::new();
    flatten_yaml("", &working, &mut merged_map);
    Ok((diff_maps(&orig_map, &merged_map), render_yaml(&working)))
}

fn yaml_merge_value(existing: &mut YamlValue, source: YamlValue, overwrite: bool) {
    match (existing, source) {
        (YamlValue::Map(dst), YamlValue::Map(src)) => {
            for (sk, sv) in src {
                if let Some((_, dv)) = dst.iter_mut().find(|(dk, _)| dk == &sk) {
                    yaml_merge_value(dv, sv, overwrite);
                } else {
                    dst.push((sk, sv));
                }
            }
        }
        (dst, src) if overwrite => {
            *dst = src;
        }
        _ => {}
    }
}

fn yaml_get_path<'a>(root: &'a YamlValue, path: &str) -> Option<&'a YamlValue> {
    let mut cur = root;
    for seg in path.split('.').filter(|s| !s.is_empty()) {
        match cur {
            YamlValue::Map(entries) => {
                cur = &entries.iter().find(|(k, _)| k == seg)?.1;
            }
            _ => return None,
        }
    }
    Some(cur)
}

fn yaml_remove_path(root: &mut YamlValue, path: &str) -> Option<YamlValue> {
    let parts: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let (&last, parents) = parts.split_last()?;
    let mut cur = root;
    for seg in parents {
        cur = match cur {
            YamlValue::Map(entries) => &mut entries.iter_mut().find(|(k, _)| k == seg)?.1,
            _ => return None,
        };
    }
    match cur {
        YamlValue::Map(entries) => {
            let pos = entries.iter().position(|(k, _)| k == last)?;
            Some(entries.remove(pos).1)
        }
        _ => None,
    }
}

fn yaml_set_path(root: &mut YamlValue, path: &str, value: YamlValue) {
    let parts: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let Some((&last, parents)) = parts.split_last() else {
        return;
    };
    let mut cur = root;
    for seg in parents {
        if !matches!(cur, YamlValue::Map(_)) {
            *cur = YamlValue::Map(Vec::new());
        }
        if let YamlValue::Map(entries) = cur {
            if let Some(idx) = entries.iter().position(|(k, _)| k == seg) {
                cur = &mut entries[idx].1;
            } else {
                entries.push(((*seg).to_owned(), YamlValue::Map(Vec::new())));
                let last_idx = entries.len() - 1;
                cur = &mut entries[last_idx].1;
            }
        }
    }
    if !matches!(cur, YamlValue::Map(_)) {
        *cur = YamlValue::Map(Vec::new());
    }
    if let YamlValue::Map(entries) = cur {
        if let Some((_, existing)) = entries.iter_mut().find(|(k, _)| k == last) {
            *existing = value;
        } else {
            entries.push((last.to_owned(), value));
        }
    }
}

fn flatten_yaml(prefix: &str, val: &YamlValue, out: &mut BTreeMap<String, String>) {
    match val {
        YamlValue::Map(entries) => {
            for (k, v) in entries {
                flatten_yaml(&join_key(prefix, k), v, out);
            }
        }
        YamlValue::Seq(items) => {
            let rendered: Vec<String> = items.iter().map(yaml_inline_summary).collect();
            out.insert(prefix.to_owned(), format!("[{}]", rendered.join(", ")));
        }
        YamlValue::Scalar { value, .. } => {
            out.insert(prefix.to_owned(), value.clone());
        }
        YamlValue::Null => {
            out.insert(prefix.to_owned(), "null".to_owned());
        }
    }
}

fn yaml_inline_summary(val: &YamlValue) -> String {
    match val {
        YamlValue::Scalar { value, .. } => value.clone(),
        YamlValue::Null => "null".to_owned(),
        YamlValue::Map(entries) => {
            let parts: Vec<String> = entries
                .iter()
                .map(|(k, v)| format!("{k}: {}", yaml_inline_summary(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
        YamlValue::Seq(items) => {
            let parts: Vec<String> = items.iter().map(yaml_inline_summary).collect();
            format!("[{}]", parts.join(", "))
        }
    }
}

// ============================================================================
// Pure-Rust XML DOM parser / merger (order-preserving, keyed sibling matching)
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
struct XmlDoc {
    declaration: Option<String>,
    root: XmlElement,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct XmlElement {
    name: String,
    attrs: Vec<(String, String)>,
    children: Vec<XmlNode>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum XmlNode {
    Element(XmlElement),
    Text(String),
    Comment(String),
}

impl XmlDoc {
    fn parse(text: &str) -> Result<Self> {
        let mut parser = XmlParser {
            input: strip_bom(text),
            pos: 0,
        };
        let mut declaration = None;
        parser.skip_ws();
        while parser.rest().starts_with("<?") || parser.rest().starts_with("<!--") {
            if parser.rest().starts_with("<?") {
                let decl = parser.read_until_inclusive("?>", "unterminated XML declaration")?;
                declaration = Some(decl.to_owned());
            } else {
                let _ = parser.read_until_inclusive("-->", "unterminated XML comment")?;
            }
            parser.skip_ws();
        }
        let root = parser.parse_element()?;
        Ok(Self { declaration, root })
    }

    fn flatten(&self, out: &mut BTreeMap<String, String>) {
        let path = xml_element_segment(&self.root);
        flatten_xml_element(&path, &self.root, out);
    }

    fn render(&self) -> String {
        let mut out = String::new();
        if let Some(decl) = &self.declaration {
            out.push_str(decl);
            out.push('\n');
        }
        render_xml_element(&self.root, 0, &mut out);
        out
    }
}

struct XmlParser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> XmlParser<'a> {
    fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn skip_ws(&mut self) {
        let count = self
            .rest()
            .bytes()
            .take_while(|b| b.is_ascii_whitespace())
            .count();
        self.pos += count;
    }

    fn read_until_inclusive(&mut self, marker: &str, err_msg: &str) -> Result<&'a str> {
        let end = self
            .rest()
            .find(marker)
            .ok_or_else(|| TinPackError::ConfigMerge(err_msg.to_owned()))?;
        let slice = &self.rest()[..end + marker.len()];
        self.pos += end + marker.len();
        Ok(slice)
    }

    fn parse_element(&mut self) -> Result<XmlElement> {
        self.skip_ws();
        if !self.rest().starts_with('<') || self.rest().starts_with("</") {
            return Err(TinPackError::ConfigMerge(
                "expected XML opening tag".to_owned(),
            ));
        }
        self.pos += 1;
        let name = self.read_name()?.to_owned();
        let attrs = self.parse_attrs()?;
        self.skip_ws();
        if self.rest().starts_with("/>") {
            self.pos += 2;
            return Ok(XmlElement {
                name,
                attrs,
                children: Vec::new(),
            });
        }
        if !self.rest().starts_with('>') {
            return Err(TinPackError::ConfigMerge(format!(
                "unterminated start tag <{name}>"
            )));
        }
        self.pos += 1;

        let mut children = Vec::new();
        loop {
            if self.pos >= self.input.len() {
                return Err(TinPackError::ConfigMerge(format!(
                    "unclosed XML element <{name}>"
                )));
            }
            if self.rest().starts_with("</") {
                self.pos += 2;
                let close_name = self.read_name()?;
                self.skip_ws();
                if !self.rest().starts_with('>') {
                    return Err(TinPackError::ConfigMerge(format!(
                        "unterminated closing tag </{close_name}>"
                    )));
                }
                self.pos += 1;
                if close_name != name {
                    return Err(TinPackError::ConfigMerge(format!(
                        "mismatched XML closing tag: expected </{name}>, got </{close_name}>"
                    )));
                }
                break;
            }
            if self.rest().starts_with("<!--") {
                let raw = self.read_until_inclusive("-->", "unterminated XML comment")?;
                let inner = raw
                    .strip_prefix("<!--")
                    .and_then(|s| s.strip_suffix("-->"))
                    .unwrap_or(raw);
                children.push(XmlNode::Comment(inner.to_owned()));
            } else if self.rest().starts_with("<![CDATA[") {
                let raw = self.read_until_inclusive("]]>", "unterminated XML CDATA")?;
                let inner = raw
                    .strip_prefix("<![CDATA[")
                    .and_then(|s| s.strip_suffix("]]>"))
                    .unwrap_or(raw);
                children.push(XmlNode::Text(inner.to_owned()));
            } else if self.rest().starts_with("<?") {
                let _ = self.read_until_inclusive("?>", "unterminated XML PI")?;
            } else if self.rest().starts_with('<') {
                children.push(XmlNode::Element(self.parse_element()?));
            } else {
                let end = self.rest().find('<').unwrap_or(self.rest().len());
                let raw_text = &self.rest()[..end];
                self.pos += end;
                let trimmed = raw_text.trim();
                if !trimmed.is_empty() {
                    children.push(XmlNode::Text(xml_unescape(trimmed)));
                }
            }
        }
        Ok(XmlElement {
            name,
            attrs,
            children,
        })
    }

    fn read_name(&mut self) -> Result<&'a str> {
        let len = self
            .rest()
            .bytes()
            .take_while(|b| !b.is_ascii_whitespace() && !matches!(b, b'>' | b'/' | b'='))
            .count();
        if len == 0 {
            return Err(TinPackError::ConfigMerge(
                "empty XML tag/attr name".to_owned(),
            ));
        }
        let name = &self.rest()[..len];
        self.pos += len;
        Ok(name)
    }

    fn parse_attrs(&mut self) -> Result<Vec<(String, String)>> {
        let mut attrs = Vec::new();
        loop {
            self.skip_ws();
            if self.rest().is_empty()
                || self.rest().starts_with('>')
                || self.rest().starts_with("/>")
            {
                break;
            }
            let key = self.read_name()?.to_owned();
            self.skip_ws();
            if !self.rest().starts_with('=') {
                return Err(TinPackError::ConfigMerge(format!(
                    "expected '=' after XML attribute '{key}'"
                )));
            }
            self.pos += 1;
            self.skip_ws();
            let quote = self
                .rest()
                .chars()
                .next()
                .filter(|c| *c == '"' || *c == '\'')
                .ok_or_else(|| {
                    TinPackError::ConfigMerge(format!(
                        "expected quoted value for XML attribute '{key}'"
                    ))
                })?;
            self.pos += 1;
            let end = self.rest().find(quote).ok_or_else(|| {
                TinPackError::ConfigMerge(format!("unterminated XML attribute '{key}'"))
            })?;
            let val = xml_unescape(&self.rest()[..end]);
            self.pos += end + 1;
            attrs.push((key, val));
        }
        Ok(attrs)
    }
}

fn xml_unescape(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

fn xml_identity_attr(el: &XmlElement) -> Option<(&str, &str)> {
    for key in ["key", "name", "id"] {
        if let Some((k, v)) = el.attrs.iter().find(|(ak, _)| ak == key) {
            return Some((k.as_str(), v.as_str()));
        }
    }
    None
}

fn xml_element_segment(el: &XmlElement) -> String {
    match xml_identity_attr(el) {
        Some((k, v)) => format!("{}[{k}={v}]", el.name),
        None => el.name.clone(),
    }
}

fn flatten_xml_element(prefix: &str, el: &XmlElement, out: &mut BTreeMap<String, String>) {
    for (k, v) in &el.attrs {
        out.insert(format!("{prefix}.@{k}"), v.clone());
    }
    let mut text_parts = Vec::new();
    for child in &el.children {
        match child {
            XmlNode::Element(sub) => {
                let seg = xml_element_segment(sub);
                flatten_xml_element(&join_key(prefix, &seg), sub, out);
            }
            XmlNode::Text(t) => text_parts.push(t.as_str()),
            XmlNode::Comment(_) => {}
        }
    }
    if !text_parts.is_empty() {
        out.insert(prefix.to_owned(), text_parts.join(""));
    }
}

fn render_xml_element(el: &XmlElement, indent: usize, out: &mut String) {
    let pad = " ".repeat(indent);
    out.push_str(&pad);
    out.push('<');
    out.push_str(&el.name);
    for (k, v) in &el.attrs {
        out.push(' ');
        out.push_str(k);
        out.push_str("=\"");
        out.push_str(&xml_escape(v));
        out.push('"');
    }

    if el.children.is_empty() {
        out.push_str(" />\n");
        return;
    }

    if el.children.len() == 1
        && let XmlNode::Text(t) = &el.children[0]
    {
        out.push('>');
        out.push_str(&xml_escape(t));
        out.push_str("</");
        out.push_str(&el.name);
        out.push_str(">\n");
        return;
    }

    out.push_str(">\n");
    for child in &el.children {
        match child {
            XmlNode::Element(sub) => render_xml_element(sub, indent + 2, out),
            XmlNode::Text(t) => {
                out.push_str(&" ".repeat(indent + 2));
                out.push_str(&xml_escape(t));
                out.push('\n');
            }
            XmlNode::Comment(c) => {
                out.push_str(&" ".repeat(indent + 2));
                out.push_str("<!--");
                out.push_str(c);
                out.push_str("-->\n");
            }
        }
    }
    out.push_str(&pad);
    out.push_str("</");
    out.push_str(&el.name);
    out.push_str(">\n");
}

fn merge_xml_doc(
    def: &ConfigUpdateDef,
    existing_text: Option<&str>,
    source_text: &str,
    overwrite: bool,
) -> Result<(Vec<ConfigDiffEntry>, String)> {
    let source = XmlDoc::parse(source_text)?;
    let mut orig_map = BTreeMap::new();
    let mut working = match existing_text {
        Some(text) => {
            let doc = XmlDoc::parse(text)?;
            doc.flatten(&mut orig_map);
            doc
        }
        None => XmlDoc {
            declaration: source.declaration.clone(),
            root: XmlElement {
                name: source.root.name.clone(),
                attrs: Vec::new(),
                children: Vec::new(),
            },
        },
    };

    for (old_k, new_k) in &def.rename_keys {
        if let Some(el) = xml_remove_path(&mut working.root, old_k)
            && !xml_has_path(&working.root, new_k)
        {
            xml_insert_renamed(&mut working.root, new_k, el);
        }
    }
    if working.root.name == source.root.name {
        xml_merge_element(&mut working.root, source.root, overwrite);
    } else {
        working.root = source.root;
    }
    for key in &def.remove_keys {
        let _ = xml_remove_path(&mut working.root, key);
    }

    let mut merged_map = BTreeMap::new();
    working.flatten(&mut merged_map);
    Ok((diff_maps(&orig_map, &merged_map), working.render()))
}

fn xml_merge_element(dst: &mut XmlElement, src: XmlElement, overwrite: bool) {
    for (sk, sv) in src.attrs {
        if let Some((_, dv)) = dst.attrs.iter_mut().find(|(dk, _)| dk == &sk) {
            if overwrite {
                *dv = sv;
            }
        } else {
            dst.attrs.push((sk, sv));
        }
    }

    let dst_has_elements = dst
        .children
        .iter()
        .any(|c| matches!(c, XmlNode::Element(_)));
    let src_has_elements = src
        .children
        .iter()
        .any(|c| matches!(c, XmlNode::Element(_)));
    if !dst_has_elements && !src_has_elements {
        let src_text: String = src
            .children
            .iter()
            .filter_map(|n| match n {
                XmlNode::Text(t) => Some(t.as_str()),
                _ => None,
            })
            .collect();
        let dst_has_text = dst.children.iter().any(|n| matches!(n, XmlNode::Text(_)));
        if !src_text.is_empty() && (overwrite || !dst_has_text) {
            dst.children.retain(|n| !matches!(n, XmlNode::Text(_)));
            dst.children.push(XmlNode::Text(src_text));
        }
        return;
    }

    for node in src.children {
        if let XmlNode::Element(sub_src) = node {
            let match_idx = xml_find_matching_child(&dst.children, &sub_src);
            if let Some(idx) = match_idx
                && let XmlNode::Element(sub_dst) = &mut dst.children[idx]
            {
                xml_merge_element(sub_dst, sub_src, overwrite);
            } else {
                dst.children.push(XmlNode::Element(sub_src));
            }
        }
    }
}

fn xml_find_matching_child(children: &[XmlNode], target: &XmlElement) -> Option<usize> {
    if let Some((ik, iv)) = xml_identity_attr(target) {
        children.iter().position(|n| match n {
            XmlNode::Element(el) if el.name == target.name => {
                el.attrs.iter().any(|(k, v)| k == ik && v == iv)
            }
            _ => false,
        })
    } else {
        children
            .iter()
            .position(|n| matches!(n, XmlNode::Element(el) if el.name == target.name))
    }
}

fn xml_strip_root_prefix<'a>(root_name: &str, parts: &'a [&'a str]) -> &'a [&'a str] {
    if parts.first().is_some_and(|p| *p == root_name) {
        &parts[1..]
    } else {
        parts
    }
}

fn xml_has_path(root: &XmlElement, path: &str) -> bool {
    let raw: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let parts = xml_strip_root_prefix(&root.name, &raw);
    let mut cur = root;
    for seg in parts {
        let Some(XmlNode::Element(next)) = cur
            .children
            .iter()
            .find(|n| matches!(n, XmlNode::Element(el) if el.name == *seg))
        else {
            return false;
        };
        cur = next;
    }
    true
}

fn xml_remove_path(root: &mut XmlElement, path: &str) -> Option<XmlElement> {
    let raw: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let parts = xml_strip_root_prefix(&root.name, &raw);
    let (&last, parents) = parts.split_last()?;
    let mut cur = root;
    for seg in parents {
        let idx = cur
            .children
            .iter()
            .position(|n| matches!(n, XmlNode::Element(el) if el.name == *seg))?;
        cur = match &mut cur.children[idx] {
            XmlNode::Element(el) => el,
            _ => return None,
        };
    }
    let pos = cur
        .children
        .iter()
        .position(|n| matches!(n, XmlNode::Element(el) if el.name == last))?;
    match cur.children.remove(pos) {
        XmlNode::Element(el) => Some(el),
        _ => None,
    }
}

fn xml_insert_renamed(root: &mut XmlElement, path: &str, el: XmlElement) {
    let raw: Vec<&str> = path.split('.').filter(|s| !s.is_empty()).collect();
    let parts = xml_strip_root_prefix(&root.name, &raw);
    xml_insert_renamed_segments(root, parts, el);
}

fn xml_insert_renamed_segments(cur: &mut XmlElement, segments: &[&str], mut el: XmlElement) {
    let Some((&head, rest)) = segments.split_first() else {
        return;
    };
    if rest.is_empty() {
        el.name = head.to_owned();
        cur.children.push(XmlNode::Element(el));
        return;
    }
    let idx = cur
        .children
        .iter()
        .position(|n| matches!(n, XmlNode::Element(e) if e.name == head));
    let target_idx = match idx {
        Some(i) => i,
        None => {
            cur.children.push(XmlNode::Element(XmlElement {
                name: head.to_owned(),
                attrs: Vec::new(),
                children: Vec::new(),
            }));
            cur.children.len() - 1
        }
    };
    if let XmlNode::Element(next) = &mut cur.children[target_idx] {
        xml_insert_renamed_segments(next, rest, el);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::journal::ActionJournal;
    use crate::logging::RunLogger;

    fn make_def(format: &str, strategy: &str) -> ConfigUpdateDef {
        ConfigUpdateDef {
            id: "test-cfg".to_owned(),
            path: "config/app.cfg".to_owned(),
            format: format.to_owned(),
            strategy: strategy.to_owned(),
            source: "source.cfg".to_owned(),
            rename_keys: BTreeMap::new(),
            remove_keys: Vec::new(),
            component: "core".to_owned(),
        }
    }

    #[test]
    fn masks_sensitive_keys_case_insensitively() {
        assert!(is_sensitive_key("Db.Password"));
        assert!(is_sensitive_key("auth.passwd"));
        assert!(is_sensitive_key("Api.Token"));
        assert!(is_sensitive_key("JWT_SECRET"));
        assert!(is_sensitive_key("service.apiKey"));
        assert!(is_sensitive_key("service.api_key"));
        assert!(is_sensitive_key("Database.ConnectionString"));
        assert!(is_sensitive_key("database.connection_string"));
        assert!(!is_sensitive_key("Server.Port"));
        assert!(!is_sensitive_key("Logging.Level"));
    }

    #[test]
    fn json_deep_merge_rename_remove_and_masking() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("existing.json");
        let source = dir.path().join("source.json");
        fs::write(
            &existing,
            r#"{
  "Server": { "Port": 9090, "Host": "10.0.0.1" },
  "Sensor": { "Retry": 7 },
  "Legacy": { "OldFlag": true },
  "Auth": { "Password": "user-real-pass" }
}"#,
        )
        .unwrap();
        fs::write(
            &source,
            r#"{
  "Server": { "Port": 8080, "TimeoutSec": 30 },
  "Sensor": { "MaxRetries": 3 },
  "Auth": { "Password": "default-pass", "ApiKey": "new-real-key" }
}"#,
        )
        .unwrap();

        let mut def = make_def("json", "deep_merge");
        def.rename_keys
            .insert("Sensor.Retry".to_owned(), "Sensor.MaxRetries".to_owned());
        def.remove_keys.push("Legacy.OldFlag".to_owned());

        let preview = preview_config_update(&def, &existing, &source).unwrap();
        let merged: serde_json::Value = serde_json::from_str(&preview.merged_content).unwrap();

        // User value preserved, new key added, rename moved before merge, legacy removed.
        assert_eq!(merged["Server"]["Port"], 9090);
        assert_eq!(merged["Server"]["TimeoutSec"], 30);
        assert_eq!(merged["Sensor"]["MaxRetries"], 7);
        assert!(merged["Sensor"].get("Retry").is_none());
        assert!(merged["Legacy"].get("OldFlag").is_none());
        // Unmasked values stay inside merged_content.
        assert_eq!(merged["Auth"]["Password"], "user-real-pass");
        assert_eq!(merged["Auth"]["ApiKey"], "new-real-key");

        // Masked in diff entries.
        let pw = preview
            .entries
            .iter()
            .find(|e| e.key_path == "Auth.Password")
            .unwrap();
        assert_eq!(pw.kind, ConfigDiffKind::Kept);
        assert_eq!(pw.old_value.as_deref(), Some("***"));
        assert_eq!(pw.new_value.as_deref(), Some("***"));

        let ak = preview
            .entries
            .iter()
            .find(|e| e.key_path == "Auth.ApiKey")
            .unwrap();
        assert_eq!(ak.kind, ConfigDiffKind::Added);
        assert_eq!(ak.new_value.as_deref(), Some("***"));

        let removed = preview
            .entries
            .iter()
            .find(|e| e.key_path == "Legacy.OldFlag")
            .unwrap();
        assert_eq!(removed.kind, ConfigDiffKind::Removed);
    }

    #[test]
    fn toml_patch_overwrites_source_keys_and_keeps_others() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("existing.toml");
        let source = dir.path().join("source.toml");
        fs::write(&existing, "[server]\nport = 9000\ncustom = \"keep-me\"\n").unwrap();
        fs::write(&source, "[server]\nport = 8080\ntls = true\n").unwrap();

        let def = make_def("toml", "patch");
        let preview = preview_config_update(&def, &existing, &source).unwrap();
        let merged: toml::Value = toml::from_str(&preview.merged_content).unwrap();

        assert_eq!(merged["server"]["port"].as_integer(), Some(8080));
        assert_eq!(merged["server"]["custom"].as_str(), Some("keep-me"));
        assert_eq!(merged["server"]["tls"].as_bool(), Some(true));
        let port_entry = preview
            .entries
            .iter()
            .find(|e| e.key_path == "server.port")
            .unwrap();
        assert_eq!(port_entry.kind, ConfigDiffKind::Modified);
    }

    #[test]
    fn ini_deep_merge_preserves_comments_and_user_values() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("existing.ini");
        let source = dir.path().join("source.ini");
        fs::write(
            &existing,
            "; site config\n[Server]\nPort = 9090\nToken = super-secret\n\n[Legacy]\nOld = 1\n",
        )
        .unwrap();
        fs::write(
            &source,
            "[Server]\nPort = 8080\nWorkers = 4\n[Telemetry]\nEnabled = true\n",
        )
        .unwrap();

        let mut def = make_def("ini", "deep_merge");
        def.remove_keys.push("Legacy.Old".to_owned());

        let preview = preview_config_update(&def, &existing, &source).unwrap();
        assert!(preview.merged_content.contains("; site config"));
        assert!(preview.merged_content.contains("Port = 9090"));
        assert!(preview.merged_content.contains("Workers = 4"));
        assert!(preview.merged_content.contains("[Telemetry]"));
        assert!(preview.merged_content.contains("Enabled = true"));
        assert!(!preview.merged_content.contains("Old = 1"));
        assert!(preview.merged_content.contains("Token = super-secret"));

        let token = preview
            .entries
            .iter()
            .find(|e| e.key_path == "Server.Token")
            .unwrap();
        assert_eq!(token.old_value.as_deref(), Some("***"));
    }

    #[test]
    fn yaml_deep_merge_handles_nested_maps_and_sequences() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("existing.yaml");
        let source = dir.path().join("source.yaml");
        fs::write(
            &existing,
            "server:\n  port: 9090\n  url: http://localhost:8080 # custom\nauth:\n  secret: \"my-secret\"\ntags:\n  - prod\n",
        )
        .unwrap();
        fs::write(
            &source,
            "server:\n  port: 8080\n  workers: 8\nauth:\n  secret: \"default\"\n  token: \"tok-123\"\n",
        )
        .unwrap();

        let def = make_def("yaml", "deep_merge");
        let preview = preview_config_update(&def, &existing, &source).unwrap();
        let parsed = parse_yaml(&preview.merged_content).unwrap();

        assert_eq!(
            yaml_get_path(&parsed, "server.port"),
            Some(&YamlValue::Scalar {
                value: "9090".to_owned(),
                style: YamlScalarStyle::Plain,
            })
        );
        assert_eq!(
            yaml_get_path(&parsed, "server.workers"),
            Some(&YamlValue::Scalar {
                value: "8".to_owned(),
                style: YamlScalarStyle::Plain,
            })
        );
        assert_eq!(
            yaml_get_path(&parsed, "auth.secret"),
            Some(&YamlValue::Scalar {
                value: "my-secret".to_owned(),
                style: YamlScalarStyle::DoubleQuoted,
            })
        );
        assert_eq!(
            yaml_get_path(&parsed, "server.url"),
            Some(&YamlValue::Scalar {
                value: "http://localhost:8080".to_owned(),
                style: YamlScalarStyle::Plain,
            })
        );
        let tok = preview
            .entries
            .iter()
            .find(|e| e.key_path == "auth.token")
            .unwrap();
        assert_eq!(tok.new_value.as_deref(), Some("***"));
    }

    #[test]
    fn xml_deep_merge_matches_keyed_add_elements() {
        let dir = tempfile::tempdir().unwrap();
        let existing = dir.path().join("existing.xml");
        let source = dir.path().join("source.xml");
        fs::write(
            &existing,
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <appSettings>\n    <add key=\"Port\" value=\"9090\" />\n    <add key=\"DbPassword\" value=\"real-pw\" />\n  </appSettings>\n</configuration>\n",
        )
        .unwrap();
        fs::write(
            &source,
            "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<configuration>\n  <appSettings>\n    <add key=\"Port\" value=\"8080\" />\n    <add key=\"Mode\" value=\"auto\" />\n  </appSettings>\n</configuration>\n",
        )
        .unwrap();

        let def = make_def("xml", "deep_merge");
        let preview = preview_config_update(&def, &existing, &source).unwrap();
        assert!(
            preview
                .merged_content
                .contains("key=\"Port\" value=\"9090\"")
        );
        assert!(
            preview
                .merged_content
                .contains("key=\"Mode\" value=\"auto\"")
        );
        assert!(
            preview
                .merged_content
                .contains("key=\"DbPassword\" value=\"real-pw\"")
        );

        let added = preview
            .entries
            .iter()
            .find(|e| e.key_path.contains("Mode") && e.key_path.ends_with(".@value"))
            .unwrap();
        assert_eq!(added.kind, ConfigDiffKind::Added);
    }

    #[test]
    fn preserve_if_modified_writes_sidecar_and_rolls_back() {
        let dir = tempfile::tempdir().unwrap();
        let install_dir = dir.path().join("install");
        let backup_dir = dir.path().join("backup");
        fs::create_dir_all(install_dir.join("config")).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();

        let target = install_dir.join("config/app.json");
        let source = dir.path().join("source.json");
        fs::write(&target, r#"{"port":9090}"#).unwrap();
        fs::write(&source, r#"{"port":8080,"extra":true}"#).unwrap();

        let mut def = make_def("json", "preserve_if_modified");
        def.path = "config/app.json".to_owned();

        let preview = preview_config_update(&def, &target, &source).unwrap();
        assert_eq!(preview.merged_content, r#"{"port":9090}"#);
        assert!(
            preview
                .entries
                .iter()
                .all(|e| e.kind == ConfigDiffKind::Kept)
        );

        let logger = RunLogger::silent();
        let mut ctx = ExecutionContext {
            install_dir: install_dir.clone(),
            backup_dir,
            dry_run: false,
            logger: &logger,
        };
        let mut action = ApplyConfigUpdateAction::new(def, source);
        let _ = action.execute(&mut ctx).unwrap();

        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"port":9090}"#);
        let sidecar = install_dir.join("config/app.json.new");
        assert!(sidecar.exists());
        assert_eq!(
            fs::read_to_string(&sidecar).unwrap(),
            r#"{"port":8080,"extra":true}"#
        );

        action.rollback(&mut ctx).unwrap();
        assert!(!sidecar.exists());
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"port":9090}"#);
    }

    #[test]
    fn action_journal_rolls_back_merged_config_on_later_failure() {
        struct FailNow;
        impl Action for FailNow {
            fn id(&self) -> &str {
                "fail"
            }
            fn describe(&self) -> String {
                "fail".to_owned()
            }
            fn execute(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<ActionOutcome> {
                Err(TinPackError::ActionFailed {
                    action_id: "fail".to_owned(),
                    message: "boom".to_owned(),
                })
            }
            fn rollback(&mut self, _ctx: &mut ExecutionContext<'_>) -> Result<()> {
                Ok(())
            }
        }

        let dir = tempfile::tempdir().unwrap();
        let install_dir = dir.path().join("install");
        let backup_dir = dir.path().join("backup");
        fs::create_dir_all(install_dir.join("config")).unwrap();
        fs::create_dir_all(&backup_dir).unwrap();

        let target = install_dir.join("config/app.json");
        let source = dir.path().join("source.json");
        fs::write(&target, r#"{"port":9090}"#).unwrap();
        fs::write(&source, r#"{"port":8080,"newKey":123}"#).unwrap();

        let mut def = make_def("json", "deep_merge");
        def.path = "config/app.json".to_owned();

        let logger = RunLogger::silent();
        let mut ctx = ExecutionContext {
            install_dir,
            backup_dir,
            dry_run: false,
            logger: &logger,
        };
        let actions: Vec<Box<dyn Action>> = vec![
            Box::new(ApplyConfigUpdateAction::new(def, source)),
            Box::new(FailNow),
        ];

        assert!(ActionJournal::execute_plan(actions, &mut ctx).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"port":9090}"#);
    }
}
