//! Compact, agent-oriented view of a drawing: one line of facts per
//! element, labels folded into their containers, no embedded image data.

use serde::Serialize;
use serde_json::Value;

use crate::scene::{self, id, is_deleted, num_field, str_field};

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DrawingSummary {
    pub path: String,
    pub background: Option<String>,
    pub element_count: usize,
    pub elements: Vec<ElementSummary>,
    /// Embedded files (images) by id; the data itself is left out.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub files: Vec<FileSummary>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ElementSummary {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    /// Text of a text element, or the label of a shape/arrow.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Id of the label's own text element (for shapes/arrows with labels).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub background_color: Option<String>,
    /// Arrows: connected element ids.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub group_ids: Vec<String>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FileSummary {
    pub id: String,
    pub mime_type: Option<String>,
}

fn round(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

pub fn summarize(path: &str, scene_v: &Value) -> DrawingSummary {
    let live: Vec<&Value> = scene::elements(scene_v)
        .iter()
        .filter(|e| !is_deleted(e))
        .collect();
    let by_id: std::collections::HashMap<&str, &Value> =
        live.iter().filter_map(|e| id(e).map(|i| (i, *e))).collect();
    let mut elements = Vec::new();
    for e in &live {
        let kind = str_field(e, "type").unwrap_or("unknown").to_string();
        // Labels are reported on their container.
        if kind == "text"
            && let Some(c) = e.get("containerId").and_then(Value::as_str)
            && by_id.contains_key(c)
        {
            continue;
        }
        let label = e
            .get("boundElements")
            .and_then(Value::as_array)
            .and_then(|b| b.iter().find(|x| str_field(x, "type") == Some("text")))
            .and_then(|b| str_field(b, "id"))
            .and_then(|tid| by_id.get(tid).map(|t| (tid, *t)));
        let text = if kind == "text" {
            str_field(e, "originalText")
                .or_else(|| str_field(e, "text"))
                .map(str::to_string)
        } else if kind == "frame" || kind == "magicframe" {
            str_field(e, "name").map(str::to_string)
        } else {
            label.and_then(|(_, t)| {
                str_field(t, "originalText")
                    .or_else(|| str_field(t, "text"))
                    .map(str::to_string)
            })
        };
        let binding = |k: &str| {
            e.get(k)
                .and_then(|b| b.get("elementId"))
                .and_then(Value::as_str)
                .map(str::to_string)
        };
        let is_linear = matches!(kind.as_str(), "arrow" | "line");
        let stroke = str_field(e, "strokeColor").filter(|c| *c != "#1e1e1e" && *c != "#000000");
        let bg = str_field(e, "backgroundColor").filter(|c| *c != "transparent");
        elements.push(ElementSummary {
            id: id(e).unwrap_or_default().to_string(),
            x: round(num_field(e, "x").unwrap_or(0.0)),
            y: round(num_field(e, "y").unwrap_or(0.0)),
            width: round(num_field(e, "width").unwrap_or(0.0)),
            height: round(num_field(e, "height").unwrap_or(0.0)),
            text,
            label_id: label.map(|(tid, _)| tid.to_string()),
            stroke_color: stroke.map(str::to_string),
            background_color: bg.map(str::to_string),
            start: binding("startBinding"),
            end: binding("endBinding"),
            points: is_linear
                .then(|| {
                    e.get("points").and_then(Value::as_array).map(|ps| {
                        ps.iter()
                            .filter_map(|p| {
                                let a = p.as_array()?;
                                Some([round(a.first()?.as_f64()?), round(a.get(1)?.as_f64()?)])
                            })
                            .collect()
                    })
                })
                .flatten(),
            file_id: str_field(e, "fileId").map(str::to_string),
            link: str_field(e, "link").map(str::to_string),
            group_ids: e
                .get("groupIds")
                .and_then(Value::as_array)
                .map(|g| {
                    g.iter()
                        .filter_map(|x| x.as_str().map(str::to_string))
                        .collect()
                })
                .unwrap_or_default(),
            kind,
        });
    }
    let files = scene::files(scene_v)
        .map(|f| {
            f.iter()
                .map(|(k, v)| FileSummary {
                    id: k.clone(),
                    mime_type: str_field(v, "mimeType").map(str::to_string),
                })
                .collect()
        })
        .unwrap_or_default();
    DrawingSummary {
        path: path.to_string(),
        background: scene_v
            .get("appState")
            .and_then(|a| str_field(a, "viewBackgroundColor"))
            .map(str::to_string),
        element_count: elements.len(),
        elements,
        files,
    }
}
