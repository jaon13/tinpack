//! Lightweight structured logging with optional file output and NDJSON stdout progress.

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

use crate::error::{Result, TinPackError};

#[derive(Debug, Serialize)]
struct ProgressEvent<'a> {
    ts_unix: u64,
    level: &'a str,
    event: &'a str,
    message: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    percent: Option<u8>,
}

/// Redacted event emitted to optional live UI listeners via [`RunLogger::with_listener`].
#[derive(Debug, Clone)]
pub struct LogEvent {
    pub ts_unix: u64,
    pub level: String,
    pub event: String,
    pub message: String,
    pub percent: Option<u8>,
}

/// Thread-safe callback invoked whenever [`RunLogger`] records an event.
pub type LogSink = Arc<dyn Fn(LogEvent) + Send + Sync>;

/// Thread-safe run logger that writes timestamped lines to a log file and optional NDJSON events.
pub struct RunLogger {
    file: Option<Mutex<File>>,
    log_path: Option<PathBuf>,
    json_progress: bool,
    listener: Option<LogSink>,
}

impl RunLogger {
    /// Create a logger writing to `log_path` when supplied (creating parent directories as needed).
    pub fn new(log_path: Option<&Path>, json_progress: bool) -> Result<Self> {
        Self::build(log_path, json_progress, None)
    }

    /// Create a logger that also forwards redacted events to `listener` for live UI display.
    pub fn with_listener(
        log_path: Option<&Path>,
        json_progress: bool,
        listener: LogSink,
    ) -> Result<Self> {
        Self::build(log_path, json_progress, Some(listener))
    }

    fn build(
        log_path: Option<&Path>,
        json_progress: bool,
        listener: Option<LogSink>,
    ) -> Result<Self> {
        let (file, resolved) = match log_path {
            Some(path) => {
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent).map_err(|e| TinPackError::io(parent, e))?;
                }
                let f = OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(path)
                    .map_err(|e| TinPackError::io(path, e))?;
                (Some(Mutex::new(f)), Some(path.to_path_buf()))
            }
            None => (None, None),
        };
        Ok(Self {
            file,
            log_path: resolved,
            json_progress,
            listener,
        })
    }

    /// Create an in-memory/no-file logger (useful for tests or silent runs without `--log`).
    #[must_use]
    pub fn silent() -> Self {
        Self {
            file: None,
            log_path: None,
            json_progress: false,
            listener: None,
        }
    }

    /// Return the resolved log file path if file logging is enabled.
    #[must_use]
    pub fn log_path(&self) -> Option<&Path> {
        self.log_path.as_deref()
    }

    /// Log an informational line without emitting a progress percentage.
    pub fn info(&self, message: &str) {
        self.emit("INFO", "log", message, None);
    }

    /// Log a warning line.
    pub fn warn(&self, message: &str) {
        self.emit("WARN", "log", message, None);
    }

    /// Log an error line.
    pub fn error(&self, message: &str) {
        self.emit("ERROR", "error", message, None);
    }

    /// Log a progress step (0..=100).
    pub fn progress(&self, message: &str, percent: u8) {
        self.emit("INFO", "progress", message, Some(percent.min(100)));
    }

    fn emit(&self, level: &str, event: &str, message: &str, percent: Option<u8>) {
        let ts = now_unix();
        let clean = redact_secrets(message);
        if let Some(mutex) = &self.file
            && let Ok(mut guard) = mutex.lock()
        {
            let line = format!("[{ts}] [{level}] {clean}\n");
            if let Err(err) = guard.write_all(line.as_bytes()) {
                eprintln!("tinpack log write error: {err}");
            }
            if let Err(err) = guard.flush() {
                eprintln!("tinpack log flush error: {err}");
            }
        }
        if let Some(ref sink) = self.listener {
            sink(LogEvent {
                ts_unix: ts,
                level: level.to_owned(),
                event: event.to_owned(),
                message: clean.clone(),
                percent,
            });
        }
        if self.json_progress
            && let Ok(json) = serde_json::to_string(&ProgressEvent {
                ts_unix: ts,
                level,
                event,
                message: &clean,
                percent,
            })
        {
            println!("{json}");
        }
    }
}

/// Current Unix timestamp in seconds.
#[must_use]
pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Redact common secret key=value fragments from log output.
#[must_use]
pub fn redact_secrets(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    for marker in ["password=", "token=", "secret=", "connectionstring="] {
        if let Some(pos) = lower.find(marker) {
            let start = pos + marker.len();
            let tail = &input[start..];
            let end = tail
                .find(|c: char| c.is_whitespace() || c == '&' || c == ';' || c == ',')
                .map_or(input.len(), |offset| start + offset);
            let mut out = String::with_capacity(input.len());
            out.push_str(&input[..start]);
            out.push_str("***");
            out.push_str(&input[end..]);
            return out;
        }
    }
    input.to_owned()
}

/// Build the default log file path for a given app ID under `%LOCALAPPDATA%\TinPack\logs`.
#[must_use]
pub fn default_log_path(app_id: &str) -> PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let safe_id: String = app_id
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    base.join("TinPack")
        .join("logs")
        .join(format!("{safe_id}-{}.log", now_unix()))
}
