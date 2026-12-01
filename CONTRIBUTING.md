# Contributing to Drawbox

Thanks for helping! Bug reports, small fixes, documentation and focused features are all welcome.

## Before you start

- **Bugs:** open an issue with your OS and version, the Drawbox version (Settings → About), what you did, what you expected, and what happened. If a drawing is involved, attach a small `.excalidraw` file that shows the problem, but only if it contains nothing private.
- **Features:** please open an issue first, so we can agree on the approach before you spend time on it. Drawbox aims to stay small: a fast, offline, file-based home for Excalidraw drawings.
- **Security problems:** don't open a public issue; see [SECURITY.md](SECURITY.md).

## Development setup

You need Rust 1.91+, Node.js 20+ and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) for your OS.

```bash
npm ci
```

```bash
npm run tauri dev
```

The dev app uses the same settings folder as an installed Drawbox. To keep test drawings apart, choose a separate workspace folder on the setup screen, or with **⋯ → Change workspace folder…**.

## Checks to run before a pull request

```bash
npm run typecheck
```

```bash
npm test
```

```bash
cargo fmt --all
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo test --workspace
```

CI runs the same checks on Linux, Windows and macOS. If your change touches something the automated tests can't reach (windows, dialogs, drag and drop, the file watcher on a real desktop), go through the relevant part of [docs/MANUAL_TESTING.md](docs/MANUAL_TESTING.md) and say in the pull request what you tested and on which OS.

## Guidelines

- **Keep files compatible.** Drawings must stay standard `.excalidraw` files that excalidraw.com opens. Never drop fields you don't understand; scenes are handled as loose JSON for this reason.
- **Never lose user data.** Writes go through `write_atomic`, read-modify-writes take the workspace lock, and deleting goes to the system trash. New file operations belong in `crates/core` with tests.
- **Stay offline.** Don't add runtime network access or loosen the CSP in `src-tauri/tauri.conf.json`; `src/__tests__/offline.test.ts` guards it.
- **Cross-platform paths.** Paths inside the workspace use `/`. Convert OS paths only at the edges, and test with Windows paths in mind.
- **Style.** `cargo fmt` for Rust. For TypeScript, follow the existing code (2 spaces, double quotes). Comments explain *why*, not what.
- **Commits.** Small, focused commits with a clear message. Add a line to the "Unreleased" section of [CHANGELOG.md](CHANGELOG.md) for user-visible changes.

## Project layout

See the "Project layout" and "How it works" sections of the [README](README.md).

## Licence

By contributing, you agree that your contributions are licensed under the project's [MIT License](LICENSE).
