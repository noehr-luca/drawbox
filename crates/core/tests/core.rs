use std::fs;
use std::path::{Path, PathBuf};

use drawing_core::elements::{
    ElementInput, ElementUpdate, add_elements, delete_elements, update_elements,
};
use drawing_core::merge::merge_scenes;
use drawing_core::scene::{self, elements};
use drawing_core::search::{MatchKind, search};
use drawing_core::sync::{self, SyncOutcome};
use drawing_core::workspace::NodeKind;
use drawing_core::{Error, Workspace};
use serde_json::{Value, json};

struct Tmp(PathBuf);

impl Tmp {
    fn new(tag: &str) -> Self {
        let base = std::env::var_os("TMPDIR")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir);
        let p = base.join(format!("drawing-core-{tag}-{}", fastrand_suffix()));
        fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn fastrand_suffix() -> String {
    format!(
        "{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    )
}

fn ws(tmp: &Tmp) -> Workspace {
    let root = tmp.path().join("ws");
    fs::create_dir_all(&root).unwrap();
    Workspace::open_with_lock(&root, tmp.path().join("lock")).unwrap()
}

fn input(v: Value) -> ElementInput {
    serde_json::from_value(v).unwrap()
}

fn el<'a>(scene: &'a Value, id: &str) -> &'a Value {
    elements(scene)
        .iter()
        .find(|e| e["id"] == id)
        .unwrap_or_else(|| panic!("no element {id}"))
}

// ------------------------------------------------------------ paths

#[test]
fn resolve_confines_paths() {
    let t = Tmp::new("resolve");
    let w = ws(&t);
    assert!(w.resolve("a/b.excalidraw").unwrap().starts_with(w.root()));
    assert!(
        w.resolve("a/../b.excalidraw")
            .unwrap()
            .starts_with(w.root())
    );
    assert_eq!(w.resolve("").unwrap(), w.root());
    for bad in ["../x", "a/../../x", "/etc/passwd", "..", "a/../.."] {
        assert!(
            matches!(w.resolve(bad), Err(Error::OutsideWorkspace(_))),
            "{bad} should be rejected"
        );
    }
}

#[cfg(unix)]
#[test]
fn resolve_rejects_symlink_escapes() {
    let t = Tmp::new("symlink");
    let w = ws(&t);
    let outside = t.path().join("outside");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("secret.excalidraw"), "{}").unwrap();
    std::os::unix::fs::symlink(&outside, w.root().join("link")).unwrap();
    std::os::unix::fs::symlink(
        outside.join("secret.excalidraw"),
        w.root().join("file.excalidraw"),
    )
    .unwrap();
    std::os::unix::fs::symlink(t.path().join("nowhere"), w.root().join("dangling")).unwrap();

    assert!(matches!(
        w.resolve("link/secret.excalidraw"),
        Err(Error::OutsideWorkspace(_))
    ));
    assert!(matches!(
        w.resolve("link/new.excalidraw"),
        Err(Error::OutsideWorkspace(_))
    ));
    assert!(matches!(
        w.resolve("file.excalidraw"),
        Err(Error::OutsideWorkspace(_))
    ));
    assert!(matches!(
        w.resolve("dangling"),
        Err(Error::OutsideWorkspace(_))
    ));
    assert!(w.read_scene("link/secret.excalidraw").is_err());
    assert!(w.create_drawing("link/new", None).is_err());
    // An internal symlink is fine.
    fs::create_dir_all(w.root().join("real")).unwrap();
    std::os::unix::fs::symlink(w.root().join("real"), w.root().join("alias")).unwrap();
    assert!(w.resolve("alias/x.excalidraw").is_ok());
    // The tree skips the escaping links.
    let names: Vec<String> = w.tree().unwrap().into_iter().map(|n| n.name).collect();
    assert!(!names.contains(&"link".to_string()));
    assert!(!names.contains(&"file.excalidraw".to_string()));
}

// ------------------------------------------------------------ file ops

