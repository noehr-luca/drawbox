//! Turning simplified, agent-friendly element descriptions into complete
//! Excalidraw elements (the Rust counterpart of Excalidraw's
//! `convertToExcalidrawElements`): bound text labels, arrow bindings,
//! fractional indices, versions and seeds included, so the result renders
//! the same in the app and on excalidraw.com.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::error::{Error, Result};
use crate::fractional_index;
use crate::scene::{self, bump, id, is_deleted, num_field, str_field};

// Excalidraw 0.18 defaults.
const DEFAULT_STROKE: &str = "#1e1e1e";
const DEFAULT_FONT_SIZE: f64 = 20.0;
const DEFAULT_FONT_FAMILY: i64 = 5; // Excalifont
const BOUND_TEXT_PADDING: f64 = 5.0;
const ARROW_GAP: f64 = 8.0;
const DEFAULT_WIDTH: f64 = 160.0;
const DEFAULT_HEIGHT: f64 = 80.0;

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Rectangle,
    Ellipse,
    Diamond,
    Text,
    Arrow,
    Line,
}

impl Shape {
    fn as_str(self) -> &'static str {
        match self {
            Shape::Rectangle => "rectangle",
            Shape::Ellipse => "ellipse",
            Shape::Diamond => "diamond",
            Shape::Text => "text",
            Shape::Arrow => "arrow",
            Shape::Line => "line",
        }
    }
    fn is_linear(self) -> bool {
        matches!(self, Shape::Arrow | Shape::Line)
    }
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "kebab-case")]
pub enum FillStyle {
    Hachure,
    CrossHatch,
    Solid,
    Zigzag,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum StrokeStyle {
    Solid,
    Dashed,
    Dotted,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Arrowhead {
    None,
    Arrow,
    Bar,
    Dot,
    Circle,
    Triangle,
    Diamond,
}

impl Arrowhead {
    fn to_json(self) -> Value {
        match self {
            Arrowhead::None => Value::Null,
            Arrowhead::Arrow => json!("arrow"),
            Arrowhead::Bar => json!("bar"),
            Arrowhead::Dot => json!("dot"),
            Arrowhead::Circle => json!("circle"),
            Arrowhead::Triangle => json!("triangle"),
            Arrowhead::Diamond => json!("diamond"),
        }
    }
}

/// Style fields shared by new elements and updates.
#[derive(Debug, Clone, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct Style {
    /// Stroke (and text) colour, e.g. "#1e1e1e".
    #[serde(default)]
    pub stroke_color: Option<String>,
    /// Fill colour, e.g. "#a5d8ff", or "transparent".
    #[serde(default)]
    pub background_color: Option<String>,
    #[serde(default)]
    pub fill_style: Option<FillStyle>,
    /// 1 (thin), 2 (bold, default) or 4 (extra bold).
    #[serde(default)]
    pub stroke_width: Option<f64>,
    #[serde(default)]
    pub stroke_style: Option<StrokeStyle>,
    /// 0 (architect), 1 (artist, default) or 2 (cartoonist).
    #[serde(default)]
    pub roughness: Option<f64>,
    /// 0-100.
    #[serde(default)]
    pub opacity: Option<f64>,
    /// Font size for text and labels (default 20).
    #[serde(default)]
    pub font_size: Option<f64>,
}

/// A new element in simplified form.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ElementInput {
    /// Optional id, so arrows in the same call can connect to this element.
    /// Generated when omitted.
    #[serde(default)]
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub kind: Shape,
    /// Top-left corner. For arrows/lines: the first point (ignored when the
    /// arrow is connected with `start`).
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    /// Shapes default to 160x80 (wider for long labels).
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    /// Text shown centred inside a shape or on an arrow. For `text`
    /// elements, the text itself.
    #[serde(default)]
    pub label: Option<String>,
    /// Same as `label`; convenient for `text` elements.
    #[serde(default)]
    pub text: Option<String>,
    /// Arrows only: id of the element the arrow starts at.
    #[serde(default)]
    pub start: Option<String>,
    /// Arrows only: id of the element the arrow points to.
    #[serde(default)]
    pub end: Option<String>,
    /// Arrows/lines without connections: points relative to (x, y),
    /// e.g. [[0,0],[200,0]].
    #[serde(default)]
    pub points: Option<Vec<[f64; 2]>>,
    /// Arrows only; default none.
    #[serde(default)]
    pub start_arrowhead: Option<Arrowhead>,
    /// Arrows only; default "arrow".
    #[serde(default)]
    pub end_arrowhead: Option<Arrowhead>,
    #[serde(flatten)]
    pub style: Style,
}

