//! Core zero-UI installer, container, receipt, and transactional journal engine for TinPack.

pub mod actions;
pub mod actions_ext;
pub mod archive;
pub mod backup;
pub mod config_merge;
pub mod container;
pub mod db_migrate;
pub mod diff;
pub mod engine;
pub mod error;
pub mod exit_codes;
pub mod journal;
pub mod logging;
pub mod manifest;
pub mod pe_icon;
pub mod receipt;
pub mod win32;

pub use error::{Result, TinPackError};
pub use exit_codes::exit_code;
pub use manifest::TinPackManifest;
