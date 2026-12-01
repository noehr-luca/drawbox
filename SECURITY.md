# Security policy

## Reporting a vulnerability

Please report security problems **privately** through GitHub's
[private vulnerability reporting](https://github.com/noehr-luca/drawbox/security/advisories/new)
for this repository, not in a public issue. Include the Drawbox version, your
OS, and steps to reproduce. You should get a reply within a week.

Only the latest release is supported with security fixes.

## Security model

Drawbox is a local desktop app. It has no server, accounts or telemetry, and
it makes no network requests of its own.

- **Webview isolation.** The Content Security Policy in
  `src-tauri/tauri.conf.json` only allows the app's own files, `data:`/`blob:`
  URLs and Tauri IPC. Links open in the system browser and never load inside
  the app.
- **File access.** The frontend can only read and write files through the app's
  own commands, which are confined to the workspace folder (`..`, absolute paths
  and symlinks that leave the workspace are rejected). The exceptions are files
  you pick in a native open/save dialog, and images you drop onto the canvas,
  which are read only if they are image files under 50 MB.
- **MCP server.** `drawing-mcp` gives whichever MCP client runs it read and
  write access to the workspace folder (and only that folder). Only connect it
  to clients you trust with your drawings. It communicates over stdio and does
  not open network ports.
- **Deleting** moves files to the system trash; nothing is deleted permanently.

## Known dependency advisories

`npm audit --omit=dev` reports these, which are dependencies of
`@excalidraw/excalidraw` 0.18 that we can't upgrade without upstream changes:

| Package | Severity | Why it doesn't affect Drawbox |
|---|---|---|
| `cross-spawn` 7.0.6 (via `cross-env`) | critical | A command-line tool listed as an Excalidraw dependency. It is not part of the app bundle and never runs. |
| `katex` 0.16 (via `mermaid`) | low | Only used to render math in Mermaid diagrams pasted into the canvas; the advisory needs untrusted KaTeX macros, and the app has no network or privileged context to reach. |

Vulnerable `lodash-es` and `nanoid` versions pulled in by Excalidraw are
replaced with fixed versions through `overrides` in `package.json`. Rust
dependencies are checked against the RustSec database in CI with
`cargo deny check advisories`.