/// Changes to an existing element. Omitted fields stay as they are.
#[derive(Debug, Clone, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "camelCase")]
pub struct ElementUpdate {
    pub id: String,
    #[serde(default)]
    pub x: Option<f64>,
    #[serde(default)]
    pub y: Option<f64>,
    #[serde(default)]
    pub width: Option<f64>,
    #[serde(default)]
    pub height: Option<f64>,
    /// New label (shapes, arrows) or text (text elements). "" removes a label.
    #[serde(default)]
    pub label: Option<String>,
    /// Same as `label`.
    #[serde(default)]
    pub text: Option<String>,
    /// Arrows: reconnect the start to this element id ("" disconnects).
    #[serde(default)]
    pub start: Option<String>,
    /// Arrows: reconnect the end to this element id ("" disconnects).
    #[serde(default)]
    pub end: Option<String>,
    /// Unconnected arrows/lines: new points relative to (x, y).
    #[serde(default)]
    pub points: Option<Vec<[f64; 2]>>,
    #[serde(default)]
    pub start_arrowhead: Option<Arrowhead>,
    #[serde(default)]
    pub end_arrowhead: Option<Arrowhead>,
    #[serde(flatten)]
    pub style: Style,
}

// ------------------------------------------------------------ helpers

pub fn random_id() -> String {
    const ALPHABET: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_-";
    (0..21)
        .map(|_| ALPHABET[fastrand::usize(..ALPHABET.len())] as char)
        .collect()
}

fn line_height(font_family: i64) -> f64 {
    match font_family {
        2 | 7 | 9 => 1.15,
        3 => 1.2,
        6 => 1.35,
        _ => 1.25,
    }
}

fn char_width(c: char, font_size: f64) -> f64 {
    let em = if (c as u32) >= 0x1100 {
        1.0 // CJK, emoji and other wide glyphs
    } else if c.is_ascii_uppercase() {
        0.62
    } else {
        0.55
    };
    em * font_size
}

fn line_width(line: &str, font_size: f64) -> f64 {
    line.chars().map(|c| char_width(c, font_size)).sum()
}

/// Approximate text box. Excalidraw re-measures with real font metrics on
/// edit; centred labels stay centred whatever the exact width.
fn measure(text: &str, font_size: f64, font_family: i64) -> (f64, f64) {
    let lines: Vec<&str> = text.split('\n').collect();
    let w = lines
        .iter()
        .map(|l| line_width(l, font_size))
        .fold(0.0, f64::max);
    let h = lines.len() as f64 * font_size * line_height(font_family);
    (w.ceil(), h.ceil())
}

/// Greedy word wrap to `max_width`, breaking overlong words.
fn wrap(text: &str, max_width: f64, font_size: f64) -> String {
    if max_width <= 0.0 {
        return text.to_string();
    }
    let mut out: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ') {
            let candidate = if line.is_empty() {
                word.to_string()
            } else {
                format!("{line} {word}")
            };
            if line_width(&candidate, font_size) <= max_width {
                line = candidate;
                continue;
            }
            if !line.is_empty() {
                out.push(std::mem::take(&mut line));
            }
            // Break a word that is too long on its own.
            for c in word.chars() {
                if !line.is_empty() && line_width(&format!("{line}{c}"), font_size) > max_width {
                    out.push(std::mem::take(&mut line));
                }
                line.push(c);
            }
        }
        out.push(line);
    }
    out.join("\n")
}

fn bound_text_max_width(kind: &str, width: f64) -> f64 {
    match kind {
        "ellipse" => (width / 2.0 * std::f64::consts::SQRT_2).round() - BOUND_TEXT_PADDING * 2.0,
        "diamond" => (width / 2.0).round() - BOUND_TEXT_PADDING * 2.0,
        _ => width - BOUND_TEXT_PADDING * 2.0,
    }
}

/// Container size needed to fit text of the given size (Excalidraw's
/// `computeContainerDimensionForBoundText`).
fn container_dimension_for_text(dim: f64, kind: &str) -> f64 {
    let dim = dim.ceil();
    let padding = BOUND_TEXT_PADDING * 2.0;
    match kind {
        "ellipse" => ((dim + padding) / std::f64::consts::SQRT_2 * 2.0).round(),
        "diamond" => 2.0 * (dim + padding),
        _ => dim + padding,
    }
}

fn base_element(kind: &str, id: &str, x: f64, y: f64, w: f64, h: f64, style: &Style) -> Value {
    let roundness = match kind {
        "rectangle" => json!({ "type": 3 }),
        "diamond" | "arrow" | "line" => json!({ "type": 2 }),
        _ => Value::Null,
    };
    json!({
        "id": id,
        "type": kind,
        "x": x,
        "y": y,
        "width": w,
        "height": h,
        "angle": 0,
        "strokeColor": style.stroke_color.clone().unwrap_or_else(|| DEFAULT_STROKE.into()),
        "backgroundColor": style.background_color.clone().unwrap_or_else(|| "transparent".into()),
        "fillStyle": fill_style_str(style.fill_style.unwrap_or(FillStyle::Solid)),
        "strokeWidth": style.stroke_width.unwrap_or(2.0),
        "strokeStyle": stroke_style_str(style.stroke_style.unwrap_or(StrokeStyle::Solid)),
        "roughness": style.roughness.unwrap_or(1.0),
        "opacity": style.opacity.unwrap_or(100.0),
        "groupIds": [],
        "frameId": null,
        "index": null,
        "roundness": roundness,
        "seed": scene::random_int(),
        "version": 1,
        "versionNonce": scene::random_int(),
        "isDeleted": false,
        "boundElements": null,
        "updated": scene::now_ms(),
        "link": null,
        "locked": false
    })
}