#[test]
fn tree_sorts_folders_first_and_skips_others() {
    let t = Tmp::new("tree");
    let w = ws(&t);
    w.create_drawing("b drawing", None).unwrap();
    w.create_drawing("A drawing.excalidraw", None).unwrap();
    w.create_folder("zeta").unwrap();
    w.create_folder("Alpha/inner").unwrap();
    w.create_drawing("Alpha/inner/deep", None).unwrap();
    fs::write(w.root().join("notes.txt"), "x").unwrap();
    fs::write(w.root().join(".hidden.excalidraw"), "{}").unwrap();

    let tree = w.tree().unwrap();
    let names: Vec<&str> = tree.iter().map(|n| n.name.as_str()).collect();
    assert_eq!(
        names,
        [
            "Alpha",
            "zeta",
            "A drawing.excalidraw",
            "b drawing.excalidraw"
        ]
    );
    assert_eq!(tree[0].kind, NodeKind::Folder);
    let inner = &tree[0].children.as_ref().unwrap()[0];
    assert_eq!(inner.path, "Alpha/inner");
    assert_eq!(
        inner.children.as_ref().unwrap()[0].path,
        "Alpha/inner/deep.excalidraw"
    );
    assert_eq!(w.drawings().unwrap().len(), 3);

    // Display names sort naturally: "Untitled" before "Untitled 2".
    w.create_folder("n").unwrap();
    w.create_drawing("n/Untitled 2", None).unwrap();
    w.create_drawing("n/Untitled", None).unwrap();
    let n = w
        .tree()
        .unwrap()
        .into_iter()
        .find(|x| x.name == "n")
        .unwrap();
    let names: Vec<String> = n.children.unwrap().into_iter().map(|c| c.name).collect();
    assert_eq!(names, ["Untitled.excalidraw", "Untitled 2.excalidraw"]);
}

#[test]
fn create_move_rename_trash() {
    let t = Tmp::new("ops");
    let w = ws(&t);
    let p = w.create_drawing("one", None).unwrap();
    assert_eq!(p, "one.excalidraw");
    assert!(matches!(
        w.create_drawing("one", None),
        Err(Error::AlreadyExists(_))
    ));
    let scene = w.read_scene(&p).unwrap();
    assert_eq!(scene["type"], "excalidraw");

    assert_eq!(
        w.unique_drawing_path("", "one").unwrap(),
        "one 2.excalidraw"
    );
    assert_eq!(
        w.unique_drawing_path("", "Untitled").unwrap(),
        "Untitled.excalidraw"
    );

    // Rename keeps the extension.
    assert_eq!(
        w.move_entry("one.excalidraw", "renamed").unwrap(),
        "renamed.excalidraw"
    );
    // Move into a new folder (created on the fly).
    assert_eq!(
        w.move_entry("renamed.excalidraw", "dir/renamed.excalidraw")
            .unwrap(),
        "dir/renamed.excalidraw"
    );
    // Never overwrite.
    w.create_drawing("other", None).unwrap();
    assert!(matches!(
        w.move_entry("other.excalidraw", "dir/renamed"),
        Err(Error::AlreadyExists(_))
    ));
    // Folders move with their contents but not into themselves.
    assert!(w.move_entry("dir", "dir/sub").is_err());
    assert_eq!(w.move_entry("dir", "moved").unwrap(), "moved");
    assert!(w.read_scene("moved/renamed.excalidraw").is_ok());
    assert!(w.move_entry("../x", "y").is_err());

    // Trash: needs a freedesktop trash; point it at the temp dir.
    // SAFETY: tests in this binary don't read XDG_DATA_HOME concurrently.
    unsafe { std::env::set_var("XDG_DATA_HOME", t.path().join("xdg")) };
    match w.trash("moved") {
        Ok(()) => assert!(!w.root().join("moved").exists()),
        Err(Error::Trash(e)) => eprintln!("trash unavailable in this environment: {e}"),
        Err(e) => panic!("{e}"),
    }
    assert!(w.trash("").is_err());
    assert!(matches!(
        w.trash("missing.excalidraw"),
        Err(Error::NotFound(_))
    ));
}

#[test]
fn atomic_write_leaves_no_temp_files() {
    let t = Tmp::new("atomic");
    let w = ws(&t);
    let p = w.create_drawing("a", None).unwrap();
    for i in 0..20 {
        w.update_scene(&p, |s| {
            add_elements(
                s,
                &[input(json!({"type": "rectangle", "x": i * 10, "y": 0}))],
            )
            .map(|_| ())
        })
        .unwrap();
    }
    let names: Vec<String> = fs::read_dir(w.root())
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(names, ["a.excalidraw"]);
    assert_eq!(elements(&w.read_scene(&p).unwrap()).len(), 20);
}

