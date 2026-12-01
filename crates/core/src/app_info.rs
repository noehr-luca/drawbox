//! The app's name and identifier.
//!
//! They live in exactly one place, `src-tauri/tauri.conf.json`
//! (`productName` and `identifier`). The core crate embeds that file at
//! compile time so the MCP server finds the same config directory as the app.

use std::sync::OnceLock;

const TAURI_CONF: &str = include_str!("../../../src-tauri/tauri.conf.json");

pub struct AppInfo {
    /// Human readable name, e.g. "Drawbox".
    pub name: String,
    /// Reverse-DNS identifier; also the config directory name.
    pub identifier: String,
}

pub fn app_info() -> &'static AppInfo {
    static INFO: OnceLock<AppInfo> = OnceLock::new();
    INFO.get_or_init(|| {
        let conf: serde_json::Value =
            serde_json::from_str(TAURI_CONF).expect("tauri.conf.json is valid JSON");
        let get = |key: &str| {
            conf.get(key)
                .and_then(|v| v.as_str())
                .unwrap_or_else(|| panic!("tauri.conf.json is missing `{key}`"))
                .to_string()
        };
        AppInfo {
            name: get("productName"),
            identifier: get("identifier"),
        }
    })
}
