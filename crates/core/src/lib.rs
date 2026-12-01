//! Shared logic for the desktop app and the MCP server.
//!
//! The workspace folder is the only store: every drawing is a standard
//! `.excalidraw` JSON file. This crate knows how to find, read, write
//! (atomically), search, merge and generate those files.

pub mod app_info;
pub mod config;
pub mod elements;
pub mod error;
pub mod fractional_index;
pub mod fuzzy;
pub mod merge;
pub mod scene;
pub mod search;
pub mod summary;
pub mod sync;
pub mod workspace;

pub use error::{Error, Result};
pub use workspace::{TreeNode, Workspace};
