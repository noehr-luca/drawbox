# Changelog

All notable changes to Drawbox are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and versions follow
[Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.0] - unreleased

First public release.

### Added

- Desktop app for a folder of `.excalidraw` drawings: file tree, tabs with per-tab undo, quick search, autosave, external-change merging.
- First-start setup with a theme (Graphite by default) and a workspace folder (`Documents/Drawbox` by default), both changeable later.
- Themes with editable colours and saved presets; remappable shortcuts.
- `drawing-mcp`, an MCP server for AI agents working on the same workspace.
- Installers for Linux (`.deb`, `.rpm`, AppImage; x86_64 and ARM64), Windows (`.exe`, `.msi`) and macOS (Apple Silicon and Intel `.dmg`), built by GitHub Actions.

### Data safety

- Atomic writes, a cross-process write lock, retries for failed saves, and a prompt before closing with unsaved changes.
- Unsaved changes in a drawing deleted by another program are kept as a `(recovered)` drawing.
- New file and folder names are checked to be valid on Linux, macOS and Windows.

[Unreleased]: https://github.com/noehr-luca/drawbox/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/noehr-luca/drawbox/releases/tag/v0.1.0
