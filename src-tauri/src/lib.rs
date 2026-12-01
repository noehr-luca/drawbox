//! Tauri backend: thin commands over `drawing-core`, plus the file watcher.

mod watch;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;

use drawing_core::config::{self, AppConfig};
use drawing_core::search::SearchHit;
use drawing_core::sync::{self, SyncOutcome};
use drawing_core::{TreeNode, Workspace};
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager, State};

/// Per open drawing: the exact bytes last loaded or written ("base"). Used
/// to recognise our own writes and as the common ancestor for merges.
#[derive(Default)]
pub struct AppState {
    pub workspace: Mutex<Option<Workspace>>,
    pub bases: Mutex<HashMap<String, Vec<u8>>>,
    pub watcher: Mutex<Option<watch::WorkspaceWatcher>>,
}

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn workspace(state: &State<AppState>) -> CmdResult<Workspace> {
    state
        .workspace
        .lock()
        .unwrap()
        .clone()
        .ok_or_else(|| "No workspace folder selected".to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Settings {
    app_name: String,
    workspace: Option<String>,
    /// Suggested on first start (`<Documents>/<App name>`); not created yet.
    default_workspace: Option<String>,
    native_decorations: bool,
}

#[tauri::command]
fn get_settings(state: State<AppState>) -> Settings {
    let cfg = config::load_config();
    Settings {
        app_name: drawing_core::app_info::app_info().name.clone(),
        workspace: state
            .workspace
            .lock()
            .unwrap()
            .as_ref()
            .map(|w| w.root().display().to_string()),
        default_workspace: config::default_workspace()
            .ok()
            .map(|p| p.display().to_string()),
        native_decorations: cfg.native_decorations,
    }
}

fn open_workspace(app: &AppHandle, root: PathBuf) -> CmdResult<()> {
    let ws = Workspace::open(&root).map_err(err)?;
    let state = app.state::<AppState>();
    let watcher = watch::WorkspaceWatcher::start(app.clone(), ws.clone()).map_err(err)?;
    *state.watcher.lock().unwrap() = Some(watcher);
    *state.workspace.lock().unwrap() = Some(ws);
    state.bases.lock().unwrap().clear();
    Ok(())
}

#[tauri::command]
fn set_workspace(app: AppHandle, path: String) -> CmdResult<String> {
    if path.trim().is_empty() {
        return Err("No workspace folder given".into());
    }
    let root = PathBuf::from(&path);
    if !root.is_absolute() {
        return Err(format!(
            "The workspace folder must be an absolute path: {path}"
        ));
    }
    std::fs::create_dir_all(&root).map_err(|e| format!("Could not create {path}: {e}"))?;
    open_workspace(&app, root.clone())?;
    let mut cfg = config::load_config();
    cfg.workspace = Some(drawing_core::workspace::canonicalize(&root).unwrap_or(root));
    config::save_config(&cfg).map_err(err)?;
    Ok(cfg.workspace.unwrap().display().to_string())
}

#[tauri::command]
fn set_native_decorations(app: AppHandle, enabled: bool) -> CmdResult<()> {
    let mut cfg: AppConfig = config::load_config();
    cfg.native_decorations = enabled;
    config::save_config(&cfg).map_err(err)?;
    if let Some(w) = app.get_webview_window("main") {
        w.set_decorations(enabled).map_err(err)?;
    }
    Ok(())
}

#[tauri::command]
fn list_tree(state: State<AppState>) -> CmdResult<Vec<TreeNode>> {
    workspace(&state)?.tree().map_err(err)
}

/// Returns the file contents as text; the frontend parses and restores it.
#[tauri::command]
fn open_drawing(state: State<AppState>, path: String) -> CmdResult<String> {
    let bytes = workspace(&state)?.read_bytes(&path).map_err(err)?;
    // JSON.parse rejects a byte order mark, which some Windows editors add.
    let body: &[u8] = bytes
        .strip_prefix(b"\xEF\xBB\xBF")
        .unwrap_or(bytes.as_slice());
    let text = String::from_utf8_lossy(body).into_owned();
    state.bases.lock().unwrap().insert(path, bytes);
    Ok(text)
}

#[tauri::command]
fn close_drawing(state: State<AppState>, path: String) {
    state.bases.lock().unwrap().remove(&path);
}

/// The editor sends scenes as JSON text (Excalidraw's `serializeAsJSON`).
fn parse_scene(text: &str) -> CmdResult<Value> {
    drawing_core::scene::parse(text.as_bytes())
        .map_err(|e| format!("invalid scene from editor: {e}"))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct SaveResult {
    /// Present when the file had external changes, merged into this scene.
    merged: Option<Value>,
}

#[tauri::command]
fn save_drawing(state: State<AppState>, path: String, scene: String) -> CmdResult<SaveResult> {
    let ws = workspace(&state)?;
    let scene = parse_scene(&scene)?;
    let base = state.bases.lock().unwrap().get(&path).cloned();
    let out = sync::save(&ws, &path, &scene, base.as_deref()).map_err(err)?;
    state.bases.lock().unwrap().insert(path, out.base);
    Ok(SaveResult { merged: out.merged })
}

/// Merge external changes into the editor's current scene (no write).
#[tauri::command]
fn sync_drawing(state: State<AppState>, path: String, scene: String) -> CmdResult<Option<Value>> {
    let ws = workspace(&state)?;
    let scene = parse_scene(&scene)?;
    let base = state.bases.lock().unwrap().get(&path).cloned();
    match sync::sync(&ws, &path, &scene, base.as_deref()).map_err(err)? {
        SyncOutcome::Unchanged => Ok(None),
        SyncOutcome::Changed { base, merged } => {
            state.bases.lock().unwrap().insert(path, base);
            Ok(Some(merged))
        }
    }
}

/// New empty drawing in `dir`; `background` is the canvas colour from the
/// user's theme settings (a `#rrggbb` value).
#[tauri::command]
fn create_drawing(
    state: State<AppState>,
    dir: String,
    background: Option<String>,
) -> CmdResult<String> {
    let ws = workspace(&state)?;
    let path = ws.unique_drawing_path(&dir, "Untitled").map_err(err)?;
    let mut scene = drawing_core::scene::new_scene();
    if let Some(bg) = background.filter(|b| is_hex_color(b)) {
        scene["appState"]["viewBackgroundColor"] = Value::String(bg);
    }
    ws.create_drawing(&path, Some(&scene)).map_err(err)
}

fn is_hex_color(s: &str) -> bool {
    s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit())
}

#[tauri::command]
fn create_folder(state: State<AppState>, parent: String) -> CmdResult<String> {
    let ws = workspace(&state)?;
    let prefix = if parent.is_empty() {
        String::new()
    } else {
        format!("{parent}/")
    };
    let root = ws.resolve(&parent).map_err(err)?;
    let name = (1..)
        .map(|n| {
            if n == 1 {
                "New folder".to_string()
            } else {
                format!("New folder {n}")
            }
        })
        .find(|n| !root.join(n).exists())
        .unwrap();
    ws.create_folder(&format!("{prefix}{name}")).map_err(err)
}

/// Re-key open-drawing bases after a move (drawing or whole folder).
pub fn rekey_bases(state: &AppState, from: &str, to: &str) {
    let mut bases = state.bases.lock().unwrap();
    let keys: Vec<String> = bases
        .keys()
        .filter(|k| *k == from || k.starts_with(&format!("{from}/")))
        .cloned()
        .collect();
    for k in keys {
        let v = bases.remove(&k).unwrap();
        bases.insert(format!("{to}{}", &k[from.len()..]), v);
    }
}

#[tauri::command]
fn move_entry(state: State<AppState>, from: String, to: String) -> CmdResult<String> {
    let ws = workspace(&state)?;
    let new_path = ws.move_entry(&from, &to).map_err(err)?;
    rekey_bases(&state, &from, &new_path);
    Ok(new_path)
}

/// Last resort for unsaved work whose file disappeared (deleted or moved
/// away by another program): write the editor's scene to a new
/// "<name> (recovered)" drawing next to where it was, or at the top level
/// if that folder is gone too. Returns the new path.
#[tauri::command]
fn recover_drawing(state: State<AppState>, path: String, scene: String) -> CmdResult<String> {
    let ws = workspace(&state)?;
    let scene = parse_scene(&scene)?;
    let (dir, file) = path.rsplit_once('/').unwrap_or(("", path.as_str()));
    let dir = if ws.resolve(dir).map(|p| p.is_dir()).unwrap_or(false) {
        dir
    } else {
        ""
    };
    let stem = drawing_core::search::display_name(file);
    let next_to_original = ws
        .unique_drawing_path(dir, &format!("{stem} (recovered)"))
        .and_then(|p| ws.create_drawing(&p, Some(&scene)));
    match next_to_original {
        Ok(p) => Ok(p),
        // E.g. the old name isn't valid on every OS: use a neutral one.
        Err(_) => {
            let p = ws
                .unique_drawing_path("", "Recovered drawing")
                .map_err(err)?;
            ws.create_drawing(&p, Some(&scene)).map_err(err)
        }
    }
}

#[tauri::command]
fn delete_entry(state: State<AppState>, path: String) -> CmdResult<()> {
    workspace(&state)?.trash(&path).map_err(err)
}

#[tauri::command]
fn search(
    state: State<AppState>,
    query: String,
    limit: Option<usize>,
) -> CmdResult<Vec<SearchHit>> {
    drawing_core::search::search(&workspace(&state)?, &query, limit.unwrap_or(50)).map_err(err)
}

// ---------------------------------------------------- session & library

fn data_file(app: &AppHandle, name: &str) -> CmdResult<PathBuf> {
    let dir = app.path().app_data_dir().map_err(err)?;
    std::fs::create_dir_all(&dir).map_err(err)?;
    Ok(dir.join(name))
}

fn read_text(path: PathBuf) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn write_text(path: PathBuf, text: &str) -> CmdResult<()> {
    drawing_core::workspace::write_atomic(&path, text.as_bytes()).map_err(err)
}

/// Open tabs, active tab, sidebar state (per workspace, stored by the frontend).
#[tauri::command]
fn load_session(app: AppHandle) -> Option<String> {
    data_file(&app, "session.json").ok().and_then(read_text)
}

#[tauri::command]
fn save_session(app: AppHandle, session: String) -> CmdResult<()> {
    write_text(data_file(&app, "session.json")?, &session)
}

/// UI preferences: theme, saved theme presets, shortcuts (JSON from the frontend).
#[tauri::command]
fn load_preferences(app: AppHandle) -> Option<String> {
    data_file(&app, "preferences.json").ok().and_then(read_text)
}

#[tauri::command]
fn save_preferences(app: AppHandle, preferences: String) -> CmdResult<()> {
    serde_json::from_str::<Value>(&preferences).map_err(|e| format!("invalid preferences: {e}"))?;
    write_text(data_file(&app, "preferences.json")?, &preferences)
}

/// The Excalidraw library, as `.excalidrawlib` JSON.
#[tauri::command]
fn load_library(app: AppHandle) -> Option<String> {
    data_file(&app, "library.excalidrawlib")
        .ok()
        .and_then(read_text)
}

#[tauri::command]
fn save_library(app: AppHandle, library: String) -> CmdResult<()> {
    write_text(data_file(&app, "library.excalidrawlib")?, &library)
}

/// File types the canvas accepts when files are dropped from a file manager.
const DROPPABLE: &[&str] = &[
    "png", "jpg", "jpeg", "gif", "webp", "svg", "bmp", "ico", "avif", "jfif",
];
const MAX_DROP_BYTES: u64 = 50 * 1024 * 1024;

/// Read a file dropped onto the canvas from a file manager. WebKitGTK only
/// hands the page `text/uri-list` for such drops (no `File` objects), so the
/// frontend asks for the bytes here. Limited to images.
#[tauri::command]
fn read_dropped_file(path: String) -> CmdResult<tauri::ipc::Response> {
    let p = PathBuf::from(&path);
    let ext = p
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !DROPPABLE.contains(&ext.as_str()) {
        return Err(format!("unsupported file type: {path}"));
    }
    let meta = std::fs::metadata(&p).map_err(err)?;
    if !meta.is_file() || meta.len() > MAX_DROP_BYTES {
        return Err(format!("not a regular file under 50 MB: {path}"));
    }
    Ok(tauri::ipc::Response::new(std::fs::read(&p).map_err(err)?))
}

/// The macOS application menu. Tauri's default menu has "Quit" end the
/// process at once and binds Cmd+W to closing the window. Here Quit closes
/// the window instead, so the frontend writes pending changes first (like
/// the close button), and Cmd+W is left to the app's "Close tab".
#[cfg(target_os = "macos")]
fn macos_menu(app: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem as P, Submenu};
    let info = app.package_info();
    let about = AboutMetadata {
        name: Some(info.name.clone()),
        version: Some(info.version.to_string()),
        copyright: app.config().bundle.copyright.clone(),
        ..Default::default()
    };
    let quit = MenuItem::with_id(
        app,
        QUIT_MENU_ID,
        format!("Quit {}", info.name),
        true,
        Some("CmdOrCtrl+Q"),
    )?;
    Menu::with_items(
        app,
        &[
            &Submenu::with_items(
                app,
                info.name.clone(),
                true,
                &[
                    &P::about(app, None, Some(about))?,
                    &P::separator(app)?,
                    &P::services(app, None)?,
                    &P::separator(app)?,
                    &P::hide(app, None)?,
                    &P::hide_others(app, None)?,
                    &P::show_all(app, None)?,
                    &P::separator(app)?,
                    &quit,
                ],
            )?,
            &Submenu::with_items(
                app,
                "Edit",
                true,
                &[
                    &P::undo(app, None)?,
                    &P::redo(app, None)?,
                    &P::separator(app)?,
                    &P::cut(app, None)?,
                    &P::copy(app, None)?,
                    &P::paste(app, None)?,
                    &P::select_all(app, None)?,
                ],
            )?,
            &Submenu::with_items(app, "View", true, &[&P::fullscreen(app, None)?])?,
            &Submenu::with_items(
                app,
                "Window",
                true,
                &[&P::minimize(app, None)?, &P::maximize(app, None)?],
            )?,
        ],
    )
}

#[cfg(target_os = "macos")]
const QUIT_MENU_ID: &str = "app-quit";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    // Before Tauri touches its folders: carry settings over from the
    // identifier that development builds used.
    config::migrate_legacy_dirs();
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.menu(macos_menu).on_menu_event(|app, event| {
        if event.id().as_ref() == QUIT_MENU_ID {
            match app.get_webview_window("main") {
                Some(w) => {
                    let _ = w.close();
                }
                None => app.exit(0),
            }
        }
    });
    builder
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_opener::init())
        .manage(AppState::default())
        .setup(|app| {
            let cfg = config::load_config();
            if let Some(root) = cfg.workspace.clone()
                && let Err(e) = open_workspace(app.handle(), root)
            {
                eprintln!("could not open the saved workspace: {e}");
            }
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_title(&app.package_info().name);
                if cfg.native_decorations {
                    let _ = w.set_decorations(true);
                }
                let _ = w.show();
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_settings,
            set_workspace,
            set_native_decorations,
            list_tree,
            open_drawing,
            close_drawing,
            save_drawing,
            sync_drawing,
            create_drawing,
            create_folder,
            move_entry,
            delete_entry,
            search,
            load_session,
            save_session,
            load_preferences,
            save_preferences,
            load_library,
            save_library,
            read_dropped_file,
            recover_drawing,
        ])
        .run(tauri::generate_context!())
        .expect("error while running the app");
}
