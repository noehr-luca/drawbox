# Third-party notices

Drawbox is MIT-licensed (see [LICENSE](LICENSE)). It is built on, and its
installers bundle, the open-source software listed here. Drawbox is an
independent project and is not affiliated with or endorsed by the Excalidraw
team.

## Excalidraw

The drawing editor is the unmodified [`@excalidraw/excalidraw`](https://www.npmjs.com/package/@excalidraw/excalidraw)
package (0.18.x) by the Excalidraw team and contributors.

- Source: <https://github.com/excalidraw/excalidraw>
- License: MIT, Copyright (c) 2020 Excalidraw

"Excalidraw" is used here only to describe compatibility with the
`.excalidraw` file format and to credit the editor component.

### Fonts bundled with Excalidraw

The app ships Excalidraw's fonts so that it works offline. They are copied
unmodified from the npm package at build time (`scripts/copy-assets.mjs`).

| Font | License | Upstream |
|---|---|---|
| Excalifont | SIL Open Font License 1.1 | <https://github.com/excalidraw/excalifont> |
| Virgil | SIL Open Font License 1.1 | <https://github.com/excalidraw/virgil> |
| Nunito | SIL Open Font License 1.1 | <https://github.com/googlefonts/nunito> |
| Lilita One | SIL Open Font License 1.1 | <https://fonts.google.com/specimen/Lilita+One> |
| Comic Shanns | MIT | <https://github.com/shannpersand/comic-shanns> |
| Cascadia Code | SIL Open Font License 1.1 | <https://github.com/microsoft/cascadia-code> |
| Liberation Sans | SIL Open Font License 1.1 | <https://github.com/liberationfonts/liberation-fonts> |
| Assistant | SIL Open Font License 1.1 | <https://github.com/hafontia/Assistant> |
| Xiaolai | SIL Open Font License 1.1 | <https://github.com/lxgw/kose-font> |

The SIL Open Font License 1.1 is available at <https://openfontlicense.org>.

## Desktop shell and interface

| Component | License | Source |
|---|---|---|
| Tauri (`tauri`, `@tauri-apps/api`, dialog, fs and opener plugins) | Apache-2.0 OR MIT | <https://github.com/tauri-apps/tauri> |
| React, React DOM | MIT, Copyright (c) Meta Platforms, Inc. and affiliates | <https://github.com/facebook/react> |
| rmcp (Model Context Protocol Rust SDK) | Apache-2.0 | <https://github.com/modelcontextprotocol/rust-sdk> |
| notify (file watching) | CC0-1.0 | <https://github.com/notify-rs/notify> |
| trash | MIT | <https://github.com/Byron/trash-rs> |
| serde, serde_json, tokio, dirs, dunce, thiserror, fastrand | MIT and/or Apache-2.0 | crates.io |

On Linux the app uses the system's WebKitGTK; on Windows, Microsoft Edge
WebView2; on macOS, WKWebView. These are part of the operating system (or
installed by the Windows installer) and are not redistributed by Drawbox.

## Complete dependency licences

Every Rust crate in the build is checked against an allow-list of licences
in CI with [cargo-deny](https://github.com/EmbarkStudios/cargo-deny) (see
[`deny.toml`](deny.toml)). The licences in the dependency tree are 0BSD,
Apache-2.0 (with and without LLVM exception), BSD-2/3-Clause, BSL-1.0,
CC0-1.0, ISC, MIT, MIT-0, MPL-2.0, Unicode-3.0, Unlicense and Zlib.

MPL-2.0 applies to `cssparser`, `selectors`, `dtoa-short` (used by Tauri) and
`option-ext` (used by `dirs`). They are used unmodified; their source code is
available from crates.io.

To list the licence of every crate:

```bash
cargo deny list
```

and of every npm package that ends up in the frontend bundle:

```bash
npx license-checker --production --summary
```
