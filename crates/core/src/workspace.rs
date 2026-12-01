//! The workspace folder: path confinement, the drawing tree and file operations.
//!
//! All paths in the public API are *relative* to the workspace root and use
//! `/` as separator. Every one goes through [`Workspace::resolve`], which
//! rejects anything that would land outside the root (including via `..` or
//! symlinks).

use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::Serialize;
use serde_json::Value;

use crate::config::config_dir;
use crate::error::{Error, IoContext, Result};
use crate::scene;

pub const EXTENSION: &str = "excalidraw";

#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
    lock_path: PathBuf,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TreeNode {
    pub name: String,
    pub path: String,
    pub kind: NodeKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub children: Option<Vec<TreeNode>>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum NodeKind {
    Folder,
    Drawing,
}

/// Holds the cross-process write lock until dropped.
pub struct WriteLock {
    _file: File,
}

impl Workspace {
    /// Open a workspace; the write lock file lives in the app config dir so
    /// the app and the MCP server share it.
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let lock_path = config_dir()?.join("write.lock");
        Self::open_with_lock(root, lock_path)
    }

    /// Like [`Workspace::open`] with an explicit lock file (used by tests).
    pub fn open_with_lock(root: impl AsRef<Path>, lock_path: impl Into<PathBuf>) -> Result<Self> {
        let root = root.as_ref();
        let canonical =
            canonicalize(root).map_err(|_| Error::NotFound(root.display().to_string()))?;
        if !canonical.is_dir() {
            return Err(Error::InvalidPath(format!(
                "{} is not a directory",
                root.display()
            )));
        }
        Ok(Self {
            root: canonical,
            lock_path: lock_path.into(),
        })
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Take the cross-process write lock. Every read-modify-write of a
    /// drawing happens under it, in the app and the MCP server alike.
    pub fn lock(&self) -> Result<WriteLock> {
        if let Some(dir) = self.lock_path.parent() {
            fs::create_dir_all(dir).ctx(|| format!("creating {}", dir.display()))?;
        }
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&self.lock_path)
            .ctx(|| format!("opening lock file {}", self.lock_path.display()))?;
        file.lock().ctx(|| "taking the write lock".into())?;
        Ok(WriteLock { _file: file })
    }

    /// Resolve a workspace-relative path to an absolute one, refusing paths
    /// that escape the workspace lexically or through symlinks. `""` and `"."`
    /// are the root itself.
    pub fn resolve(&self, rel: &str) -> Result<PathBuf> {
        if rel.contains('\0') {
            return Err(Error::InvalidPath(rel.into()));
        }
        let normalized = rel.replace('\\', "/");
        if normalized.starts_with('/') || Path::new(rel).is_absolute() {
            return Err(Error::OutsideWorkspace(rel.into()));
        }
        let mut parts: Vec<&str> = Vec::new();
        for part in normalized.split('/') {
            match part {
                "" | "." => {}
                ".." => {
                    if parts.pop().is_none() {
                        return Err(Error::OutsideWorkspace(rel.into()));
                    }
                }
                p => {
                    // Reject Windows drive prefixes and the like.
                    let mut comps = Path::new(p).components();
                    if !matches!(comps.next(), Some(Component::Normal(_))) || comps.next().is_some()
                    {
                        return Err(Error::InvalidPath(rel.into()));
                    }
                    parts.push(p);
                }
            }
        }
        let mut path = self.root.clone();
        for p in &parts {
            path.push(p);
        }
        self.check_confined(&path, rel)?;
        Ok(path)
    }

    /// The deepest existing ancestor (or the path itself) must canonicalize
    /// to somewhere inside the root.
    fn check_confined(&self, path: &Path, rel: &str) -> Result<()> {
        let mut probe = path.to_path_buf();
        loop {
            if fs::symlink_metadata(&probe).is_ok() {
                let real = canonicalize(&probe)
                    // A dangling symlink: we can't tell where it points; refuse.
                    .map_err(|_| Error::OutsideWorkspace(rel.into()))?;
                if !real.starts_with(&self.root) {
                    return Err(Error::OutsideWorkspace(rel.into()));
                }
                return Ok(());
            }
            if !probe.pop() {
                return Err(Error::OutsideWorkspace(rel.into()));
            }
        }
    }

    /// Absolute path -> workspace-relative `/`-separated path.
    pub fn relative(&self, abs: &Path) -> Option<String> {
        let rest = abs.strip_prefix(&self.root).ok()?;
        let parts: Vec<String> = rest
            .components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect();
        Some(parts.join("/"))
    }

    fn resolve_drawing(&self, rel: &str) -> Result<PathBuf> {
        if !is_drawing_name(rel) {
            return Err(Error::NotADrawing(rel.into()));
        }
        self.resolve(rel)
    }

    // ---------------------------------------------------------------- tree

    /// The workspace as a tree: folders first, then drawings, each sorted
    /// alphabetically (case-insensitive). Hidden entries are skipped.
    pub fn tree(&self) -> Result<Vec<TreeNode>> {
        self.read_dir_tree(&self.root.clone())
    }

    fn read_dir_tree(&self, dir: &Path) -> Result<Vec<TreeNode>> {
        let mut folders = Vec::new();
        let mut drawings = Vec::new();
        let entries = fs::read_dir(dir).ctx(|| format!("reading {}", dir.display()))?;
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let path = entry.path();
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            let Some(rel) = self.relative(&path) else {
                continue;
            };
            if file_type.is_symlink() {
                // Follow symlinked files that stay inside the workspace; skip
                // symlinked folders entirely (no loops, no escapes).
                match canonicalize(&path) {
                    Ok(real) if real.starts_with(&self.root) && real.is_file() => {}
                    _ => continue,
                }
                if is_drawing_name(&name) {
                    drawings.push(drawing_node(name, rel));
                }
            } else if file_type.is_dir() {
                let children = self.read_dir_tree(&path)?;
                folders.push(TreeNode {
                    name,
                    path: rel,
                    kind: NodeKind::Folder,
                    children: Some(children),
                });
            } else if file_type.is_file() && is_drawing_name(&name) {
                drawings.push(drawing_node(name, rel));
            }
        }
        // Compare display names (without the extension) so that "Untitled"
        // sorts before "Untitled 2".
        let key = |n: &TreeNode| match n.kind {
            NodeKind::Drawing => crate::search::display_name(&n.name),
            NodeKind::Folder => n.name.clone(),
        };
        let by_name = |a: &TreeNode, b: &TreeNode| {
            let (ka, kb) = (key(a), key(b));
            ka.to_lowercase()
                .cmp(&kb.to_lowercase())
                .then_with(|| ka.cmp(&kb))
        };
        folders.sort_by(by_name);
        drawings.sort_by(by_name);
        folders.extend(drawings);
        Ok(folders)
    }

    /// Every drawing in the workspace, as relative paths.
    pub fn drawings(&self) -> Result<Vec<String>> {
        fn walk(nodes: &[TreeNode], out: &mut Vec<String>) {
            for n in nodes {
                match n.kind {
                    NodeKind::Drawing => out.push(n.path.clone()),
                    NodeKind::Folder => walk(n.children.as_deref().unwrap_or(&[]), out),
                }
            }
        }
        let mut out = Vec::new();
        walk(&self.tree()?, &mut out);
        Ok(out)
    }

    // ---------------------------------------------------------- file ops

    /// Create a drawing. Adds the `.excalidraw` extension if missing, creates
    /// missing parent folders, and fails if the file exists. Returns the
    /// final relative path.
    pub fn create_drawing(&self, rel: &str, scene: Option<&Value>) -> Result<String> {
        let rel = with_extension(rel);
        let path = self.resolve(&rel)?;
        validate_new_path(&self.root, &rel)?;
        let _lock = self.lock()?;
        if fs::symlink_metadata(&path).is_ok() {
            return Err(Error::AlreadyExists(rel));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).ctx(|| format!("creating {}", parent.display()))?;
            self.check_confined(parent, &rel)?;
        }
        let fresh = scene::new_scene();
        let bytes = scene::serialize(scene.unwrap_or(&fresh));
        write_atomic(&path, &bytes)?;
        Ok(self.relative(&path).unwrap_or(rel))
    }

    /// A free name like `Untitled.excalidraw`, `Untitled 2.excalidraw`, ...
    /// inside `dir` (relative).
    pub fn unique_drawing_path(&self, dir: &str, stem: &str) -> Result<String> {
        let dir_abs = self.resolve(dir)?;
        let prefix = if dir.trim_matches('/').is_empty() {
            String::new()
        } else {
            format!("{}/", dir.trim_matches('/'))
        };
        for n in 1.. {
            let name = if n == 1 {
                format!("{stem}.{EXTENSION}")
            } else {
                format!("{stem} {n}.{EXTENSION}")
            };
            if fs::symlink_metadata(dir_abs.join(&name)).is_err() {
                return Ok(format!("{prefix}{name}"));
            }
        }
        unreachable!()
    }

    /// Create a folder (and missing parents). Fails if it already exists.
    pub fn create_folder(&self, rel: &str) -> Result<String> {
        if rel.trim_matches('/').is_empty() {
            return Err(Error::InvalidPath(rel.into()));
        }
        let path = self.resolve(rel)?;
        if fs::symlink_metadata(&path).is_ok() {
            return Err(Error::AlreadyExists(rel.into()));
        }
        validate_new_path(&self.root, rel)?;
        fs::create_dir_all(&path).ctx(|| format!("creating {}", path.display()))?;
        self.check_confined(&path, rel)?;
        Ok(self.relative(&path).unwrap_or_else(|| rel.into()))
    }

    /// Move or rename a drawing or folder. Drawings keep their extension
    /// (added if the target lacks it). Missing target parents are created.
    /// Never overwrites. Returns the final relative target path.
    pub fn move_entry(&self, from: &str, to: &str) -> Result<String> {
        let src = self.resolve(from)?;
        let meta = fs::symlink_metadata(&src).map_err(|_| Error::NotFound(from.into()))?;
        if src == self.root {
            return Err(Error::InvalidPath("cannot move the workspace root".into()));
        }
        let to = if meta.is_dir() {
            to.to_string()
        } else {
            if !is_drawing_name(from) {
                return Err(Error::NotADrawing(from.into()));
            }
            with_extension(to)
        };
        let dst = self.resolve(&to)?;
        if dst == self.root {
            return Err(Error::InvalidPath(to));
        }
        if meta.is_dir() && dst.starts_with(&src) {
            return Err(Error::InvalidPath(format!(
                "cannot move folder {from} into itself"
            )));
        }
        let _lock = self.lock()?;
        if fs::symlink_metadata(&dst).is_ok() && !same_file(&src, &dst) {
            return Err(Error::AlreadyExists(to));
        }
        if !same_file(&src, &dst) {
            validate_new_path(&self.root, &to)?;
        }
        if let Some(parent) = dst.parent() {
            fs::create_dir_all(parent).ctx(|| format!("creating {}", parent.display()))?;
        }
        fs::rename(&src, &dst).ctx(|| format!("moving {from} to {to}"))?;
        Ok(self.relative(&dst).unwrap_or(to))
    }

    /// Move a drawing or folder to the OS trash.
    pub fn trash(&self, rel: &str) -> Result<()> {
        let path = self.resolve(rel)?;
        if path == self.root {
            return Err(Error::InvalidPath(
                "cannot delete the workspace root".into(),
            ));
        }
        if fs::symlink_metadata(&path).is_err() {
            return Err(Error::NotFound(rel.into()));
        }
        trash::delete(&path).map_err(|e| Error::Trash(e.to_string()))
    }

    // ------------------------------------------------------- scene I/O

    pub fn read_bytes(&self, rel: &str) -> Result<Vec<u8>> {
        let path = self.resolve_drawing(rel)?;
        match fs::read(&path) {
            Ok(b) => Ok(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(Error::NotFound(rel.into())),
            Err(e) => Err(Error::Io {
                context: format!("reading {rel}"),
                source: e,
            }),
        }
    }

    pub fn read_scene(&self, rel: &str) -> Result<Value> {
        let bytes = self.read_bytes(rel)?;
        scene::parse(&bytes).map_err(|message| Error::InvalidScene {
            path: rel.into(),
            message,
        })
    }

    /// Write a scene atomically. Deleted elements are dropped, like
    /// excalidraw.com's own file export. Caller should hold the lock.
    pub fn write_scene(&self, rel: &str, scene: &Value) -> Result<Vec<u8>> {
        let path = self.resolve_drawing(rel)?;
        let bytes = scene::serialize(scene);
        write_atomic(&path, &bytes)?;
        Ok(bytes)
    }

    /// Locked read-modify-write of an existing drawing.
    pub fn update_scene<T>(&self, rel: &str, f: impl FnOnce(&mut Value) -> Result<T>) -> Result<T> {
        let _lock = self.lock()?;
        let mut scene = self.read_scene(rel)?;
        let out = f(&mut scene)?;
        self.write_scene(rel, &scene)?;
        Ok(out)
    }
}