fn fill_style_str(f: FillStyle) -> &'static str {
    match f {
        FillStyle::Hachure => "hachure",
        FillStyle::CrossHatch => "cross-hatch",
        FillStyle::Solid => "solid",
        FillStyle::Zigzag => "zigzag",
    }
}

fn stroke_style_str(s: StrokeStyle) -> &'static str {
    match s {
        StrokeStyle::Solid => "solid",
        StrokeStyle::Dashed => "dashed",
        StrokeStyle::Dotted => "dotted",
    }
}

fn new_text_element(
    id: &str,
    x: f64,
    y: f64,
    text: &str,
    container_id: Option<&str>,
    style: &Style,
) -> Value {
    let font_size = style.font_size.unwrap_or(DEFAULT_FONT_SIZE);
    let (w, h) = measure(text, font_size, DEFAULT_FONT_FAMILY);
    let text_style = Style {
        background_color: None,
        fill_style: None,
        ..style.clone()
    };
    let mut e = base_element("text", id, x, y, w, h, &text_style);
    let (align, valign) = if container_id.is_some() {
        ("center", "middle")
    } else {
        ("left", "top")
    };
    let o = e.as_object_mut().expect("object");
    o.insert("fontSize".into(), json!(font_size));
    o.insert("fontFamily".into(), json!(DEFAULT_FONT_FAMILY));
    o.insert("text".into(), json!(text));
    o.insert("textAlign".into(), json!(align));
    o.insert("verticalAlign".into(), json!(valign));
    o.insert("containerId".into(), json!(container_id));
    o.insert("originalText".into(), json!(text));
    o.insert("autoResize".into(), json!(true));
    o.insert("lineHeight".into(), json!(line_height(DEFAULT_FONT_FAMILY)));
    e
}

fn find(els: &[Value], id_: &str) -> Option<usize> {
    els.iter()
        .position(|e| id(e) == Some(id_) && !is_deleted(e))
}

fn set(e: &mut Value, key: &str, v: Value) {
    if let Some(o) = e.as_object_mut() {
        o.insert(key.into(), v);
    }
}

fn bound_elements(e: &Value) -> Vec<Value> {
    e.get("boundElements")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default()
}

fn add_bound(e: &mut Value, kind: &str, id_: &str) {
    let mut b = bound_elements(e);
    if !b.iter().any(|x| str_field(x, "id") == Some(id_)) {
        b.push(json!({ "type": kind, "id": id_ }));
    }
    set(e, "boundElements", Value::Array(b));
}

fn remove_bound(e: &mut Value, id_: &str) -> bool {
    let b = bound_elements(e);
    let before = b.len();
    let kept: Vec<Value> = b
        .into_iter()
        .filter(|x| str_field(x, "id") != Some(id_))
        .collect();
    let changed = kept.len() != before;
    set(e, "boundElements", Value::Array(kept));
    changed
}

fn bound_text_id(e: &Value) -> Option<String> {
    bound_elements(e)
        .iter()
        .find(|b| str_field(b, "type") == Some("text"))
        .and_then(|b| str_field(b, "id").map(str::to_string))
}

fn bbox(e: &Value) -> (f64, f64, f64, f64) {
    (
        num_field(e, "x").unwrap_or(0.0),
        num_field(e, "y").unwrap_or(0.0),
        num_field(e, "width").unwrap_or(0.0),
        num_field(e, "height").unwrap_or(0.0),
    )
}

fn is_linear_type(t: Option<&str>) -> bool {
    matches!(t, Some("arrow" | "line" | "freedraw"))
}

fn points_of(e: &Value) -> Vec<[f64; 2]> {
    e.get("points")
        .and_then(Value::as_array)
        .map(|ps| {
            ps.iter()
                .filter_map(|p| {
                    let a = p.as_array()?;
                    Some([a.first()?.as_f64()?, a.get(1)?.as_f64()?])
                })
                .collect()
        })
        .unwrap_or_default()
}