#[test]
fn deleted_elements_are_not_written() {
    let t = Tmp::new("pruned");
    let w = ws(&t);
    let p = w.create_drawing("a", None).unwrap();
    let mut s = w.read_scene(&p).unwrap();
    add_elements(&mut s, &[input(json!({"id": "r", "type": "rectangle"}))]).unwrap();
    s["elements"][0]["isDeleted"] = json!(true);
    w.write_scene(&p, &s).unwrap();
    assert!(elements(&w.read_scene(&p).unwrap()).is_empty());
}

// ------------------------------------------------------------ search

#[test]
fn search_names_paths_and_text() {
    let t = Tmp::new("search");
    let w = ws(&t);
    w.create_drawing("Architecture overview", None).unwrap();
    w.create_drawing("projects/backend/database", None).unwrap();
    let p = w.create_drawing("misc/notes", None).unwrap();
    w.update_scene(&p, |s| {
        add_elements(
            s,
            &[
                input(json!({"type": "rectangle", "label": "Payment gateway"})),
                input(json!({"type": "text", "text": "Remember the milk"})),
            ],
        )
        .map(|_| ())
    })
    .unwrap();

    let hits = search(&w, "arch", 10).unwrap();
    assert_eq!(hits[0].path, "Architecture overview.excalidraw");
    assert_eq!(hits[0].matched, MatchKind::Name);

    let hits = search(&w, "backend", 10).unwrap();
    assert_eq!(hits[0].path, "projects/backend/database.excalidraw");
    assert_eq!(hits[0].matched, MatchKind::Path);

    let hits = search(&w, "gateway", 10).unwrap();
    assert_eq!(hits[0].path, "misc/notes.excalidraw");
    assert_eq!(hits[0].matched, MatchKind::Text);
    assert_eq!(hits[0].snippet.as_deref(), Some("Payment gateway"));

    // Wrapped labels are searched (and shown) unwrapped.
    let p2 = w.create_drawing("misc/infra", None).unwrap();
    w.update_scene(&p2, |s| {
        add_elements(
            s,
            &[input(
                json!({"type": "ellipse", "width": 120, "label": "Kubernetes cluster"}),
            )],
        )
        .map(|_| ())
    })
    .unwrap();
    let hits = search(&w, "kubernetes cluster", 10).unwrap();
    assert_eq!(hits[0].path, "misc/infra.excalidraw");
    assert_eq!(hits[0].snippet.as_deref(), Some("Kubernetes cluster"));
    std::fs::remove_file(w.root().join(&p2)).ok();

    let hits = search(&w, "milk", 10).unwrap();
    assert_eq!(hits.len(), 1);

    assert!(search(&w, "zzzzqqq", 10).unwrap().is_empty());
    assert_eq!(search(&w, "", 10).unwrap().len(), 3);
    assert_eq!(search(&w, "", 2).unwrap().len(), 2);
}

// ------------------------------------------------------------ elements

