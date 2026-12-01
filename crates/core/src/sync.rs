//! Saving and syncing an open drawing against the file on disk.
//!
//! The editor remembers the exact bytes it last loaded or wrote (`base`).
//! If the file still holds those bytes, nobody else touched it and the
//! editor's scene is written as is. Otherwise someone (an agent, another
//! editor) changed it, and the two versions are merged element by element
//! (see [`crate::merge`]).

use serde_json::Value;

use crate::merge::merge_scenes;
use crate::scene;
use crate::workspace::Workspace;
use crate::{Error, Result};

#[derive(Debug)]
pub struct SaveOutcome {
    /// The bytes now on disk; the editor's new base.
    pub base: Vec<u8>,
    /// Set when the file had external changes: the merged scene (with
    /// tombstones) for the editor to apply.
    pub merged: Option<Value>,
    /// Whether the file was written.
    pub written: bool,
}

/// Save the editor's scene, merging with external changes if there are any.
pub fn save(ws: &Workspace, rel: &str, local: &Value, base: Option<&[u8]>) -> Result<SaveOutcome> {
    let _lock = ws.lock()?;
    let disk_bytes = ws.read_bytes(rel)?;
    let disk = parse(rel, &disk_bytes)?;

    if base == Some(disk_bytes.as_slice()) {
        if scene::same_content(local, &disk) {
            return Ok(SaveOutcome {
                base: disk_bytes,
                merged: None,
                written: false,
            });
        }
        let bytes = ws.write_scene(rel, local)?;
        return Ok(SaveOutcome {
            base: bytes,
            merged: None,
            written: true,
        });
    }

    let base_scene = base.and_then(|b| scene::parse(b).ok());
    let m = merge_scenes(base_scene.as_ref(), local, &disk);
    let (bytes, written) = if scene::same_content(&m.disk, &disk) {
        (disk_bytes, false)
    } else {
        (ws.write_scene(rel, &m.disk)?, true)
    };
    Ok(SaveOutcome {
        base: bytes,
        merged: m.disk_changed_local.then_some(m.client),
        written,
    })
}

#[derive(Debug)]
pub enum SyncOutcome {
    /// The file holds exactly `base` (e.g. the event was our own write).
    Unchanged,
    /// The file changed; apply `merged` and adopt `base`.
    Changed { base: Vec<u8>, merged: Value },
}

/// Cheap check whether the file still holds `base`.
pub fn is_unchanged(ws: &Workspace, rel: &str, base: &[u8]) -> Result<bool> {
    Ok(ws.read_bytes(rel)? == base)
}

/// Pull external changes into the editor's scene without writing. The
/// editor's next autosave writes the merged result if it differs.
pub fn sync(ws: &Workspace, rel: &str, local: &Value, base: Option<&[u8]>) -> Result<SyncOutcome> {
    let disk_bytes = ws.read_bytes(rel)?;
    if base == Some(disk_bytes.as_slice()) {
        return Ok(SyncOutcome::Unchanged);
    }
    let disk = parse(rel, &disk_bytes)?;
    let base_scene = base.and_then(|b| scene::parse(b).ok());
    let m = merge_scenes(base_scene.as_ref(), local, &disk);
    Ok(SyncOutcome::Changed {
        base: disk_bytes,
        merged: m.client,
    })
}

fn parse(rel: &str, bytes: &[u8]) -> Result<Value> {
    scene::parse(bytes).map_err(|message| Error::InvalidScene {
        path: rel.into(),
        message,
    })
}