fn set_points(e: &mut Value, points: &[[f64; 2]]) {
    // Excalidraw expects the first point at (0, 0); normalize.
    let (ox, oy) = points.first().map(|p| (p[0], p[1])).unwrap_or((0.0, 0.0));
    let pts: Vec<[f64; 2]> = points.iter().map(|p| [p[0] - ox, p[1] - oy]).collect();
    let x = num_field(e, "x").unwrap_or(0.0) + ox;
    let y = num_field(e, "y").unwrap_or(0.0) + oy;
    let (minx, maxx) = pts
        .iter()
        .fold((0.0f64, 0.0f64), |(a, b), p| (a.min(p[0]), b.max(p[0])));
    let (miny, maxy) = pts
        .iter()
        .fold((0.0f64, 0.0f64), |(a, b), p| (a.min(p[1]), b.max(p[1])));
    set(e, "x", json!(x));
    set(e, "y", json!(y));
    set(e, "points", json!(pts));
    set(e, "width", json!(maxx - minx));
    set(e, "height", json!(maxy - miny));
}

/// Point on the outline of `e` along the ray from its centre towards `toward`.
fn outline_point(e: &Value, toward: (f64, f64)) -> (f64, f64) {
    let (x, y, w, h) = bbox(e);
    let (cx, cy) = (x + w / 2.0, y + h / 2.0);
    let (dx, dy) = (toward.0 - cx, toward.1 - cy);
    let (hw, hh) = ((w / 2.0).max(0.5), (h / 2.0).max(0.5));
    if dx.abs() < 1e-9 && dy.abs() < 1e-9 {
        return (cx, cy);
    }
    let t = match str_field(e, "type") {
        Some("ellipse") => 1.0 / ((dx / hw).powi(2) + (dy / hh).powi(2)).sqrt(),
        Some("diamond") => 1.0 / (dx.abs() / hw + dy.abs() / hh),
        _ => {
            let tx = if dx.abs() > 1e-9 {
                hw / dx.abs()
            } else {
                f64::INFINITY
            };
            let ty = if dy.abs() > 1e-9 {
                hh / dy.abs()
            } else {
                f64::INFINITY
            };
            tx.min(ty)
        }
    };
    (cx + dx * t, cy + dy * t)
}

fn center(e: &Value) -> (f64, f64) {
    let (x, y, w, h) = bbox(e);
    (x + w / 2.0, y + h / 2.0)
}

fn binding_target(e: &Value, which: &str) -> Option<String> {
    e.get(which)
        .and_then(|b| b.get("elementId"))
        .and_then(Value::as_str)
        .map(str::to_string)
}

/// Re-route a (bound) arrow as a straight line between the outlines of the
/// elements it connects, like Excalidraw does when a bound shape moves.
fn route_arrow(els: &mut [Value], arrow_idx: usize) {
    let arrow = &els[arrow_idx];
    let pts = points_of(arrow);
    let (ax, ay) = (
        num_field(arrow, "x").unwrap_or(0.0),
        num_field(arrow, "y").unwrap_or(0.0),
    );
    let first = pts
        .first()
        .map(|p| (ax + p[0], ay + p[1]))
        .unwrap_or((ax, ay));
    let last = pts
        .last()
        .map(|p| (ax + p[0], ay + p[1]))
        .unwrap_or((ax + 100.0, ay));
    let start = binding_target(arrow, "startBinding").and_then(|i| find(els, &i));
    let end = binding_target(arrow, "endBinding").and_then(|i| find(els, &i));
    if start.is_none() && end.is_none() {
        return;
    }
    let start_ref = start.map(|i| center(&els[i])).unwrap_or(first);
    let end_ref = end.map(|i| center(&els[i])).unwrap_or(last);
    let p0 = match start {
        Some(i) => offset(outline_point(&els[i], end_ref), end_ref, ARROW_GAP),
        None => first,
    };
    let p1 = match end {
        Some(i) => offset(outline_point(&els[i], start_ref), start_ref, ARROW_GAP),
        None => last,
    };
    let arrow = &mut els[arrow_idx];
    set(arrow, "x", json!(p0.0));
    set(arrow, "y", json!(p0.1));
    set_points(arrow, &[[0.0, 0.0], [p1.0 - p0.0, p1.1 - p0.1]]);
    for (which, target) in [("startBinding", start), ("endBinding", end)] {
        if target.is_some()
            && let Some(b) = arrow.get_mut(which).and_then(Value::as_object_mut)
        {
            b.insert("focus".into(), json!(0));
            b.insert("gap".into(), json!(ARROW_GAP));
        }
    }
}

/// Move point `p` by `gap` towards `toward`.
fn offset(p: (f64, f64), toward: (f64, f64), gap: f64) -> (f64, f64) {
    let (dx, dy) = (toward.0 - p.0, toward.1 - p.1);
    let len = (dx * dx + dy * dy).sqrt();
    if len < gap * 2.0 {
        return p;
    }
    (p.0 + dx / len * gap, p.1 + dy / len * gap)
}

