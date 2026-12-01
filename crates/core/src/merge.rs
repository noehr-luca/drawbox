//! Element-level merge of concurrent edits to one drawing.
//!
//! Same rule as Excalidraw's collaborative `reconcileElements`: per element
//! id, the higher `version` wins; on a tie the lower `versionNonce` wins.
//!
//! Files on disk do not keep deleted elements (excalidraw.com drops them
//! too), so a missing element is ambiguous: deleted on one side, or added
//! on the other? The last version both sides agreed on (`base`) settles
//! it, which makes this a three-way merge:
//!
//! | base | local | disk | result |
//! |------|-------|------|--------|
//! | -    | L     | -    | L (added locally) |
//! | -    | -     | D    | D (added on disk) |
//! | B    | L     | -    | deleted on disk, unless L was edited after B |
//! | B    | -     | D    | deleted locally, unless D was edited after B |
//! | *    | L     | D    | newer of L and D |
//!
//! Edits win over deletes, so nobody's work silently disappears.

use std::collections::{HashMap, HashSet};

use serde_json::{Value, json};

use crate::fractional_index;
use crate::scene::{self, id, is_deleted, version, version_nonce};

pub struct MergeOutput {
    /// Elements to hand to the editor, including tombstones
    /// (`isDeleted: true`, bumped version) for elements deleted on disk, so
    /// that Excalidraw's own reconcile removes them.
    pub client: Value,
    /// What to write to disk (live elements only).
    pub disk: Value,
    /// True if disk had changes the local side did not know about.
    pub disk_changed_local: bool,
}

/// True if `a` should win over `b` (both are versions of one element).
pub fn wins(a: &Value, b: &Value) -> bool {
    version(a) > version(b) || (version(a) == version(b) && version_nonce(a) < version_nonce(b))
}

fn by_id(els: &[Value]) -> HashMap<&str, &Value> {
    els.iter().filter_map(|e| id(e).map(|i| (i, e))).collect()
}

fn tombstone(e: &Value, base_version: i64) -> Value {
    let mut t = e.clone();
    let v = version(e).max(base_version) + 1;
    if let Some(o) = t.as_object_mut() {
        o.insert("isDeleted".into(), json!(true));
        o.insert("version".into(), json!(v));
        o.insert("versionNonce".into(), json!(scene::random_int()));
        o.insert("updated".into(), json!(scene::now_ms()));
    }
    t
}

/// Merge `local` (the editor's scene) and `disk` (the file as it is now),
/// given `base` (the file as the editor last loaded or saved it). App state
/// comes from `local`.
pub fn merge_scenes(base: Option<&Value>, local: &Value, disk: &Value) -> MergeOutput {
    let base_els = base.map(scene::elements).unwrap_or(&[]);
    let local_els = scene::elements(local);
    let disk_els = scene::elements(disk);
    let base_map = by_id(base_els);
    let local_map = by_id(local_els);
    let disk_map = by_id(disk_els);

    // Order: local order, with disk-only elements inserted after their
    // nearest preceding disk neighbour. Then sorted by fractional index when
    // every element has a valid one (that is Excalidraw's canonical order).
    let mut order: Vec<&str> = local_els.iter().filter_map(id).collect();
    let mut seen: HashSet<&str> = order.iter().copied().collect();
    let mut last_anchor: Option<&str> = None;
    for e in disk_els {
        let Some(i) = id(e) else { continue };
        if seen.insert(i) {
            let pos = last_anchor
                .and_then(|a| order.iter().position(|x| *x == a))
                .map(|p| p + 1)
                .unwrap_or(0);
            order.insert(pos.min(order.len()), i);
        }
        last_anchor = Some(i);
    }

    let mut out: Vec<Value> = Vec::with_capacity(order.len());
    let mut disk_changed_local = false;
    for i in order {
        let b = base_map.get(i).copied();
        let l = local_map.get(i).copied();
        let d = disk_map.get(i).copied();
        let chosen = match (l, d) {
            (Some(l), Some(d)) => {
                if wins(d, l) {
                    disk_changed_local = true;
                    d.clone()
                } else {
                    l.clone()
                }
            }
            (Some(l), None) => match b {
                // Was on disk before, gone now: deleted externally. Keep it
                // only if it was edited locally since.
                Some(b) if version(l) <= version(b) && !is_deleted(l) => {
                    disk_changed_local = true;
                    tombstone(l, version(b))
                }
                _ => l.clone(),
            },
            (None, Some(d)) => match b {
                // Was in base, gone locally: deleted locally. Keep it only if
                // it was edited on disk since.
                Some(b) if version(d) <= version(b) => continue,
                _ => {
                    disk_changed_local = true;
                    d.clone()
                }
            },
            (None, None) => continue,
        };
        out.push(chosen);
    }

    let all_indexed = out.iter().all(|e| {
        e.get("index")
            .and_then(Value::as_str)
            .is_some_and(fractional_index::is_valid)
    });
    if all_indexed {
        out.sort_by(|a, b| {
            let ia = a.get("index").and_then(Value::as_str).unwrap_or("");
            let ib = b.get("index").and_then(Value::as_str).unwrap_or("");
            ia.cmp(ib).then_with(|| id(a).cmp(&id(b)))
        });
    }

    // Files: union (an image added on either side must survive).
    let mut files = scene::files(disk).cloned().unwrap_or_default();
    if let Some(lf) = scene::files(local) {
        for (k, v) in lf {
            files.insert(k.clone(), v.clone());
        }
    }

    let mut client = local.clone();
    client["elements"] = Value::Array(out);
    client["files"] = Value::Object(files);
    let mut disk_out = client.clone();
    scene::prune_for_disk(&mut disk_out);
    MergeOutput {
        client,
        disk: disk_out,
        disk_changed_local,
    }
}
