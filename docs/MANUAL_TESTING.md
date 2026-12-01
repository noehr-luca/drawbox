# Manual test checklist

Automated tests cover the core library (file operations, confinement,
merging, compatibility, portable names), the file-watcher event handling,
the MCP server end to end, and the frontend logic. CI runs them on Linux,
Windows and macOS. What they can't cover is a real window on a real
desktop. Go through this list on each platform before publishing a release,
using the installers from the draft release (or a dry-run build).

Platforms to cover: **Windows 11** (and 10 if possible), **macOS** (Apple
Silicon; Intel if available), **Linux** on X11 and Wayland (e.g. Ubuntu
GNOME, KDE Plasma, COSMIC).

Record results in the release pull request or the draft release notes:
platform, installer used, and anything that failed.

## Status of this release

| Area | Linux | Windows | macOS |
|---|---|---|---|
| Install / first start | ☐ | ☐ | ☐ |
| Editing and autosave | ☐ | ☐ | ☐ |
| Closing and quitting | ☐ | ☐ | ☐ |
| External changes | ☐ | ☐ | ☐ |
| Dialogs, export, drag and drop | ☐ | ☐ | ☐ |
| Window and keyboard | ☐ | ☐ | ☐ |
| MCP server | ☐ | ☐ | ☐ |
| Offline | ☐ | ☐ | ☐ |
| Uninstall | ☐ | ☐ | ☐ |

The previous development version was tested by hand only on Linux (X11).
Windows and macOS have **not** been tested by hand yet.

## 1. Install and first start

- [ ] The installer runs (after the unsigned-app warning described in the README) and the app appears in the Start menu / Applications / app launcher with the right icon and name.
- [ ] First start shows the setup screen with **Graphite** selected and the workspace set to `Documents/Drawbox` (the localized Documents folder, e.g. `Dokumente` on German systems, and OneDrive's Documents if Windows redirects it there).
- [ ] Clicking other themes changes the setup screen's colours immediately.
- [ ] **Get started** without changes creates `Documents/Drawbox` and opens an empty workspace.
- [ ] Reset (delete the settings folder listed in the README), start again, use **Change…** to pick an existing folder with `.excalidraw` files: they appear in the sidebar.
- [ ] A workspace path with spaces and non-ASCII characters (e.g. `Zeichnungen Übersicht`) works.
- [ ] Settings → About shows the version and the settings/data folders, and the repository link opens in the browser.
- [ ] Upgrading from a development build (Linux only): settings from `~/.config/local.drawbox` are carried over on first start.

## 2. Editing and autosave

- [ ] New drawing (`+`, Ctrl/Cmd+N), draw shapes and text: the status bar goes *Unsaved changes* → *Saved* within about 2 s.
- [ ] The saved file opens on excalidraw.com (File → Open) and looks the same, including text in the hand-drawn font, images and arrows.
- [ ] A drawing exported from excalidraw.com (including images, frames, non-ASCII text) opens in Drawbox, and editing it keeps everything else intact.
- [ ] Rename, move (drag in the sidebar), new folder, move to trash (goes to the system trash / Recycle Bin).
- [ ] Renaming to `a:b`, `CON` or a name ending in `.` shows a clear error and changes nothing.
- [ ] Make the workspace read-only (or the file read-only) and edit: the status bar shows the save error, and saving resumes after the permission is restored.
- [ ] Restart: open tabs, the active tab, zoom/scroll and the sidebar state come back.

## 3. Closing and quitting

- [ ] Draw, then immediately close the window (title-bar ×, Alt+F4 on Windows/Linux): reopen, and the last stroke is there.
- [ ] **macOS:** draw, then immediately press **Cmd+Q**: reopen, and the last stroke is there. Cmd+Q from the app menu does the same.
- [ ] **macOS:** Cmd+W closes the current tab, not the window.
- [ ] Make a save fail (read-only file), then close the window: a dialog asks before quitting; **Keep open** keeps the window.
- [ ] Log out / shut down with the app open and recent edits: after logging back in, the drawing is intact (no truncated or empty file).

## 4. External changes

- [ ] Edit an open drawing on disk with another program (a text editor, or excalidraw.com save-over): the change appears in the open tab within about a second, and local unsaved edits are kept.
- [ ] Rename or move an open drawing in the file manager: the tab follows.
- [ ] Delete an open drawing in the file manager while it has no unsaved changes: the tab closes.
- [ ] Delete an open drawing right after drawing in it (within a second): a `(recovered)` drawing appears with the changes and a message explains it.
- [ ] Workspace inside a synced folder (OneDrive, iCloud Drive, Dropbox, Syncthing): saving works, and no stray `.tmp` files are left behind.
- [ ] **Windows:** with Windows Defender real-time protection on, rapid editing never shows "access denied" save errors.

## 5. Dialogs, export, drag and drop

- [ ] Insert image (toolbar or `9`) opens a native file dialog and inserts the image.
- [ ] Export image → PNG and SVG save through a native save dialog; the files open in an image viewer.
- [ ] Library: add to library, restart, the item is still there; export and import a `.excalidrawlib`.
- [ ] Drag a PNG from the file manager onto the canvas: it is inserted at the drop point.
- [ ] Drag drawings between folders in the sidebar.
- [ ] After closing a native dialog, keyboard shortcuts on the canvas work without clicking first.

## 6. Window and keyboard

- [ ] Custom title bar: drag to move, double-click to maximise, minimise/maximise/close buttons, resize from every edge and corner.
- [ ] **Windows:** window snapping (drag to edge, Win+Arrow) and high-DPI scaling at 125 % / 150 %.
- [ ] **Wayland:** moving and resizing the frameless window. If it misbehaves, **⋯ → Use native window frame** works and persists.
- [ ] **macOS:** full screen from the View menu; copy/paste in text fields (rename, search, hex colour inputs).
- [ ] All shortcuts in the README work, with Cmd on macOS; remapping one in Settings takes effect immediately.
- [ ] Dark canvas mode (Alt+Shift+D) and theme switching in Settings → Appearance.

## 7. MCP server

- [ ] Unpack the `drawbox-mcp` archive for the platform, register it with an MCP client (README), and ask it to list, create and edit a drawing.
- [ ] With the app open on that drawing, the agent's edits appear within a few seconds, and local unsaved edits survive.
- [ ] `drawing-mcp --workspace <folder>` uses that folder; a path outside the workspace (`../x`) is refused.
- [ ] **macOS:** the unsigned binary runs after removing the quarantine attribute (README).

## 8. Offline

- [ ] Disconnect from the network (airplane mode), start the app: everything above still works, including the hand-drawn fonts and the Help dialog. Only links open in the browser, which may then fail to load.

## 9. Uninstall

- [ ] Uninstall through the OS (Apps & features, drag to Trash, `apt remove`). The workspace folder and drawings are untouched.