/// Wrap and centre a container's bound text; grow the container if the text
/// does not fit (Excalidraw does the same).
fn layout_bound_text(els: &mut [Value], container_idx: usize) {
    let Some(text_id) = bound_text_id(&els[container_idx]) else {
        return;
    };
    let Some(text_idx) = find(els, &text_id) else {
        return;
    };
    let container = els[container_idx].clone();
    let kind = str_field(&container, "type")
        .unwrap_or("rectangle")
        .to_string();
    let text_el = &els[text_idx];
    let original = str_field(text_el, "originalText")
        .or_else(|| str_field(text_el, "text"))
        .unwrap_or("")
        .to_string();
    let font_size = num_field(text_el, "fontSize").unwrap_or(DEFAULT_FONT_SIZE);
    let family = text_el
        .get("fontFamily")
        .and_then(Value::as_i64)
        .unwrap_or(DEFAULT_FONT_FAMILY);

    let (cx, cy, wrapped) = if kind == "arrow" || kind == "line" {
        let pts = points_of(&container);
        let (x, y) = (
            num_field(&container, "x").unwrap_or(0.0),
            num_field(&container, "y").unwrap_or(0.0),
        );
        let mid = if pts.len() >= 2 && pts.len().is_multiple_of(2) {
            let a = pts[pts.len() / 2 - 1];
            let b = pts[pts.len() / 2];
            ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0)
        } else if let Some(p) = pts.get(pts.len() / 2) {
            (p[0], p[1])
        } else {
            (0.0, 0.0)
        };
        (x + mid.0, y + mid.1, wrap(&original, 220.0, font_size))
    } else {
        let (x, y, w, h) = bbox(&container);
        let wrapped = wrap(&original, bound_text_max_width(&kind, w), font_size);
        let (_, th) = measure(&wrapped, font_size, family);
        let needed = container_dimension_for_text(th, &kind);
        let h = if needed > h {
            set(&mut els[container_idx], "height", json!(needed));
            needed
        } else {
            h
        };
        (x + w / 2.0, y + h / 2.0, wrapped)
    };
    let (tw, th) = measure(&wrapped, font_size, family);
    let t = &mut els[text_idx];
    set(t, "text", json!(wrapped));
    set(t, "width", json!(tw));
    set(t, "height", json!(th));
    set(t, "x", json!(cx - tw / 2.0));
    set(t, "y", json!(cy - th / 2.0));
}

fn last_index(els: &[Value]) -> Option<String> {
    els.iter()
        .filter_map(|e| e.get("index").and_then(Value::as_str))
        .filter(|k| fractional_index::is_valid(k))
        .max()
        .map(str::to_string)
}

struct Indexer(Option<String>);

impl Indexer {
    fn next(&mut self) -> String {
        let k = fractional_index::key_after(self.0.as_deref());
        self.0 = Some(k.clone());
        k
    }
}

fn label_of(label: &Option<String>, text: &Option<String>) -> Option<String> {
    label.clone().or_else(|| text.clone())
}

fn check_bindable(els: &[Value], id_: &str) -> Result<usize> {
    let idx =
        find(els, id_).ok_or_else(|| Error::InvalidInput(format!("no element with id {id_:?}")))?;
    let t = str_field(&els[idx], "type");
    if is_linear_type(t) || t == Some("selection") {
        return Err(Error::InvalidInput(format!(
            "arrows can only connect to shapes, not to the {} {id_:?}",
            t.unwrap_or("element")
        )));
    }
    // An arrow pointing at a label really points at its container.
    if let Some(container) = els[idx].get("containerId").and_then(Value::as_str)
        && let Some(c) = find(els, container)
    {
        return Ok(c);
    }
    Ok(idx)
}

fn bind(els: &mut [Value], arrow_idx: usize, which: &str, target_idx: usize) {
    let arrow_id = id(&els[arrow_idx]).unwrap_or_default().to_string();
    let target_id = id(&els[target_idx]).unwrap_or_default().to_string();
    set(
        &mut els[arrow_idx],
        which,
        json!({ "elementId": target_id, "focus": 0, "gap": ARROW_GAP }),
    );
    add_bound(&mut els[target_idx], "arrow", &arrow_id);
}

fn unbind(els: &mut [Value], arrow_idx: usize, which: &str) {
    let arrow_id = id(&els[arrow_idx]).unwrap_or_default().to_string();
    let other = if which == "startBinding" {
        "endBinding"
    } else {
        "startBinding"
    };
    if let Some(target) = binding_target(&els[arrow_idx], which) {
        // Keep the back-reference if the other end binds to the same element.
        let still_bound =
            binding_target(&els[arrow_idx], other).as_deref() == Some(target.as_str());
        if !still_bound
            && let Some(t) = find(els, &target)
            && remove_bound(&mut els[t], &arrow_id)
        {
            bump(&mut els[t]);
        }
    }
    set(&mut els[arrow_idx], which, Value::Null);
}

/// Arrows whose start or end is bound to the element at `idx`.
fn arrows_bound_to(els: &[Value], target: &str) -> Vec<usize> {
    els.iter()
        .enumerate()
        .filter(|(_, e)| !is_deleted(e) && str_field(e, "type") == Some("arrow"))
        .filter(|(_, e)| {
            binding_target(e, "startBinding").as_deref() == Some(target)
                || binding_target(e, "endBinding").as_deref() == Some(target)
        })
        .map(|(i, _)| i)
        .collect()
}

