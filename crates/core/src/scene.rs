//! `.excalidraw` file contents as loosely typed JSON.
//!
//! Scenes stay `serde_json::Value`s so that fields this crate doesn't know
//! about survive a round trip (forward compatibility with excalidraw.com).

use serde_json::{Map, Value, json};

use crate::app_info::app_info;

/// A fresh, empty scene in the format excalidraw.com writes.
pub fn new_scene() -> Value {
    json!({
        "type": "excalidraw",
        "version": 2,
        "source": app_info().name,
        "elements": [],
        "appState": {
            "gridSize": 20,
            "gridStep": 5,
            "gridModeEnabled": false,
            "viewBackgroundColor": "#ffffff"
        },
        "files": {}
    })
}

/// Parse file bytes. Accepts any object with an `elements` array (or none),
/// with or without a UTF-8 byte order mark.
pub fn parse(bytes: &[u8]) -> Result<Value, String> {
    // Some Windows editors prepend a UTF-8 byte order mark; JSON forbids it.
    let bytes = bytes.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(bytes);
    let mut v: Value = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let obj = v.as_object_mut().ok_or("not a JSON object")?;
    if let Some(t) = obj.get("type").and_then(Value::as_str)
        && t != "excalidraw"
    {
        return Err(format!("unexpected type {t:?}"));
    }
    match obj.get("elements") {
        None | Some(Value::Null) => {
            obj.insert("elements".into(), json!([]));
        }
        Some(Value::Array(_)) => {}
        Some(_) => return Err("`elements` is not an array".into()),
    }
    if !obj.get("files").is_some_and(Value::is_object) {
        obj.insert("files".into(), json!({}));
    }
    if !obj.get("appState").is_some_and(Value::is_object) {
        obj.insert("appState".into(), json!({}));
    }
    Ok(v)
}

/// Serialize for disk: pretty JSON (like excalidraw.com), deleted elements
/// and files no live image references removed.
pub fn serialize(scene: &Value) -> Vec<u8> {
    let mut out = scene.clone();
    prune_for_disk(&mut out);
    let mut bytes = serde_json::to_vec_pretty(&out).expect("scene serializes");
    bytes.push(b'\n');
    bytes
}

pub fn prune_for_disk(scene: &mut Value) {
    if let Some(els) = scene.get_mut("elements").and_then(Value::as_array_mut) {
        els.retain(|e| !is_deleted(e));
    }
    let used: std::collections::HashSet<String> = elements(scene)
        .iter()
        .filter(|e| str_field(e, "type") == Some("image"))
        .filter_map(|e| str_field(e, "fileId").map(str::to_string))
        .collect();
    if let Some(files) = scene.get_mut("files").and_then(Value::as_object_mut) {
        files.retain(|id, _| used.contains(id));
    }
}

pub fn elements(scene: &Value) -> &[Value] {
    scene
        .get("elements")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[])
}

pub fn elements_mut(scene: &mut Value) -> &mut Vec<Value> {
    let obj = scene.as_object_mut().expect("scene is an object");
    obj.entry("elements")
        .or_insert_with(|| json!([]))
        .as_array_mut()
        .expect("elements is an array")
}

pub fn files(scene: &Value) -> Option<&Map<String, Value>> {
    scene.get("files").and_then(Value::as_object)
}

pub fn id(e: &Value) -> Option<&str> {
    str_field(e, "id")
}

pub fn str_field<'a>(e: &'a Value, key: &str) -> Option<&'a str> {
    e.get(key).and_then(Value::as_str)
}

pub fn num_field(e: &Value, key: &str) -> Option<f64> {
    e.get(key).and_then(Value::as_f64)
}

pub fn is_deleted(e: &Value) -> bool {
    e.get("isDeleted").and_then(Value::as_bool).unwrap_or(false)
}

pub fn version(e: &Value) -> i64 {
    e.get("version").and_then(Value::as_i64).unwrap_or(0)
}

pub fn version_nonce(e: &Value) -> i64 {
    e.get("versionNonce").and_then(Value::as_i64).unwrap_or(0)
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// Random 31-bit integer, like Excalidraw's `randomInteger()`.
pub fn random_int() -> i64 {
    fastrand::i64(1..=i32::MAX as i64)
}

/// Mark an element as changed: bump `version`, new `versionNonce`, update
/// the timestamp. Excalidraw uses these to reconcile concurrent edits.
pub fn bump(e: &mut Value) {
    let v = version(e) + 1;
    if let Some(o) = e.as_object_mut() {
        o.insert("version".into(), json!(v));
        o.insert("versionNonce".into(), json!(random_int()));
        o.insert("updated".into(), json!(now_ms()));
    }
}

/// Elements, files and app state equal: writing would change nothing that matters.
pub fn same_content(a: &Value, b: &Value) -> bool {
    let mut a = a.clone();
    let mut b = b.clone();
    prune_for_disk(&mut a);
    prune_for_disk(&mut b);
    a.get("elements") == b.get("elements")
        && a.get("files") == b.get("files")
        && a.get("appState") == b.get("appState")
}