fn drawing_node(name: String, path: String) -> TreeNode {
    TreeNode {
        name,
        path,
        kind: NodeKind::Drawing,
        children: None,
    }
}

pub fn is_drawing_name(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
}

/// Append `.excalidraw` unless already present.
pub fn with_extension(rel: &str) -> String {
    let trimmed = rel.trim_end_matches('/');
    if is_drawing_name(trimmed) {
        trimmed.to_string()
    } else {
        format!("{trimmed}.{EXTENSION}")
    }
}

/// `std::fs::canonicalize` without Windows' `\\?\` verbatim prefix, so paths
/// compare, display and round-trip through the config the way users wrote them.
pub fn canonicalize(path: &Path) -> std::io::Result<PathBuf> {
    dunce::canonicalize(path)
}

/// Device names Windows reserves in every folder, with or without extension.
const RESERVED_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM0", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7",
    "COM8", "COM9", "LPT0", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Check a name for a new drawing or folder.
///
/// Workspaces are plain folders that people sync between Linux, macOS and
/// Windows, so new names must be valid on all three: no `<>:"/\|?*` or
/// control characters, no trailing dot or space, no reserved device names.
/// Existing files with other names are still listed, opened and saved.
pub fn validate_portable_name(name: &str) -> Result<()> {
    let bad = |why: String| Err(Error::InvalidPath(format!("{name:?}: {why}")));
    if name.is_empty() || name == "." || name == ".." {
        return bad("empty name".into());
    }
    if let Some(c) = name.chars().find(|c| {
        c.is_control() || matches!(c, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*')
    }) {
        return bad(format!("names cannot contain {c:?}"));
    }
    if name.ends_with('.') || name.ends_with(' ') {
        return bad("names cannot end with a dot or a space".into());
    }
    let stem = name.split('.').next().unwrap_or(name).trim_end();
    if RESERVED_NAMES.iter().any(|r| r.eq_ignore_ascii_case(stem)) {
        return bad("this name is reserved on Windows".into());
    }
    if name.len() > 255 {
        return bad("name is too long".into());
    }
    Ok(())
}

/// Validate the components of a relative path that will be newly created
/// (those that don't exist yet; existing parent folders are left alone).
fn validate_new_path(root: &Path, rel: &str) -> Result<()> {
    let mut path = root.to_path_buf();
    for part in rel
        .replace('\\', "/")
        .split('/')
        .filter(|p| !p.is_empty() && *p != ".")
    {
        path.push(part);
        if fs::symlink_metadata(&path).is_err() {
            validate_portable_name(part)?;
        }
    }
    Ok(())
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (canonicalize(a), canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// Write `bytes` to `path` so that readers see either the old or the new
/// content, never a partial file: write a hidden temp file in the same
/// folder, fsync it, then rename it over the target.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| Error::InvalidPath(path.display().to_string()))?;
    let name = path
        .file_name()
        .ok_or_else(|| Error::InvalidPath(path.display().to_string()))?
        .to_string_lossy();
    let tmp = dir.join(format!(".{name}.{:08x}.tmp", fastrand::u32(..)));
    let result = (|| {
        let mut file = File::create_new(&tmp).ctx(|| format!("creating {}", tmp.display()))?;
        file.write_all(bytes)
            .ctx(|| format!("writing {}", tmp.display()))?;
        file.sync_all()
            .ctx(|| format!("syncing {}", tmp.display()))?;
        drop(file);
        rename_replacing(&tmp, path).ctx(|| format!("replacing {}", path.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result?;
    #[cfg(unix)]
    if let Ok(d) = File::open(dir) {
        let _ = d.sync_all();
    }
    Ok(())
}

/// Rename `from` over `to`. On Windows, replacing a file fails with "access
/// denied" while another process (a virus scanner, the search indexer, a
/// sync client) briefly has it open; retry for about a second before giving
/// up. Elsewhere a rename is atomic and never blocked by readers.
fn rename_replacing(from: &Path, to: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        let mut delay = std::time::Duration::from_millis(10);
        for _ in 0..7 {
            match fs::rename(from, to) {
                Err(e) if e.kind() == std::io::ErrorKind::PermissionDenied => {
                    std::thread::sleep(delay);
                    delay *= 2;
                }
                other => return other,
            }
        }
    }
    fs::rename(from, to)
}