fn attach_label(
    els: &mut Vec<Value>,
    container_idx: usize,
    label: &str,
    style: &Style,
    idx: &mut Indexer,
) {
    let container_id = id(&els[container_idx]).unwrap_or_default().to_string();
    let text_id = random_id();
    let text_style = Style {
        stroke_color: style
            .stroke_color
            .clone()
            .or_else(|| str_field(&els[container_idx], "strokeColor").map(str::to_string)),
        ..style.clone()
    };
    let mut t = new_text_element(&text_id, 0.0, 0.0, label, Some(&container_id), &text_style);
    set(&mut t, "index", json!(idx.next()));
    add_bound(&mut els[container_idx], "text", &text_id);
    els.push(t);
    layout_bound_text(els, container_idx);
}

// ------------------------------------------------------------ public API

/// Append new elements to a scene. Returns the ids of the created elements
/// (in input order; labels are not listed separately).
pub fn add_elements(scene_v: &mut Value, inputs: &[ElementInput]) -> Result<Vec<String>> {
    let els = scene::elements_mut(scene_v);
    let mut taken: HashSet<String> = els
        .iter()
        .filter_map(|e| id(e).map(str::to_string))
        .collect();
    let mut ids: Vec<String> = Vec::with_capacity(inputs.len());
    for input in inputs {
        let i = match &input.id {
            Some(i) if i.trim().is_empty() => return Err(Error::InvalidInput("empty id".into())),
            Some(i) => i.clone(),
            None => random_id(),
        };
        if !taken.insert(i.clone()) {
            return Err(Error::InvalidInput(format!("id {i:?} is already used")));
        }
        if !input.kind.is_linear() && (input.start.is_some() || input.end.is_some()) {
            return Err(Error::InvalidInput(format!(
                "{i}: only arrows take start/end"
            )));
        }
        if input.kind == Shape::Line && (input.start.is_some() || input.end.is_some()) {
            return Err(Error::InvalidInput(format!(
                "{i}: lines can't connect elements; use an arrow"
            )));
        }
        ids.push(i);
    }
    let mut work = els.clone();
    let mut indexer = Indexer(last_index(&work));

    // Shapes and text first, so arrows can refer to any of them.
    for (input, i) in inputs.iter().zip(&ids) {
        if input.kind.is_linear() {
            continue;
        }
        let x = input.x.unwrap_or(0.0);
        let y = input.y.unwrap_or(0.0);
        let label = label_of(&input.label, &input.text);
        if input.kind == Shape::Text {
            let text = label
                .ok_or_else(|| Error::InvalidInput(format!("{i}: text elements need `text`")))?;
            let mut t = new_text_element(i, x, y, &text, None, &input.style);
            set(&mut t, "index", json!(indexer.next()));
            work.push(t);
            continue;
        }
        let font_size = input.style.font_size.unwrap_or(DEFAULT_FONT_SIZE);
        let width = input.width.unwrap_or_else(|| {
            let longest = label
                .as_deref()
                .map(|l| {
                    l.lines()
                        .map(|ln| line_width(ln, font_size))
                        .fold(0.0, f64::max)
                })
                .unwrap_or(0.0);
            let pad = match input.kind {
                Shape::Diamond => 2.2,
                Shape::Ellipse => 1.5,
                _ => 1.0,
            };
            (longest * pad + 40.0).clamp(DEFAULT_WIDTH, 420.0).round()
        });
        let height = input.height.unwrap_or(DEFAULT_HEIGHT);
        let mut e = base_element(input.kind.as_str(), i, x, y, width, height, &input.style);
        set(&mut e, "index", json!(indexer.next()));
        work.push(e);
        if let Some(label) = label.filter(|l| !l.is_empty()) {
            let idx = work.len() - 1;
            attach_label(&mut work, idx, &label, &input.style, &mut indexer);
        }
    }

    for (input, i) in inputs.iter().zip(&ids) {
        if !input.kind.is_linear() {
            continue;
        }
        let x = input.x.unwrap_or(0.0);
        let y = input.y.unwrap_or(0.0);
        let mut e = base_element(input.kind.as_str(), i, x, y, 0.0, 0.0, &input.style);
        let points = input.points.clone().unwrap_or_else(|| {
            vec![
                [0.0, 0.0],
                [input.width.unwrap_or(100.0), input.height.unwrap_or(0.0)],
            ]
        });
        if points.len() < 2 {
            return Err(Error::InvalidInput(format!(
                "{i}: needs at least two points"
            )));
        }
        set_points(&mut e, &points);
        set(&mut e, "lastCommittedPoint", Value::Null);
        set(&mut e, "startBinding", Value::Null);
        set(&mut e, "endBinding", Value::Null);
        let (sa, ea) = if input.kind == Shape::Arrow {
            (
                input.start_arrowhead.unwrap_or(Arrowhead::None).to_json(),
                input.end_arrowhead.unwrap_or(Arrowhead::Arrow).to_json(),
            )
        } else {
            (Value::Null, Value::Null)
        };
        set(&mut e, "startArrowhead", sa);
        set(&mut e, "endArrowhead", ea);
        if input.kind == Shape::Arrow {
            set(&mut e, "elbowed", json!(false));
        }
        set(&mut e, "index", json!(indexer.next()));
        work.push(e);
        let idx = work.len() - 1;
        if let Some(s) = &input.start {
            let t = check_bindable(&work, s)?;
            bind(&mut work, idx, "startBinding", t);
        }
        if let Some(s) = &input.end {
            let t = check_bindable(&work, s)?;
            bind(&mut work, idx, "endBinding", t);
        }
        route_arrow(&mut work, idx);
        if let Some(label) = label_of(&input.label, &input.text).filter(|l| !l.is_empty()) {
            attach_label(&mut work, idx, &label, &input.style, &mut indexer);
        }
    }
    *els = work;
    Ok(ids)
}

