//! Watches the workspace and tells the frontend what changed.
//!
//! Raw events are batched for a short quiet period, then reduced to:
//! - `moves`: renames/moves with known source and target (tabs follow them),
//! - `changed`: drawings whose content changed *and* no longer match the
//!   bytes we last loaded or wrote, so our own atomic writes are ignored,
//! - `tree`: whether the folder structure may have changed.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::mpsc;
use std::time::Duration;

use drawing_core::Workspace;
use drawing_core::workspace::is_drawing_name;
use notify::event::{ModifyKind, RenameMode};
use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};

use crate::{AppState, rekey_bases};

const QUIET: Duration = Duration::from_millis(150);

pub struct WorkspaceWatcher {
    _watcher: RecommendedWatcher,
}

#[derive(Serialize, Clone, Default)]
#[serde(rename_all = "camelCase")]
struct WorkspaceChanged {
    moves: Vec<(String, String)>,
    changed: Vec<String>,
    tree: bool,
}

fn hidden(rel: &str) -> bool {
    rel.split('/').any(|p| p.starts_with('.'))
}

impl WorkspaceWatcher {
    pub fn start(app: AppHandle, ws: Workspace) -> notify::Result<Self> {
        let (tx, rx) = mpsc::channel::<notify::Event>();
        let mut watcher =
            notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
                if let Ok(ev) = res {
                    let _ = tx.send(ev);
                }
            })?;
        watcher.watch(ws.root(), RecursiveMode::Recursive)?;
        std::thread::spawn(move || {
            // Ends when the watcher (and with it the sender) is dropped.
            while let Ok(first) = rx.recv() {
                let mut batch = vec![first];
                while let Ok(ev) = rx.recv_timeout(QUIET) {
                    batch.push(ev);
                }
                let open: BTreeSet<String> = app
                    .state::<AppState>()
                    .bases
                    .lock()
                    .unwrap()
                    .keys()
                    .cloned()
                    .collect();
                let out = reduce(&ws, batch, &open);
                if out.tree || !out.moves.is_empty() || !out.changed.is_empty() {
                    process(&app, &ws, out);
                }
            }
        });
        Ok(Self { _watcher: watcher })
    }
}

/// `open`: drawings open in the editor (their paths).
fn reduce(ws: &Workspace, batch: Vec<notify::Event>, open: &BTreeSet<String>) -> WorkspaceChanged {
    let rel = |p: &Path| ws.relative(p);
    let mut out = WorkspaceChanged::default();
    let mut changed: BTreeSet<String> = BTreeSet::new();
    for ev in batch {
        match ev.kind {
            EventKind::Modify(ModifyKind::Name(RenameMode::Both)) if ev.paths.len() == 2 => {
                let (Some(from), Some(to)) = (rel(&ev.paths[0]), rel(&ev.paths[1])) else {
                    out.tree = true;
                    continue;
                };
                if hidden(&from) {
                    // Atomic save (ours or anyone's): temp file renamed over a drawing.
                    if !hidden(&to) && is_drawing_name(&to) {
                        changed.insert(to);
                    }
                } else if !hidden(&to) {
                    out.moves.push((from, to));
                    out.tree = true;
                } else {
                    out.tree = true;
                }
            }
            EventKind::Modify(ModifyKind::Data(_) | ModifyKind::Any) => {
                for p in &ev.paths {
                    if let Some(r) = rel(p).filter(|r| !hidden(r) && is_drawing_name(r)) {
                        changed.insert(r);
                    }
                }
            }
            EventKind::Modify(ModifyKind::Metadata(_)) | EventKind::Access(_) => {}
            EventKind::Modify(ModifyKind::Name(_)) => {
                // Half of a rename (Windows and macOS report the two sides
                // separately). A temp file renamed over an open drawing is an
                // atomic save: a content change, not a change to the tree.
                for p in &ev.paths {
                    let Some(r) = rel(p).filter(|r| !hidden(r)) else {
                        continue;
                    };
                    if is_drawing_name(&r) {
                        if !(open.contains(&r) && p.is_file()) {
                            out.tree = true;
                        }
                        changed.insert(r);
                    } else {
                        out.tree = true;
                    }
                }
            }
            _ => {
                // Create, remove, partial renames, anything else.
                for p in &ev.paths {
                    if let Some(r) = rel(p).filter(|r| !hidden(r)) {
                        out.tree = true;
                        if is_drawing_name(&r) {
                            changed.insert(r);
                        }
                    }
                }
            }
        }
    }
    out.changed = changed.into_iter().collect();
    out
}

/// Moves that inotify reports only half of (e.g. into a folder created a
/// moment earlier, before it was watched): an open drawing vanished, and a
/// file that nobody has open holds exactly its last known bytes.
fn find_moved_open_drawings(state: &AppState, ws: &Workspace) -> Vec<(String, String)> {
    let bases = state.bases.lock().unwrap();
    let missing: Vec<(&String, &Vec<u8>)> = bases
        .iter()
        .filter(|(p, _)| ws.resolve(p).map(|abs| !abs.exists()).unwrap_or(false))
        .collect();
    if missing.is_empty() {
        return Vec::new();
    }
    let Ok(all) = ws.drawings() else {
        return Vec::new();
    };
    let mut taken: BTreeSet<String> = BTreeSet::new();
    let mut moves = Vec::new();
    for (from, base) in missing {
        let found = all.iter().find(|candidate| {
            !bases.contains_key(*candidate)
                && !taken.contains(*candidate)
                && ws
                    .resolve(candidate)
                    .ok()
                    .and_then(|p| p.metadata().ok())
                    .map(|m| m.len())
                    == Some(base.len() as u64)
                && ws.read_bytes(candidate).ok().as_ref() == Some(base)
        });
        if let Some(to) = found {
            taken.insert(to.clone());
            moves.push((from.clone(), to.clone()));
        }
    }
    moves
}