#[test]
fn generates_labelled_shapes_and_bound_arrows() {
    let mut s = scene::new_scene();
    let ids = add_elements(
        &mut s,
        &[
            input(json!({"type": "arrow", "id": "a1", "start": "box", "end": "oval", "label": "calls"})),
            input(json!({"type": "rectangle", "id": "box", "x": 0, "y": 0, "width": 200, "height": 100, "label": "Client", "backgroundColor": "#a5d8ff"})),
            input(json!({"type": "ellipse", "id": "oval", "x": 400, "y": 0, "width": 200, "height": 100, "label": "Server"})),
        ],
    )
    .unwrap();
    assert_eq!(ids, ["a1", "box", "oval"]);

    let all = elements(&s);
    assert_eq!(all.len(), 6, "3 elements + 3 labels");
    // Every element has the fields Excalidraw expects.
    for e in all {
        for k in [
            "id",
            "type",
            "x",
            "y",
            "width",
            "height",
            "angle",
            "strokeColor",
            "backgroundColor",
            "fillStyle",
            "strokeWidth",
            "strokeStyle",
            "roughness",
            "opacity",
            "groupIds",
            "frameId",
            "index",
            "roundness",
            "seed",
            "version",
            "versionNonce",
            "isDeleted",
            "boundElements",
            "updated",
            "link",
            "locked",
        ] {
            assert!(e.get(k).is_some(), "{} lacks {k}", e["id"]);
        }
    }
    // Indices are valid and increasing in array order.
    let idx: Vec<&str> = all.iter().map(|e| e["index"].as_str().unwrap()).collect();
    assert!(idx.windows(2).all(|w| w[0] < w[1]), "{idx:?}");

    // Bound text label.
    let b = el(&s, "box");
    let label_id = b["boundElements"]
        .as_array()
        .unwrap()
        .iter()
        .find(|x| x["type"] == "text")
        .unwrap()["id"]
        .as_str()
        .unwrap();
    let label = el(&s, label_id);
    assert_eq!(label["containerId"], "box");
    assert_eq!(label["text"], "Client");
    assert_eq!(label["textAlign"], "center");
    assert_eq!(label["verticalAlign"], "middle");
    let lx = label["x"].as_f64().unwrap() + label["width"].as_f64().unwrap() / 2.0;
    let ly = label["y"].as_f64().unwrap() + label["height"].as_f64().unwrap() / 2.0;
    assert!(
        (lx - 100.0).abs() < 0.01 && (ly - 50.0).abs() < 0.01,
        "label centred"
    );

    // Arrow binding in both directions, endpoints just outside the shapes.
    let a = el(&s, "a1");
    assert_eq!(a["startBinding"]["elementId"], "box");
    assert_eq!(a["endBinding"]["elementId"], "oval");
    assert_eq!(a["endArrowhead"], "arrow");
    assert_eq!(a["elbowed"], false);
    for target in ["box", "oval"] {
        assert!(
            el(&s, target)["boundElements"]
                .as_array()
                .unwrap()
                .iter()
                .any(|x| x["id"] == "a1" && x["type"] == "arrow"),
            "{target} knows the arrow"
        );
    }
    let x0 = a["x"].as_f64().unwrap();
    let end_x = x0 + a["points"][1][0].as_f64().unwrap();
    assert!(x0 > 200.0 && x0 < 215.0, "starts right of the box: {x0}");
    assert!(
        end_x < 400.0 && end_x > 385.0,
        "ends left of the ellipse: {end_x}"
    );
    assert_eq!(a["points"][0], json!([0.0, 0.0]));
    assert!(
        a["boundElements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["type"] == "text")
    );
}

#[test]
fn rejects_bad_element_input() {
    let mut s = scene::new_scene();
    add_elements(&mut s, &[input(json!({"type": "rectangle", "id": "r"}))]).unwrap();
    assert!(add_elements(&mut s, &[input(json!({"type": "rectangle", "id": "r"}))]).is_err());
    assert!(add_elements(&mut s, &[input(json!({"type": "arrow", "start": "nope"}))]).is_err());
    assert!(add_elements(&mut s, &[input(json!({"type": "line", "start": "r"}))]).is_err());
    assert!(add_elements(&mut s, &[input(json!({"type": "text"}))]).is_err());
    assert!(serde_json::from_value::<ElementInput>(json!({"type": "hexagon"})).is_err());
    assert_eq!(elements(&s).len(), 1, "failed calls change nothing");
}

#[test]
fn long_labels_wrap_and_grow_the_container() {
    let mut s = scene::new_scene();
    add_elements(
        &mut s,
        &[input(
            json!({"type": "rectangle", "id": "r", "width": 120, "height": 40,
            "label": "a fairly long label that cannot possibly fit on one line"}),
        )],
    )
    .unwrap();
    let r = el(&s, "r");
    let t = elements(&s).iter().find(|e| e["type"] == "text").unwrap();
    assert!(t["text"].as_str().unwrap().contains('\n'));
    assert_eq!(
        t["originalText"],
        "a fairly long label that cannot possibly fit on one line"
    );
    assert!(r["height"].as_f64().unwrap() >= t["height"].as_f64().unwrap() + 10.0);
}

#[test]
fn update_moves_labels_and_reroutes_arrows() {
    let mut s = scene::new_scene();
    add_elements(
        &mut s,
        &[
            input(json!({"type": "rectangle", "id": "a", "x": 0, "y": 0, "label": "A"})),
            input(json!({"type": "rectangle", "id": "b", "x": 400, "y": 0, "label": "B"})),
            input(json!({"type": "rectangle", "id": "c", "x": 0, "y": 400})),
            input(json!({"type": "arrow", "id": "ab", "start": "a", "end": "b"})),
        ],
    )
    .unwrap();
    let v_before = el(&s, "ab")["version"].as_i64().unwrap();
    let u: ElementUpdate = serde_json::from_value(
        json!({"id": "b", "x": 400, "y": 300, "label": "B moved", "backgroundColor": "#ffc9c9"}),
    )
    .unwrap();
    update_elements(&mut s, &[u]).unwrap();
    let b = el(&s, "b");
    assert_eq!(b["y"], 300.0);
    assert_eq!(b["backgroundColor"], "#ffc9c9");
    let label = elements(&s)
        .iter()
        .find(|e| e["containerId"] == "b")
        .unwrap();
    assert_eq!(label["originalText"], "B moved");
    assert!(label["y"].as_f64().unwrap() > 300.0);
    let ab = el(&s, "ab");
    assert!(ab["version"].as_i64().unwrap() > v_before);
    assert!(
        ab["points"][1][1].as_f64().unwrap() > 100.0,
        "arrow now points down"
    );

    // Reconnect the arrow to c.
    let u: ElementUpdate = serde_json::from_value(json!({"id": "ab", "end": "c"})).unwrap();
    update_elements(&mut s, &[u]).unwrap();
    assert_eq!(el(&s, "ab")["endBinding"]["elementId"], "c");
    assert!(
        !el(&s, "b")["boundElements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == "ab")
    );
    assert!(
        el(&s, "c")["boundElements"]
            .as_array()
            .unwrap()
            .iter()
            .any(|x| x["id"] == "ab")
    );

    // Remove a label.
    let u: ElementUpdate = serde_json::from_value(json!({"id": "a", "label": ""})).unwrap();
    update_elements(&mut s, &[u]).unwrap();
    assert!(!elements(&s).iter().any(|e| e["containerId"] == "a"));
}

#[test]
fn delete_removes_labels_and_unbinds_arrows() {
    let mut s = scene::new_scene();
    add_elements(
        &mut s,
        &[
            input(json!({"type": "rectangle", "id": "a", "label": "A"})),
            input(json!({"type": "rectangle", "id": "b", "x": 300, "label": "B"})),
            input(json!({"type": "arrow", "id": "ab", "start": "a", "end": "b"})),
        ],
    )
    .unwrap();
    let removed = delete_elements(&mut s, &["a".into()]).unwrap();
    assert_eq!(removed.len(), 2, "shape and its label");
    let ab = el(&s, "ab");
    assert!(ab["startBinding"].is_null());
    assert_eq!(ab["endBinding"]["elementId"], "b");
    delete_elements(&mut s, &["ab".into()]).unwrap();
    assert!(
        el(&s, "b")["boundElements"]
            .as_array()
            .unwrap()
            .iter()
            .all(|x| x["type"] == "text")
    );
    assert!(delete_elements(&mut s, &["missing".into()]).is_err());
}

// ------------------------------------------------------------ merge

fn element(id: &str, version: i64, nonce: i64, index: &str) -> Value {
    json!({"id": id, "type": "rectangle", "version": version, "versionNonce": nonce, "index": index, "isDeleted": false, "x": version})
}

fn with(els: Vec<Value>) -> Value {
    let mut s = scene::new_scene();
    s["elements"] = Value::Array(els);
    s
}

fn ids(s: &Value) -> Vec<String> {
    elements(s)
        .iter()
        .filter(|e| !scene::is_deleted(e))
        .map(|e| e["id"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn merge_keeps_both_sides_edits() {
    let base = with(vec![element("a", 1, 5, "a0"), element("b", 1, 5, "a1")]);
    let local = with(vec![
        element("a", 2, 5, "a0"),
        element("b", 1, 5, "a1"),
        element("l", 1, 1, "a3"),
    ]);
    let disk = with(vec![
        element("a", 1, 5, "a0"),
        element("b", 3, 5, "a1"),
        element("d", 1, 1, "a2"),
    ]);
    let m = merge_scenes(Some(&base), &local, &disk);
    assert_eq!(
        ids(&m.disk),
        ["a", "b", "d", "l"],
        "sorted by fractional index"
    );
    assert_eq!(el(&m.disk, "a")["version"], 2, "local edit kept");
    assert_eq!(el(&m.disk, "b")["version"], 3, "disk edit kept");
    assert!(m.disk_changed_local);
}

#[test]
fn merge_tie_breaks_on_lower_nonce() {
    let local = with(vec![element("a", 2, 9, "a0")]);
    let disk = with(vec![element("a", 2, 3, "a0")]);
    let m = merge_scenes(None, &local, &disk);
    assert_eq!(el(&m.disk, "a")["versionNonce"], 3);
    let m2 = merge_scenes(None, &disk, &local);
    assert_eq!(el(&m2.disk, "a")["versionNonce"], 3, "symmetric");
}

#[test]
fn merge_three_way_deletions() {
    let base = with(vec![
        element("x", 1, 1, "a0"),
        element("y", 1, 1, "a1"),
        element("z", 1, 1, "a2"),
        element("w", 1, 1, "a3"),
    ]);
    // Local: deleted y, edited w. Disk: deleted x, deleted w, edited z... and z deleted locally.
    let local = with(vec![element("x", 1, 1, "a0"), element("w", 2, 1, "a3")]);
    let disk = with(vec![element("y", 1, 1, "a1"), element("z", 2, 1, "a2")]);
    let m = merge_scenes(Some(&base), &local, &disk);
    // x: deleted on disk, untouched locally -> gone (tombstone for the editor).
    // y: deleted locally, untouched on disk -> gone.
    // z: deleted locally but edited on disk -> kept (edit wins).
    // w: deleted on disk but edited locally -> kept.
    assert_eq!(ids(&m.disk), ["z", "w"]);
    let x = el(&m.client, "x");
    assert_eq!(x["isDeleted"], true);
    assert!(
        x["version"].as_i64().unwrap() > 1,
        "tombstone outranks the editor's copy"
    );
    assert!(!elements(&m.disk).iter().any(|e| e["id"] == "x"));
}

#[test]
fn merge_without_base_is_a_union() {
    let local = with(vec![element("a", 1, 1, "a0")]);
    let disk = with(vec![element("b", 1, 1, "a1")]);
    let m = merge_scenes(None, &local, &disk);
    assert_eq!(ids(&m.disk), ["a", "b"]);
}

#[test]
fn merge_unions_files() {
    let mut local = with(vec![]);
    local["files"] = json!({"f1": {"id": "f1", "mimeType": "image/png", "dataURL": "data:"}});
    let mut disk = with(vec![]);
    disk["files"] = json!({"f2": {"id": "f2", "mimeType": "image/png", "dataURL": "data:"}});
    let m = merge_scenes(None, &local, &disk);
    assert_eq!(m.client["files"].as_object().unwrap().len(), 2);
}

// ------------------------------------------------------------ sync

#[test]
fn save_fast_path_and_merge_path() {
    let t = Tmp::new("sync");
    let w = ws(&t);
    let p = w.create_drawing("doc", None).unwrap();
    let base = w.read_bytes(&p).unwrap();

    // Editor adds an element and saves: fast path, plain write.
    let mut local = w.read_scene(&p).unwrap();
    add_elements(
        &mut local,
        &[input(json!({"id": "mine", "type": "rectangle"}))],
    )
    .unwrap();
    let out = sync::save(&w, &p, &local, Some(&base)).unwrap();
    assert!(out.written && out.merged.is_none());
    let base = out.base;
    assert!(
        sync::is_unchanged(&w, &p, &base).unwrap(),
        "own write is recognised"
    );

    // Saving the same scene again writes nothing.
    let out = sync::save(&w, &p, &local, Some(&base)).unwrap();
    assert!(!out.written);

    // An agent adds an element on disk meanwhile...
    w.update_scene(&p, |s| {
        add_elements(s, &[input(json!({"id": "agent", "type": "ellipse"}))]).map(|_| ())
    })
    .unwrap();
    // ...while the editor edits its own element.
    let u: ElementUpdate = serde_json::from_value(json!({"id": "mine", "x": 50})).unwrap();
    update_elements(&mut local, &[u]).unwrap();
    let out = sync::save(&w, &p, &local, Some(&base)).unwrap();
    assert!(out.written);
    let merged = out.merged.expect("editor gets the agent's element");
    assert_eq!(ids(&merged), ["mine", "agent"]);
    let on_disk = w.read_scene(&p).unwrap();
    assert_eq!(ids(&on_disk), ["mine", "agent"]);
    assert_eq!(el(&on_disk, "mine")["x"], 50.0);
}

#[test]
fn sync_pulls_external_changes_without_writing() {
    let t = Tmp::new("pull");
    let w = ws(&t);
    let p = w.create_drawing("doc", None).unwrap();
    let base = w.read_bytes(&p).unwrap();
    let local = w.read_scene(&p).unwrap();
    assert!(matches!(
        sync::sync(&w, &p, &local, Some(&base)).unwrap(),
        SyncOutcome::Unchanged
    ));

    w.update_scene(&p, |s| {
        add_elements(s, &[input(json!({"id": "agent", "type": "diamond"}))]).map(|_| ())
    })
    .unwrap();
    let before = w.read_bytes(&p).unwrap();
    match sync::sync(&w, &p, &local, Some(&base)).unwrap() {
        SyncOutcome::Changed { base, merged } => {
            assert_eq!(base, before);
            assert_eq!(ids(&merged), ["agent"]);
        }
        SyncOutcome::Unchanged => panic!("expected a change"),
    }
    assert_eq!(w.read_bytes(&p).unwrap(), before, "sync never writes");
}

#[test]
fn files_round_trip_unknown_fields() {
    let t = Tmp::new("compat");
    let w = ws(&t);
    // A file as excalidraw.com writes it, with a field we don't know.
    let original = json!({
        "type": "excalidraw", "version": 2, "source": "https://excalidraw.com",
        "elements": [{"id": "e1", "type": "rectangle", "x": 1, "y": 2, "width": 3, "height": 4,
            "version": 7, "versionNonce": 1, "isDeleted": false, "index": "a0", "futureField": {"keep": true}}],
        "appState": {"gridSize": 20, "viewBackgroundColor": "#ffffff"},
        "files": {}
    });
    fs::write(
        w.root().join("ext.excalidraw"),
        serde_json::to_vec(&original).unwrap(),
    )
    .unwrap();
    w.update_scene("ext.excalidraw", |s| {
        add_elements(s, &[input(json!({"type": "text", "text": "hi"}))]).map(|_| ())
    })
    .unwrap();
    let back = w.read_scene("ext.excalidraw").unwrap();
    assert_eq!(el(&back, "e1")["futureField"]["keep"], true);
    assert_eq!(back["source"], "https://excalidraw.com");
    assert_eq!(elements(&back)[1]["index"], "a1");
}

// ------------------------------------------------- compatibility & portability

const FIXTURE: &str = include_str!("fixtures/excalidraw-com.excalidraw");

#[test]
fn excalidraw_com_file_round_trips_unchanged() {
    let t = Tmp::new("fixture");
    let w = ws(&t);
    fs::write(w.root().join("ext.excalidraw"), FIXTURE).unwrap();
    let original: Value = serde_json::from_str(FIXTURE).unwrap();

    // Opening and saving without edits must not touch the file.
    let base = w.read_bytes("ext.excalidraw").unwrap();
    let scene = w.read_scene("ext.excalidraw").unwrap();
    let out = sync::save(&w, "ext.excalidraw", &scene, Some(&base)).unwrap();
    assert!(!out.written);
    assert_eq!(w.read_bytes("ext.excalidraw").unwrap(), FIXTURE.as_bytes());

    // An edit keeps every other element, field, binding, the image data and
    // the non-ASCII text exactly as they were.
    let mut edited = scene.clone();
    scene::elements_mut(&mut edited)[0]["x"] = json!(140);
    scene::bump(&mut scene::elements_mut(&mut edited)[0]);
    let out = sync::save(&w, "ext.excalidraw", &edited, Some(&base)).unwrap();
    assert!(out.written);
    let back = w.read_scene("ext.excalidraw").unwrap();
    assert_eq!(back["source"], "https://excalidraw.com");
    assert_eq!(back["files"], original["files"]);
    assert_eq!(back["appState"], original["appState"]);
    for id in ["text-1", "arrow-1", "image-1", "frame-1"] {
        let a = original["elements"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["id"] == id)
            .unwrap();
        assert_eq!(el(&back, id), a, "{id} changed");
    }
    assert_eq!(el(&back, "text-1")["text"], "Grüße 👋 API");
    assert_eq!(el(&back, "rect-1")["x"], 140);
    assert_eq!(el(&back, "rect-1")["frameId"], "frame-1");
}

#[test]
fn files_with_a_byte_order_mark_open() {
    let t = Tmp::new("bom");
    let w = ws(&t);
    let mut bytes = b"\xEF\xBB\xBF".to_vec();
    bytes.extend_from_slice(FIXTURE.as_bytes());
    fs::write(w.root().join("bom.excalidraw"), &bytes).unwrap();
    let scene = w.read_scene("bom.excalidraw").unwrap();
    assert_eq!(elements(&scene).len(), 5);
}

#[test]
fn non_excalidraw_json_is_rejected() {
    assert!(scene::parse(br#"{"type":"excalidrawlib","libraryItems":[]}"#).is_err());
    assert!(scene::parse(b"[1,2,3]").is_err());
    assert!(scene::parse(br#"{"elements":{}}"#).is_err());
    assert!(scene::parse(b"not json").is_err());
}

#[test]
fn new_names_must_be_portable() {
    use drawing_core::workspace::validate_portable_name as check;
    for ok in [
        "Plan",
        "Plan v2.excalidraw",
        "Grüße",
        "日本語",
        "a.b.c",
        ".hidden",
    ] {
        assert!(check(ok).is_ok(), "{ok:?} should be allowed");
    }
    for bad in [
        "",
        "..",
        "a:b",
        "a<b",
        "a>b",
        "a\"b",
        "a|b",
        "a?b",
        "a*b",
        "a\\b",
        "tab\there",
        "trailing.",
        "trailing ",
        "CON",
        "con.excalidraw",
        "Nul",
        "com1.txt",
        "LPT9",
    ] {
        assert!(check(bad).is_err(), "{bad:?} should be rejected");
    }

    let t = Tmp::new("portable");
    let w = ws(&t);
    assert!(matches!(
        w.create_drawing("Meeting 10:30", None),
        Err(Error::InvalidPath(_))
    ));
    assert!(matches!(w.create_folder("aux"), Err(Error::InvalidPath(_))));
    assert!(matches!(
        w.create_drawing("ok/also ok./x", None),
        Err(Error::InvalidPath(_))
    ));
    let p = w.create_drawing("fine", None).unwrap();
    assert!(matches!(
        w.move_entry(&p, "what?"),
        Err(Error::InvalidPath(_))
    ));
    // Case-only renames of an existing file are fine.
    assert_eq!(w.move_entry(&p, "Fine").unwrap(), "Fine.excalidraw");
}

#[cfg(unix)]
#[test]
fn existing_unportable_names_still_work() {
    // A file created by another tool on Linux keeps working.
    let t = Tmp::new("legacy-names");
    let w = ws(&t);
    fs::write(w.root().join("10:30 standup.excalidraw"), FIXTURE).unwrap();
    assert!(
        w.drawings()
            .unwrap()
            .contains(&"10:30 standup.excalidraw".to_string())
    );
    w.update_scene("10:30 standup.excalidraw", |_| Ok(()))
        .unwrap();
}

#[test]
fn workspace_paths_have_no_verbatim_prefix() {
    let t = Tmp::new("dunce");
    let w = ws(&t);
    let shown = w.root().display().to_string();
    assert!(!shown.starts_with(r"\\?\"), "{shown}");
    assert!(w.root().is_absolute());
}

#[test]
fn default_workspace_is_named_after_the_app() {
    let p = drawing_core::config::default_workspace().unwrap();
    assert!(p.is_absolute());
    assert_eq!(
        p.file_name().unwrap().to_string_lossy(),
        drawing_core::app_info::app_info().name
    );
}

#[test]
fn copy_dir_copies_files_and_skips_the_lock() {
    let t = Tmp::new("copy");
    let from = t.path().join("old");
    fs::create_dir_all(from.join("nested")).unwrap();
    fs::write(from.join("config.json"), "{}").unwrap();
    fs::write(from.join("nested/session.json"), "[]").unwrap();
    fs::write(from.join("write.lock"), "").unwrap();
    let to = t.path().join("new");
    drawing_core::config::copy_dir(&from, &to).unwrap();
    assert_eq!(fs::read_to_string(to.join("config.json")).unwrap(), "{}");
    assert_eq!(
        fs::read_to_string(to.join("nested/session.json")).unwrap(),
        "[]"
    );
    assert!(!to.join("write.lock").exists());
    assert!(
        from.join("config.json").exists(),
        "the source is left alone"
    );
}

#[test]
fn atomic_write_replaces_existing_content() {
    let t = Tmp::new("replace");
    let p = t.path().join("f.json");
    drawing_core::workspace::write_atomic(&p, b"one").unwrap();
    drawing_core::workspace::write_atomic(&p, b"two").unwrap();
    assert_eq!(fs::read(&p).unwrap(), b"two");
    let leftovers: Vec<_> = fs::read_dir(t.path())
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
        .collect();
    assert!(leftovers.is_empty());
}