fn apply_style(e: &mut Value, s: &Style) -> bool {
    let mut changed = false;
    let mut put = |k: &str, v: Option<Value>| {
        if let Some(v) = v {
            set(e, k, v);
            changed = true;
        }
    };
    put("strokeColor", s.stroke_color.clone().map(Value::from));
    put(
        "backgroundColor",
        s.background_color.clone().map(Value::from),
    );
    put("fillStyle", s.fill_style.map(|f| json!(fill_style_str(f))));
    put("strokeWidth", s.stroke_width.map(Value::from));
    put(
        "strokeStyle",
        s.stroke_style.map(|f| json!(stroke_style_str(f))),
    );
    put("roughness", s.roughness.map(Value::from));
    put("opacity", s.opacity.map(Value::from));
    changed
}

/// Apply changes to existing elements. Moving or resizing a shape re-centres
/// its label and re-routes connected arrows. Returns the updated ids.
pub fn update_elements(scene_v: &mut Value, updates: &[ElementUpdate]) -> Result<Vec<String>> {
    let els = scene::elements_mut(scene_v);
    let mut work = els.clone();
    let mut indexer = Indexer(last_index(&work));
    let mut relayout: Vec<String> = Vec::new();
    let mut reroute: Vec<String> = Vec::new();
    let mut touched: Vec<String> = Vec::new();

    for u in updates {
        let idx = find(&work, &u.id)
            .ok_or_else(|| Error::InvalidInput(format!("no element with id {:?}", u.id)))?;
        let kind = str_field(&work[idx], "type").unwrap_or("").to_string();
        let linear = is_linear_type(Some(&kind));
        let is_bound_text = kind == "text"
            && work[idx]
                .get("containerId")
                .and_then(Value::as_str)
                .is_some();

        let e = &mut work[idx];
        apply_style(e, &u.style);
        let mut geometry = false;
        for (k, v) in [("x", u.x), ("y", u.y)] {
            if let Some(v) = v {
                set(e, k, json!(v));
                geometry = true;
            }
        }
        if !linear {
            for (k, v) in [("width", u.width), ("height", u.height)] {
                if let Some(v) = v {
                    set(e, k, json!(v.max(1.0)));
                    geometry = true;
                }
            }
        }
        if linear && let Some(points) = &u.points {
            if points.len() < 2 {
                return Err(Error::InvalidInput(format!(
                    "{}: needs at least two points",
                    u.id
                )));
            }
            set_points(e, points);
            geometry = true;
        }
        if kind == "arrow" {
            if let Some(a) = u.start_arrowhead {
                set(e, "startArrowhead", a.to_json());
            }
            if let Some(a) = u.end_arrowhead {
                set(e, "endArrowhead", a.to_json());
            }
        }
        bump(e);

        if kind == "text" {
            if let Some(fs) = u.style.font_size {
                set(e, "fontSize", json!(fs));
            }
            if let Some(t) = label_of(&u.label, &u.text) {
                set(e, "text", json!(t));
                set(e, "originalText", json!(t));
            }
            if !is_bound_text {
                let t = str_field(e, "text").unwrap_or("").to_string();
                let fs = num_field(e, "fontSize").unwrap_or(DEFAULT_FONT_SIZE);
                let fam = e
                    .get("fontFamily")
                    .and_then(Value::as_i64)
                    .unwrap_or(DEFAULT_FONT_FAMILY);
                let (w, h) = measure(&t, fs, fam);
                set(e, "width", json!(w));
                set(e, "height", json!(h));
            }
            if let Some(c) = work[idx].get("containerId").and_then(Value::as_str) {
                relayout.push(c.to_string());
            }
        } else {
            // Label of a shape or arrow.
            if let Some(label) = label_of(&u.label, &u.text) {
                let existing = bound_text_id(&work[idx]).and_then(|t| find(&work, &t));
                match (existing, label.is_empty()) {
                    (Some(t), true) => {
                        let tid = id(&work[t]).unwrap_or_default().to_string();
                        work.remove(t);
                        let idx = find(&work, &u.id).expect("still there");
                        remove_bound(&mut work[idx], &tid);
                    }
                    (Some(t), false) => {
                        set(&mut work[t], "originalText", json!(label));
                        bump(&mut work[t]);
                        relayout.push(u.id.clone());
                    }
                    (None, false) => {
                        attach_label(&mut work, idx, &label, &u.style, &mut indexer);
                    }
                    (None, true) => {}
                }
            }
            if let Some(fs) = u.style.font_size
                && let Some(t) = bound_text_id(&work[find(&work, &u.id).expect("present")])
                    .and_then(|t| find(&work, &t))
            {
                set(&mut work[t], "fontSize", json!(fs));
                bump(&mut work[t]);
                relayout.push(u.id.clone());
            }
            if u.style.stroke_color.is_some()
                && let Some(t) = bound_text_id(&work[find(&work, &u.id).expect("present")])
                    .and_then(|t| find(&work, &t))
            {
                set(&mut work[t], "strokeColor", json!(u.style.stroke_color));
                bump(&mut work[t]);
            }
        }

        if kind == "arrow" {
            let idx = find(&work, &u.id).expect("present");
            for (which, target) in [("startBinding", &u.start), ("endBinding", &u.end)] {
                if let Some(target) = target {
                    unbind(&mut work, idx, which);
                    if !target.is_empty() {
                        let t = check_bindable(&work, target)?;
                        bind(&mut work, idx, which, t);
                    }
                    geometry = true;
                }
            }
        }
        if geometry {
            if linear {
                reroute.push(u.id.clone());
            } else {
                relayout.push(u.id.clone());
                reroute.extend(
                    arrows_bound_to(&work, &u.id)
                        .into_iter()
                        .filter_map(|i| id(&work[i]).map(str::to_string)),
                );
            }
        }
        touched.push(u.id.clone());
    }

    let mut done = HashSet::new();
    for c in relayout {
        if done.insert(c.clone())
            && let Some(i) = find(&work, &c)
        {
            layout_bound_text(&mut work, i);
            let t = bound_text_id(&work[i]).and_then(|t| find(&work, &t));
            if let Some(t) = t {
                bump(&mut work[t]);
            }
            reroute.extend(
                arrows_bound_to(&work, &c)
                    .into_iter()
                    .filter_map(|i| id(&work[i]).map(str::to_string)),
            );
        }
    }
    let mut routed = HashSet::new();
    for a in reroute {
        if routed.insert(a.clone())
            && let Some(i) = find(&work, &a)
        {
            route_arrow(&mut work, i);
            bump(&mut work[i]);
            layout_bound_text(&mut work, i);
        }
    }
    *els = work;
    Ok(touched)
}

