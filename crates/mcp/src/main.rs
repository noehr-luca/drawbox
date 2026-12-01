//! stdio MCP server over the drawing workspace.
//!
//! Works directly on the `.excalidraw` files, whether or not the app runs;
//! the app picks up changes through its file watcher. The workspace comes
//! from the app's config, or from `--workspace <path>`.

use std::path::PathBuf;

use drawing_core::app_info::app_info;
use drawing_core::elements::{
    ElementInput, ElementUpdate, add_elements, delete_elements, update_elements,
};
use drawing_core::workspace::{NodeKind, with_extension};
use drawing_core::{TreeNode, Workspace, config, scene, search, summary};
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router};
use serde::Deserialize;

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct PathArgs {
    /// Path relative to the workspace, e.g. "projects/plan.excalidraw".
    path: String,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct SearchArgs {
    /// Words to look for in drawing names, folder paths and text inside drawings.
    query: String,
    /// Maximum number of results (default 20).
    #[serde(default)]
    limit: Option<usize>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct CreateArgs {
    /// Path relative to the workspace; ".excalidraw" is added if missing.
    /// Missing folders are created.
    path: String,
    /// Optional initial elements (same format as add_elements).
    #[serde(default)]
    elements: Vec<ElementInput>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct AddArgs {
    /// Drawing path relative to the workspace.
    path: String,
    /// Elements to add. Arrows may connect to elements created in the same
    /// call (give those an `id`) or to existing element ids.
    elements: Vec<ElementInput>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct UpdateArgs {
    /// Drawing path relative to the workspace.
    path: String,
    updates: Vec<ElementUpdate>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct DeleteElementsArgs {
    /// Drawing path relative to the workspace.
    path: String,
    /// Ids of elements to remove. Their labels go with them; connected
    /// arrows stay but are disconnected.
    ids: Vec<String>,
}

#[derive(Debug, Deserialize, schemars::JsonSchema)]
struct MoveArgs {
    /// Current path of a drawing or folder.
    from: String,
    /// New path. Renaming and moving are the same operation. Never overwrites.
    to: String,
}

#[derive(Clone)]
struct DrawingServer {
    /// Set by `--workspace`; otherwise the app's config is read per call,
    /// so switching workspaces in the app takes effect immediately.
    fixed_root: Option<PathBuf>,
    tool_router: ToolRouter<Self>,
}

fn ok(text: impl Into<String>) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(text.into())])
}

fn fail(e: impl std::fmt::Display) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(e.to_string())])
}

fn json(v: &impl serde::Serialize) -> String {
    serde_json::to_string(v).unwrap_or_else(|e| format!("serialization error: {e}"))
}

fn render_tree(nodes: &[TreeNode], depth: usize, out: &mut String) {
    for n in nodes {
        let indent = "  ".repeat(depth);
        match n.kind {
            NodeKind::Folder => {
                out.push_str(&format!("{indent}{}/\n", n.path));
                render_tree(n.children.as_deref().unwrap_or(&[]), depth + 1, out);
            }
            NodeKind::Drawing => out.push_str(&format!("{indent}{}\n", n.path)),
        }
    }
}

macro_rules! tri {
    ($e:expr) => {
        match $e {
            Ok(v) => v,
            Err(e) => return fail(e),
        }
    };
}

#[tool_router]
impl DrawingServer {
    fn new(fixed_root: Option<PathBuf>) -> Self {
        Self {
            fixed_root,
            tool_router: Self::tool_router(),
        }
    }

    fn workspace(&self) -> drawing_core::Result<Workspace> {
        let root = match &self.fixed_root {
            Some(r) => r.clone(),
            None => config::load_config()
                .workspace
                .ok_or(drawing_core::Error::NoWorkspace)?,
        };
        Workspace::open(root)
    }