fn process(app: &AppHandle, ws: &Workspace, mut out: WorkspaceChanged) {
    let state = app.state::<AppState>();
    // Only the active workspace's events count.
    if state.workspace.lock().unwrap().as_ref().map(|w| w.root()) != Some(ws.root()) {
        return;
    }
    for (from, to) in &out.moves {
        rekey_bases(&state, from, to);
    }
    if out.tree {
        for (from, to) in find_moved_open_drawings(&state, ws) {
            rekey_bases(&state, &from, &to);
            out.moves.push((from, to));
        }
    }
    // Drop our own writes: the file still holds exactly what we wrote.
    let bases = state.bases.lock().unwrap();
    out.changed.retain(|p| match bases.get(p) {
        Some(base) => ws.read_bytes(p).map(|b| &b != base).unwrap_or(true),
        // Not open: only interesting for the tree (already flagged).
        None => false,
    });
    drop(bases);
    if out.tree || !out.moves.is_empty() || !out.changed.is_empty() {
        let _ = app.emit("workspace-changed", out);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use notify::Event;
    use notify::event::{CreateKind, DataChange, RemoveKind};

    use super::*;

    struct Tmp(PathBuf, Workspace);

    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn tmp(tag: &str) -> Tmp {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "drawbox-watch-{tag}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(dir.join("ws")).unwrap();
        let ws = Workspace::open_with_lock(dir.join("ws"), dir.join("lock")).unwrap();
        Tmp(dir, ws)
    }

    fn ev(kind: EventKind, paths: &[&Path]) -> Event {
        paths
            .iter()
            .fold(Event::new(kind), |e, p| e.add_path(p.to_path_buf()))
    }

    fn open(paths: &[&str]) -> BTreeSet<String> {
        paths.iter().map(|p| p.to_string()).collect()
    }

    #[test]
    fn atomic_save_reported_as_one_rename_is_a_content_change() {
        let t = tmp("both");
        let root = t.1.root();
        std::fs::write(root.join("a.excalidraw"), "{}").unwrap();
        let rename = EventKind::Modify(ModifyKind::Name(RenameMode::Both));
        let out = reduce(
            &t.1,
            vec![ev(
                rename,
                &[
                    &root.join(".a.excalidraw.1234.tmp"),
                    &root.join("a.excalidraw"),
                ],
            )],
            &open(&["a.excalidraw"]),
        );
        assert_eq!(out.changed, vec!["a.excalidraw".to_string()]);
        assert!(!out.tree);
        assert!(out.moves.is_empty());
    }

    #[test]
    fn atomic_save_reported_as_two_halves_is_a_content_change() {
        // Windows (From/To) and macOS (Any) report the sides separately.
        let t = tmp("halves");
        let root = t.1.root();
        std::fs::write(root.join("a.excalidraw"), "{}").unwrap();
        for (from, to) in [
            (RenameMode::From, RenameMode::To),
            (RenameMode::Any, RenameMode::Any),
        ] {
            let batch = vec![
                ev(
                    EventKind::Create(CreateKind::File),
                    &[&root.join(".a.excalidraw.1.tmp")],
                ),
                ev(
                    EventKind::Modify(ModifyKind::Data(DataChange::Any)),
                    &[&root.join(".a.excalidraw.1.tmp")],
                ),
                ev(
                    EventKind::Modify(ModifyKind::Name(from)),
                    &[&root.join(".a.excalidraw.1.tmp")],
                ),
                ev(
                    EventKind::Modify(ModifyKind::Name(to)),
                    &[&root.join("a.excalidraw")],
                ),
            ];
            let out = reduce(&t.1, batch, &open(&["a.excalidraw"]));
            assert_eq!(out.changed, vec!["a.excalidraw".to_string()]);
            assert!(!out.tree, "{from:?}/{to:?} must not refresh the tree");
        }
    }

    #[test]
    fn real_renames_and_removals_touch_the_tree() {
        let t = tmp("tree");
        let root = t.1.root();
        std::fs::write(root.join("b.excalidraw"), "{}").unwrap();
        let rename = EventKind::Modify(ModifyKind::Name(RenameMode::Both));
        let out = reduce(
            &t.1,
            vec![ev(
                rename,
                &[&root.join("a.excalidraw"), &root.join("b.excalidraw")],
            )],
            &open(&[]),
        );
        assert_eq!(
            out.moves,
            vec![("a.excalidraw".to_string(), "b.excalidraw".to_string())]
        );
        assert!(out.tree);

        // The open drawing moved away (only the "from" half is reported).
        let out = reduce(
            &t.1,
            vec![ev(
                EventKind::Modify(ModifyKind::Name(RenameMode::From)),
                &[&root.join("gone.excalidraw")],
            )],
            &open(&["gone.excalidraw"]),
        );
        assert!(out.tree);

        let out = reduce(
            &t.1,
            vec![ev(
                EventKind::Remove(RemoveKind::File),
                &[&root.join("c.excalidraw")],
            )],
            &open(&[]),
        );
        assert!(out.tree);
        assert_eq!(out.changed, vec!["c.excalidraw".to_string()]);
    }

    #[test]
    fn hidden_files_are_ignored() {
        let t = tmp("hidden");
        let root = t.1.root();
        let out = reduce(
            &t.1,
            vec![
                ev(
                    EventKind::Create(CreateKind::File),
                    &[&root.join(".git/index")],
                ),
                ev(
                    EventKind::Remove(RemoveKind::File),
                    &[&root.join(".x.excalidraw.9.tmp")],
                ),
            ],
            &open(&[]),
        );
        assert!(!out.tree);
        assert!(out.changed.is_empty());
    }
}