/// Remove elements (and their labels). Arrows connected to removed shapes
/// stay but are disconnected. Returns every removed id.
pub fn delete_elements(scene_v: &mut Value, ids: &[String]) -> Result<Vec<String>> {
    let els = scene::elements_mut(scene_v);
    let mut remove: HashSet<String> = HashSet::new();
    for i in ids {
        let idx =
            find(els, i).ok_or_else(|| Error::InvalidInput(format!("no element with id {i:?}")))?;
        remove.insert(i.clone());
        if let Some(t) = bound_text_id(&els[idx]) {
            remove.insert(t);
        }
    }
    // Labels whose container goes too.
    for e in els.iter() {
        if let (Some(i), Some(c)) = (id(e), e.get("containerId").and_then(Value::as_str))
            && remove.contains(c)
        {
            remove.insert(i.to_string());
        }
    }
    let mut changed: HashMap<usize, bool> = HashMap::new();
    for (i, e) in els.iter_mut().enumerate() {
        if remove.contains(id(e).unwrap_or_default()) {
            continue;
        }
        let mut dirty = false;
        for which in ["startBinding", "endBinding"] {
            if binding_target(e, which).is_some_and(|t| remove.contains(&t)) {
                set(e, which, Value::Null);
                dirty = true;
            }
        }
        let b = bound_elements(e);
        let kept: Vec<Value> = b
            .iter()
            .filter(|x| !str_field(x, "id").is_some_and(|i| remove.contains(i)))
            .cloned()
            .collect();
        if kept.len() != b.len() {
            set(e, "boundElements", Value::Array(kept));
            dirty = true;
        }
        if let Some(c) = e.get("containerId").and_then(Value::as_str)
            && remove.contains(c)
        {
            set(e, "containerId", Value::Null);
            dirty = true;
        }
        if dirty {
            changed.insert(i, true);
        }
    }
    for i in changed.keys() {
        bump(&mut els[*i]);
    }
    els.retain(|e| !remove.contains(id(e).unwrap_or_default()));
    let mut removed: Vec<String> = remove.into_iter().collect();
    removed.sort();
    Ok(removed)
}
