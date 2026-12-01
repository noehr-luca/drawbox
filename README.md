# Drawbox

A local-first desktop app for a folder of [Excalidraw](https://excalidraw.com) drawings, with an MCP server so AI agents can work on the same drawings.

[![CI](https://github.com/noehr-luca/drawbox/actions/workflows/ci.yml/badge.svg)](https://github.com/noehr-luca/drawbox/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

- **Your folder is the database.** Every drawing is a standard `.excalidraw` file. Open them on excalidraw.com, edit them with other tools, and sync them with Git, Syncthing or Dropbox. There is no index, account or cloud service.
- **Works offline.** The editor, fonts and assets are bundled. A Content Security Policy keeps the app from loading anything from the network.
- **Autosave you can trust.** Changes are written about a second after you make them, atomically (temp file, fsync, rename), and flushed when you close a tab or the window.
- **Edit alongside agents.** The bundled MCP server lets Claude and other MCP clients list, search, read, create and edit drawings. If an agent edits a drawing you have open, the changes are merged element by element and nobody's work is lost.
- **Tabs, a file tree and quick search** across names, folders and the text inside drawings. Themes and keyboard shortcuts can be customised.

Runs on **Linux, Windows and macOS**. Built with Tauri 2 (Rust), React and the official `@excalidraw/excalidraw` editor, used unmodified.

## Install

Download the installer for your system from the [latest release](https://github.com/noehr-luca/drawbox/releases/latest):

| System | File |
|---|---|
| Windows 10/11 (x64) | `Drawbox_<version>_x64-setup.exe` (or the `.msi`) |
| macOS 11+ (Apple Silicon) | `Drawbox_<version>_aarch64.dmg` |
| macOS 11+ (Intel) | `Drawbox_<version>_x64.dmg` |
| Debian, Ubuntu, Mint, Pop!_OS | `Drawbox_<version>_amd64.deb` / `_arm64.deb` |
| Fedora, openSUSE | `Drawbox-<version>-1.x86_64.rpm` / `.aarch64.rpm` |
| Other Linux | `Drawbox_<version>_amd64.AppImage` / `_aarch64.AppImage` |

`SHA256SUMS.txt` in each release lists the checksums of all files.

**The installers are not code-signed yet**, so your system will warn you the first time:

- **Windows:** SmartScreen shows "Windows protected your PC". Choose **More info → Run anyway**. The setup `.exe` installs for the current user (no administrator rights needed) and downloads the WebView2 runtime if it is missing (it is preinstalled on Windows 11).
- **macOS:** open the `.dmg` and drag Drawbox to Applications. The first time you open it, macOS says it can't verify the developer. Open **System Settings → Privacy & Security** and click **Open Anyway**. Alternatively, run `xattr -dr com.apple.quarantine /Applications/Drawbox.app` once.
- **Linux:** install the `.deb` with `sudo apt install ./Drawbox_*.deb`, or the `.rpm` with `sudo dnf install ./Drawbox-*.rpm`. For the AppImage, run `chmod +x Drawbox_*.AppImage` and start it.

## Getting started

On first start Drawbox shows a short setup screen with two choices, both already filled in:

- **Theme:** Graphite by default. Midnight Blue, AMOLED, Nord and Light are also available, and every colour can be edited later.
- **Workspace folder:** `Documents/Drawbox` by default. Click **Change…** to pick or create any other folder, including one that already contains `.excalidraw` files.

Click **Get started**. You can change either choice later: the theme under **Settings → Appearance**, and the folder under **⋯ → Change workspace folder…** in the sidebar.

### Everyday use

- **Sidebar:** folders first, then drawings, alphabetically. Click a drawing to open it. Right-click for New drawing, New folder, Rename and Move to trash. Drag drawings and folders to move them on disk.
- **Tabs:** each drawing gets its own tab with its own undo history, zoom and selection. Tabs follow renames and moves, and they are restored when you restart.
- **Autosave:** the status bar shows *Saved*, *Unsaved changes*, *Saving…* or the reason a save failed. A failed save is retried automatically. If you close the window while something could not be saved, Drawbox asks before discarding it.
- **Deleted while open:** if another program deletes or moves away a drawing that has unsaved changes, those changes are saved as a new `<name> (recovered).excalidraw` drawing.
- **Quick search** (Ctrl+P) searches drawing names, folder paths and text inside drawings.
- **Export:** use the Excalidraw menu (☰ → Export image) for PNG and SVG. The `.excalidraw` files themselves are the save format.

Names of new drawings and folders must be valid on Linux, macOS and Windows, so they can't contain `< > : " / \ | ? *`, end in a dot or space, or be a reserved Windows name such as `CON`. Existing files with other names still open and save normally.

### Keyboard shortcuts

On macOS, use Cmd wherever Ctrl is listed. All of these can be changed under **Settings → Shortcuts**.

| Shortcut | Action |
|---|---|
| Ctrl+P | Quick search |
| Ctrl+N | New drawing in the selected folder |
| Ctrl+W | Close tab |
| Ctrl+Tab / Ctrl+Shift+Tab | Next / previous tab |
| Ctrl+B | Toggle sidebar |
| Ctrl+, | Settings |
| Ctrl+S | Save now (autosave is always on) |

All of Excalidraw's own shortcuts work as usual.

## Your files and settings

Drawings live only in your workspace folder, as standard `.excalidraw` JSON. They open on excalidraw.com and in other Excalidraw-compatible tools, and Drawbox opens files made there, keeping fields it doesn't know about. Deleted elements are not stored, as on excalidraw.com. Unreferenced embedded images are removed when a drawing is saved.

Settings are kept per user in the standard place for each system:

| | Settings (`config.json`: workspace path, window frame) | App data (theme and shortcuts, open tabs, Excalidraw library) |
|---|---|---|
| Linux | `~/.config/io.github.noehr-luca.drawbox/` | `~/.local/share/io.github.noehr-luca.drawbox/` |
| macOS | `~/Library/Application Support/io.github.noehr-luca.drawbox/` | same folder |
| Windows | `%APPDATA%\io.github.noehr-luca.drawbox\` | same folder |

**Settings → About** shows the exact folders. Deleting them resets Drawbox to its first-start state; your drawings are not touched. Uninstalling Drawbox doesn't delete your drawings either.

## MCP server for AI agents

`drawing-mcp` is a [Model Context Protocol](https://modelcontextprotocol.io) server that works on the same workspace over stdio. It doesn't need the app to be running. When the app is open, it shows the agent's changes within about a second. It uses the workspace chosen in the app; `--workspace <folder>` overrides it.

Every release includes `drawbox-mcp-<version>-<platform>` archives with the binary. Unpack it somewhere stable, then register it:

**Claude Code**

```bash
claude mcp add --scope user drawbox -- /path/to/drawing-mcp
```

**Claude Desktop**: edit `claude_desktop_config.json`, which is in `~/Library/Application Support/Claude/` on macOS, `%APPDATA%\Claude\` on Windows and `~/.config/Claude/` on Linux:

```json
{
  "mcpServers": {
    "drawbox": { "command": "/path/to/drawing-mcp", "args": [] }
  }
}
```

On Windows use the full path to `drawing-mcp.exe`, with `\\` between folders in JSON. On macOS, if the binary is blocked the first time, run `xattr -d com.apple.quarantine /path/to/drawing-mcp`.

| Tool | What it does |
|---|---|
| `list` | The workspace as a tree |
| `search` | The app's quick search: names, paths and text in drawings |
| `read` | A compact summary of a drawing's elements (ids, types, positions, text, colours, arrow connections) |
| `create` | Create a drawing, optionally with initial elements |
| `add_elements` | Add rectangles, ellipses, diamonds, text, arrows and lines in a simplified form |
| `update_elements` | Move, resize, relabel or restyle elements; labels and connected arrows follow |
| `delete_elements` | Remove elements (labels go with them, arrows are disconnected) |
| `move` | Move or rename a drawing or folder (never overwrites) |
| `delete` | Move a drawing or folder to the system trash |
| `create_folder` | Create a folder |

Paths are relative to the workspace, and anything that would resolve outside it, including through `..` or symlinks, is rejected. Simplified input looks like this:

```json
{"id": "api", "type": "rectangle", "x": 0, "y": 0, "width": 160, "height": 80, "label": "API", "backgroundColor": "#a5d8ff"}
{"type": "arrow", "start": "api", "end": "db", "label": "SQL"}
```

The server expands this into complete Excalidraw elements (bound labels, two-way arrow bindings, fractional indices), so the result renders the same in Drawbox and on excalidraw.com.

## Building from source

Requirements:

- [Rust](https://rustup.rs) 1.91 or newer
- [Node.js](https://nodejs.org) 20 or newer
- The Tauri system dependencies for your platform ([Tauri prerequisites](https://tauri.app/start/prerequisites/)). On Debian and Ubuntu:

  ```bash
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

Then:

```bash
npm ci
```

```bash
npm run tauri dev
```

```bash
npm run tauri build
```

`npm run tauri build` writes the installers for your platform to `target/release/bundle/`. On Linux, `scripts/install-local.sh` installs a release build into `~/.local` (app, MCP server, launcher entry and icons) without root, and `scripts/install-local.sh uninstall` removes it.

To build only the MCP server:

```bash
cargo build --release -p drawing-mcp
```

### Tests

```bash
npm test
```

```bash
npm run typecheck
```

```bash
cargo test --workspace
```

`npm test` runs the frontend unit tests: preferences, themes, shortcuts, path helpers and the offline CSP. `cargo test --workspace` runs the core library tests (file operations, path confinement, search, element generation, merging, excalidraw.com compatibility, portable names), the file-watcher tests and MCP round-trip tests that drive the real server binary. `cargo test --workspace --exclude drawing-app` skips the app crate if the Tauri system libraries aren't installed. CI runs all of this on Linux, Windows and macOS. Behaviour that needs a real desktop is covered by the checklist in [docs/MANUAL_TESTING.md](docs/MANUAL_TESTING.md).

### Project layout

```
crates/core     drawing-core: workspace paths and confinement, tree, atomic writes,
                write lock, search, element generation, three-way merge, config
crates/mcp      drawing-mcp: the MCP server (rmcp, stdio)
src-tauri       drawing-app: Tauri commands over drawing-core, file watcher, bundling config
src             React frontend: setup screen, sidebar, tabs (one <Excalidraw> per tab), settings
scripts         asset copy, version check, Linux per-user install
docs            manual test checklist, release process
```

### How it works

- **Saving and merging.** For each open drawing the app remembers the exact bytes it last read or wrote. When it saves and the file still holds those bytes, it simply writes. If someone else changed the file in the meantime, it merges the old, the editor's and the disk's version per element: the higher `version` wins, with Excalidraw's own tie-break. An element deleted on one side is only dropped if the other side didn't edit it.
- **Watching.** A recursive file watcher batches events. Our own writes are recognised and ignored. Other changes refresh the tree, move tabs along with renamed files, and merge changed drawings into open tabs.
- **One writer at a time.** The app and the MCP server take the same advisory lock file (in the settings folder) around every read-modify-write.
- **Offline.** `window.EXCALIDRAW_ASSET_PATH` points at the bundled fonts, and the CSP only allows the app's own origin, `data:`, `blob:` and Tauri IPC. Links (Excalidraw help, element links) open in your browser instead.
- **File dialogs.** Excalidraw's image insert, export and library dialogs are routed through native dialogs, which also works in WebKitGTK.

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md). Report security problems privately, as described in [SECURITY.md](SECURITY.md).

## License

Drawbox is released under the [MIT License](LICENSE). It bundles Excalidraw (MIT) and Excalidraw's fonts (mostly SIL Open Font License 1.1). See [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) for all third-party components.

Drawbox is an independent project and is not affiliated with Excalidraw. Thanks to the Excalidraw team and contributors for the editor and the open file format.
