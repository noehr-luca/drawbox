//! Drives the real `drawing-mcp` binary through an MCP client over stdio.

use std::path::PathBuf;

use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult};
use rmcp::service::{RoleClient, RunningService};
use rmcp::transport::{ConfigureCommandExt, TokioChildProcess};
use serde_json::{Value, json};

struct Tmp(PathBuf);

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tmp() -> Tmp {
    let base = std::env::var_os("TMPDIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let p = base.join(format!(
        "drawing-mcp-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(p.join("ws")).unwrap();
    Tmp(p)
}

async fn client(t: &Tmp) -> RunningService<RoleClient, ()> {
    let ws = t.0.join("ws");
    let home = t.0.clone();
    let transport = TokioChildProcess::new(
        tokio::process::Command::new(env!("CARGO_BIN_EXE_drawing-mcp")).configure(move |cmd| {
            cmd.arg("--workspace").arg(&ws);
            // Keep the shared lock file (in the config dir) inside the temp dir.
            cmd.env("XDG_CONFIG_HOME", home.join("config"));
            cmd.env("XDG_DATA_HOME", home.join("data"));
        }),
    )
    .unwrap();
    ().serve(transport).await.expect("server starts")
}

async fn call(
    c: &RunningService<RoleClient, ()>,
    tool: &'static str,
    args: Value,
) -> CallToolResult {
    let args = args.as_object().cloned().unwrap_or_default();
    c.call_tool(CallToolRequestParams::new(tool).with_arguments(args))
        .await
        .unwrap_or_else(|e| panic!("{tool}: {e}"))
}

fn text(r: &CallToolResult) -> String {
    r.content
        .iter()
        .filter_map(|c| c.as_text().map(|t| t.text.clone()))
        .collect::<Vec<_>>()
        .join("\n")
}

fn ok_json(r: &CallToolResult) -> Value {
    assert_ne!(r.is_error, Some(true), "tool failed: {}", text(r));
    serde_json::from_str(&text(r)).unwrap_or_else(|_| json!(text(r)))
}

#[tokio::test]
async fn round_trip() {
    let t = tmp();
    let c = client(&t).await;

    let tools: Vec<String> = c
        .list_all_tools()
        .await
        .unwrap()
        .into_iter()
        .map(|t| t.name.to_string())
        .collect();
    for name in [
        "list",
        "search",
        "read",
        "create",
        "add_elements",
        "update_elements",
        "delete_elements",
        "move",
        "delete",
        "create_folder",
    ] {
        assert!(
            tools.contains(&name.to_string()),
            "missing tool {name}: {tools:?}"
        );
    }

    // A diagram: labelled shapes joined by labelled arrows.
    let r = call(
        &c,
        "create",
        json!({
            "path": "diagrams/flow",
            "elements": [
                {"id": "client", "type": "rectangle", "x": 0, "y": 0, "label": "Client", "backgroundColor": "#a5d8ff"},
                {"id": "api", "type": "diamond", "x": 280, "y": -20, "width": 180, "height": 120, "label": "API"},
                {"id": "db", "type": "ellipse", "x": 560, "y": 0, "label": "Database"},
                {"type": "arrow", "start": "client", "end": "api", "label": "HTTP"},
                {"type": "arrow", "start": "api", "end": "db"}
            ]
        }),
    )
    .await;
    let created = ok_json(&r);
    assert_eq!(created["path"], "diagrams/flow.excalidraw");
    assert_eq!(created["created"].as_array().unwrap().len(), 5);

    // The file on disk is a complete Excalidraw scene.
    let file: Value =
        serde_json::from_slice(&std::fs::read(t.0.join("ws/diagrams/flow.excalidraw")).unwrap())
            .unwrap();
    assert_eq!(file["type"], "excalidraw");
    let els = file["elements"].as_array().unwrap();
    assert_eq!(els.len(), 9, "5 elements + 4 labels");
    let arrows: Vec<&Value> = els.iter().filter(|e| e["type"] == "arrow").collect();
    assert_eq!(arrows.len(), 2);
    assert_eq!(arrows[0]["startBinding"]["elementId"], "client");
    assert_eq!(arrows[0]["endBinding"]["elementId"], "api");

    // read: compact summary with labels folded in.
    let summary = ok_json(&call(&c, "read", json!({"path": "diagrams/flow.excalidraw"})).await);
    let elements = summary["elements"].as_array().unwrap();
    assert_eq!(elements.len(), 5);
    let db = elements.iter().find(|e| e["id"] == "db").unwrap();
    assert_eq!(db["text"], "Database");
    assert!(db["labelId"].is_string());

    // add / update / delete elements.
    let added = ok_json(
        &call(
            &c,
            "add_elements",
            json!({"path": "diagrams/flow.excalidraw", "elements": [
                {"id": "cache", "type": "rectangle", "x": 560, "y": 200, "label": "Cache"},
                {"type": "arrow", "start": "api", "end": "cache", "strokeStyle": "dashed"}
            ]}),
        )
        .await,
    );
    assert_eq!(added["created"][0], "cache");
    ok_json(
        &call(
            &c,
            "update_elements",
            json!({"path": "diagrams/flow.excalidraw", "updates": [
                {"id": "cache", "y": 300, "label": "Redis cache", "backgroundColor": "#ffec99"}
            ]}),
        )
        .await,
    );
    let summary = ok_json(&call(&c, "read", json!({"path": "diagrams/flow.excalidraw"})).await);
    let cache = summary["elements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == "cache")
        .unwrap()
        .clone();
    assert_eq!(cache["text"], "Redis cache");
    assert_eq!(cache["y"], 300.0);
    ok_json(
        &call(
            &c,
            "delete_elements",
            json!({"path": "diagrams/flow.excalidraw", "ids": ["cache"]}),
        )
        .await,
    );
    let summary = ok_json(&call(&c, "read", json!({"path": "diagrams/flow.excalidraw"})).await);
    assert!(
        !summary["elements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|e| e["id"] == "cache")
    );

    // search finds text inside drawings.
    let hits = ok_json(&call(&c, "search", json!({"query": "database"})).await);
    assert_eq!(hits[0]["path"], "diagrams/flow.excalidraw");
    assert_eq!(hits[0]["matched"], "text");

    // Folders, move/rename, list.
    ok_json(&call(&c, "create_folder", json!({"path": "archive/2026"})).await);
    let moved = ok_json(
        &call(
            &c,
            "move",
            json!({"from": "diagrams/flow.excalidraw", "to": "archive/2026/flow v1"}),
        )
        .await,
    );
    assert_eq!(moved["to"], "archive/2026/flow v1.excalidraw");
    let listing = text(&call(&c, "list", json!({})).await);
    assert!(
        listing.contains("archive/2026/flow v1.excalidraw"),
        "{listing}"
    );
    assert!(
        listing.find("archive/").unwrap() < listing.find("diagrams/").unwrap(),
        "{listing}"
    );

    // Paths outside the workspace are refused.
    for (tool, args) in [
        ("read", json!({"path": "../secret.excalidraw"})),
        ("create", json!({"path": "../../escape"})),
        ("move", json!({"from": "archive", "to": "../archive"})),
        ("delete", json!({"path": "/etc/passwd"})),
        ("create_folder", json!({"path": "a/../../b"})),
    ] {
        let r = call(&c, tool, args).await;
        assert_eq!(r.is_error, Some(true), "{tool} should fail");
        assert!(text(&r).contains("outside the workspace"), "{}", text(&r));
    }
    assert!(!t.0.join("escape.excalidraw").exists());

    // Bad element input is reported, not applied.
    let r = call(
        &c,
        "add_elements",
        json!({"path": "archive/2026/flow v1.excalidraw", "elements": [{"type": "arrow", "start": "nope"}]}),
    )
    .await;
    assert_eq!(r.is_error, Some(true));

    // delete moves to the trash.
    let r = call(&c, "delete", json!({"path": "archive"})).await;
    if r.is_error != Some(true) {
        assert!(!t.0.join("ws/archive").exists());
    } else {
        eprintln!("trash unavailable here: {}", text(&r));
    }

    c.cancel().await.unwrap();
}

#[tokio::test]
async fn read_leaves_out_image_data() {
    let t = tmp();
    let big = "A".repeat(50_000);
    let scene = json!({
        "type": "excalidraw", "version": 2, "source": "test",
        "elements": [{"id": "img", "type": "image", "x": 0, "y": 0, "width": 10, "height": 10,
                      "fileId": "f1", "version": 1, "versionNonce": 1, "isDeleted": false}],
        "appState": {}, "files": {"f1": {"id": "f1", "mimeType": "image/png", "dataURL": format!("data:image/png;base64,{big}")}}
    });
    std::fs::write(
        t.0.join("ws/pic.excalidraw"),
        serde_json::to_vec(&scene).unwrap(),
    )
    .unwrap();
    let c = client(&t).await;
    let r = call(&c, "read", json!({"path": "pic.excalidraw"})).await;
    let out = text(&r);
    assert!(out.len() < 1000, "summary is small: {} bytes", out.len());
    assert!(out.contains("\"fileId\":\"f1\""));
    assert!(out.contains("image/png"));
    c.cancel().await.unwrap();
}