    #[tool(
        description = "List all drawings and folders in the workspace as a tree (folders end with '/'). Paths shown are what the other tools take."
    )]
    async fn list(&self) -> CallToolResult {
        let ws = tri!(self.workspace());
        let tree = tri!(ws.tree());
        let mut out = String::new();
        render_tree(&tree, 0, &mut out);
        if out.is_empty() {
            out = "(the workspace is empty)".into();
        }
        ok(out)
    }

    #[tool(
        description = "Fuzzy search drawing names, folder paths and the text inside drawings (the app's quick search). Returns the best matches first."
    )]
    async fn search(&self, Parameters(a): Parameters<SearchArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        let hits = tri!(search::search(
            &ws,
            &a.query,
            a.limit.unwrap_or(20).clamp(1, 200)
        ));
        ok(json(&hits))
    }

    #[tool(
        description = "Read a drawing as a compact element list: id, type, position, size, text/label, colours, arrow connections. Labels are folded into their shapes (labelId is the label's own element id). Embedded image data is left out."
    )]
    async fn read(&self, Parameters(a): Parameters<PathArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        let s = tri!(ws.read_scene(&a.path));
        ok(json(&summary::summarize(&a.path, &s)))
    }

    #[tool(
        description = "Create a new drawing, optionally with initial elements. Fails if the file exists."
    )]
    async fn create(&self, Parameters(a): Parameters<CreateArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        let mut s = scene::new_scene();
        let ids = tri!(add_elements(&mut s, &a.elements));
        let path = tri!(ws.create_drawing(&with_extension(&a.path), Some(&s)));
        ok(json(&serde_json::json!({ "path": path, "created": ids })))
    }

    #[tool(
        description = "Add elements to a drawing. Shapes: rectangle, ellipse, diamond (x, y = top-left, width/height optional, `label` = centred text). Text: `text`. Arrows: `start`/`end` = ids of the shapes they connect (routed and bound automatically), optional `label`. Lines/free arrows: `points` relative to x, y. Coordinates are pixels, y grows downward. Returns the new ids."
    )]
    async fn add_elements(&self, Parameters(a): Parameters<AddArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        let ids = tri!(ws.update_scene(&a.path, |s| add_elements(s, &a.elements)));
        ok(json(&serde_json::json!({ "path": a.path, "created": ids })))
    }

    #[tool(
        description = "Change existing elements by id: position, size, label/text, colours, styles, arrow connections. Omitted fields stay. Moving a shape re-centres its label and re-routes connected arrows."
    )]
    async fn update_elements(&self, Parameters(a): Parameters<UpdateArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        let ids = tri!(ws.update_scene(&a.path, |s| update_elements(s, &a.updates)));
        ok(json(&serde_json::json!({ "path": a.path, "updated": ids })))
    }

    #[tool(
        description = "Remove elements from a drawing by id (labels included; connected arrows are kept but disconnected)."
    )]
    async fn delete_elements(
        &self,
        Parameters(a): Parameters<DeleteElementsArgs>,
    ) -> CallToolResult {
        let ws = tri!(self.workspace());
        let ids = tri!(ws.update_scene(&a.path, |s| delete_elements(s, &a.ids)));
        ok(json(&serde_json::json!({ "path": a.path, "deleted": ids })))
    }

    #[tool(
        name = "move",
        description = "Move or rename a drawing or folder within the workspace. Drawings keep the .excalidraw extension. Never overwrites an existing entry."
    )]
    async fn move_entry(&self, Parameters(a): Parameters<MoveArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        let to = tri!(ws.move_entry(&a.from, &a.to));
        ok(json(&serde_json::json!({ "from": a.from, "to": to })))
    }

    #[tool(description = "Move a drawing or folder to the OS trash (recoverable from there).")]
    async fn delete(&self, Parameters(a): Parameters<PathArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        tri!(ws.trash(&a.path));
        ok(json(&serde_json::json!({ "trashed": a.path })))
    }

    #[tool(description = "Create a folder (and any missing parent folders).")]
    async fn create_folder(&self, Parameters(a): Parameters<PathArgs>) -> CallToolResult {
        let ws = tri!(self.workspace());
        let path = tri!(ws.create_folder(&a.path));
        ok(json(&serde_json::json!({ "created": path })))
    }
}

const INSTRUCTIONS: &str = "Tools for a folder of Excalidraw drawings (.excalidraw files) that the user also edits in a desktop app. \
All paths are relative to the workspace folder. Changes show up in the app within about a second. \
To diagram: create (or add_elements) with shapes that have ids and labels, then arrows whose start/end are those ids. \
Layout: pixels, origin top-left, y grows down; a 160x80 box with ~80px gaps reads well. \
Nice fills: #a5d8ff blue, #b2f2bb green, #ffec99 yellow, #ffc9c9 red, #d0bfff violet; strokes: #1971c2, #2f9e44, #f08c00, #e03131. \
Use read to see element ids before updating or deleting.";

#[tool_handler(router = self.tool_router)]
impl ServerHandler for DrawingServer {
    fn get_info(&self) -> ServerConfig {
        let name = format!("{}-mcp", app_info().name.to_lowercase());
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(name, env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }
}

fn usage() -> String {
    format!(
        "{name} MCP server (stdio)\n\nUSAGE: drawing-mcp [--workspace <folder>]\n\n\
         Without --workspace, the workspace configured in the {name} app is used.",
        name = app_info().name
    )
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let mut root: Option<PathBuf> = None;
    while let Some(a) = args.next() {
        match a.as_str() {
            "--workspace" | "-w" => {
                let p = args.next().ok_or("--workspace needs a folder")?;
                root = Some(PathBuf::from(p));
            }
            s if s.starts_with("--workspace=") => {
                root = Some(PathBuf::from(&s["--workspace=".len()..]));
            }
            "--help" | "-h" => {
                eprintln!("{}", usage());
                return Ok(());
            }
            "--version" | "-V" => {
                eprintln!("{}", env!("CARGO_PKG_VERSION"));
                return Ok(());
            }
            other => return Err(format!("unknown argument {other:?}\n\n{}", usage()).into()),
        }
    }
    if let Some(r) = &root {
        // Fail early on a bad --workspace instead of on every call.
        Workspace::open(r).map_err(|e| format!("--workspace {}: {e}", r.display()))?;
    }
    let service = DrawingServer::new(root)
        .serve(rmcp::transport::stdio())
        .await?;
    service.waiting().await?;
    Ok(())
}
