//! App configuration (`config.json` in the app's config directory).
//!
//! Shared by the app (which writes it) and the MCP server (which reads the
//! workspace path from it).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::app_info::app_info;
use crate::error::{Error, IoContext, Result};
use crate::workspace::write_atomic;

/// Identifiers earlier development builds used. Their config and data
/// folders are copied to the current identifier's folders on first start.
pub const LEGACY_IDENTIFIERS: &[&str] = &["local.drawbox"];

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase", default)]
pub struct AppConfig {
    /// Absolute path of the workspace folder.
    pub workspace: Option<PathBuf>,
    /// Use the OS window frame instead of the custom title bar.
    pub native_decorations: bool,
}

fn no_dir(what: &str) -> Error {
    Error::Io {
        context: format!("locating the {what} directory"),
        source: std::io::Error::other(format!("no {what} directory on this platform")),
    }
}

/// `~/.config/<identifier>` on Linux, `~/Library/Application Support/<identifier>`
/// on macOS, `%APPDATA%\<identifier>` on Windows. Matches Tauri's `app_config_dir()`.
pub fn config_dir() -> Result<PathBuf> {
    let base = dirs::config_dir().ok_or_else(|| no_dir("config"))?;
    Ok(base.join(&app_info().identifier))
}

/// `~/.local/share/<identifier>` on Linux; the same folder as [`config_dir`]
/// on macOS and Windows. Matches Tauri's `app_data_dir()`.
pub fn data_dir() -> Result<PathBuf> {
    let base = dirs::data_dir().ok_or_else(|| no_dir("data"))?;
    Ok(base.join(&app_info().identifier))
}

pub fn config_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("config.json"))
}

/// The workspace suggested on first start: `<Documents>/<App name>`, or
/// `~/<App name>` where there is no documents folder. Not created here.
pub fn default_workspace() -> Result<PathBuf> {
    let base = dirs::document_dir()
        .or_else(dirs::home_dir)
        .ok_or_else(|| no_dir("documents"))?;
    Ok(base.join(&app_info().name))
}

/// Missing or unreadable config files yield the default config.
pub fn load_config() -> AppConfig {
    config_path()
        .ok()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

pub fn save_config(config: &AppConfig) -> Result<()> {
    let path = config_path()?;
    let dir = path.parent().expect("config path has a parent");
    std::fs::create_dir_all(dir).ctx(|| format!("creating {}", dir.display()))?;
    let bytes = serde_json::to_vec_pretty(config).expect("config serializes");
    write_atomic(&path, &bytes)
}

/// Copy settings from a legacy identifier's folders into the current ones,
/// once: only when the current folder does not exist yet. The old folders
/// are left in place, so nothing is lost if anything goes wrong.
pub fn migrate_legacy_dirs() {
    for base in [dirs::config_dir(), dirs::data_dir()].into_iter().flatten() {
        let target = base.join(&app_info().identifier);
        if target.exists() {
            continue;
        }
        if let Some(legacy) = LEGACY_IDENTIFIERS
            .iter()
            .map(|id| base.join(id))
            .find(|p| p.is_dir())
            && let Err(e) = copy_dir(&legacy, &target)
        {
            eprintln!("could not copy settings from {}: {e}", legacy.display());
        }
    }
}

/// Recursively copy regular files and folders (symlinks and lock files are skipped).
pub fn copy_dir(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        if name == "write.lock" {
            continue;
        }
        if kind.is_dir() {
            copy_dir(&entry.path(), &to.join(&name))?;
        } else if kind.is_file() {
            std::fs::copy(entry.path(), to.join(&name))?;
        }
    }
    Ok(())
}
