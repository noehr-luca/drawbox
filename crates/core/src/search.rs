//! Quick search over drawing names, paths and the text inside drawings.
//! No index: files are scanned on each query (fine for a personal folder).

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::Result;
use crate::fuzzy;
use crate::workspace::Workspace;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    pub path: String,
    pub name: String,
    pub score: i64,
    /// What matched best: `name`, `path` or `text`.
    pub matched: MatchKind,
    /// For text matches, the matching line.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MatchKind {
    Name,
    Path,
    Text,
}

/// Only the fields search needs; everything else (notably embedded image
/// data in `files`) is skipped by serde without being materialized.
#[derive(Deserialize)]
struct TextOnly {
    #[serde(default)]
    elements: Vec<TextOnlyElement>,
}

#[derive(Deserialize)]
struct TextOnlyElement {
    #[serde(default)]
    text: Option<String>,
    /// The unwrapped text of labels (`text` holds the wrapped version).
    #[serde(default, rename = "originalText")]
    original_text: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default, rename = "isDeleted")]
    is_deleted: bool,
}

pub fn display_name(path: &str) -> String {
    let file = path.rsplit('/').next().unwrap_or(path);
    file.strip_suffix(".excalidraw").unwrap_or(file).to_string()
}

/// Texts found in a drawing file (text elements and frame names).
pub fn drawing_texts(bytes: &[u8]) -> Vec<String> {
    let Ok(doc) = serde_json::from_slice::<TextOnly>(bytes) else {
        return Vec::new();
    };
    doc.elements
        .into_iter()
        .filter(|e| !e.is_deleted)
        .flat_map(|e| [e.original_text.or(e.text), e.name])
        .flatten()
        .filter(|t| !t.trim().is_empty())
        .collect()
}

fn text_score(query: &str, texts: &[String]) -> Option<(i64, String)> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return None;
    }
    let tokens: Vec<&str> = q.split_whitespace().collect();
    let mut best: Option<(i64, String)> = None;
    for text in texts {
        for line in text.lines() {
            let l = line.to_lowercase();
            let s = if l.contains(&q) {
                // Whole query as a substring; earlier and whole-word is better.
                let pos = l.find(&q).unwrap_or(0) as i64;
                120 - pos.min(30) + if l == q { 30 } else { 0 }
            } else if tokens.len() > 1 && tokens.iter().all(|t| l.contains(t)) {
                80
            } else if line.chars().count() <= 120 {
                // Fuzzy only on short lines, and only if the match is tight.
                match fuzzy::score(&q, line) {
                    Some(s) if s >= (q.chars().count() as i64) * 18 => s / 2,
                    _ => continue,
                }
            } else {
                continue;
            };
            if best.as_ref().is_none_or(|(b, _)| s > *b) {
                best = Some((s, snippet(line)));
            }
        }
    }
    best
}

fn snippet(line: &str) -> String {
    let line = line.trim();
    if line.chars().count() > 80 {
        let s: String = line.chars().take(79).collect();
        format!("{s}…")
    } else {
        line.to_string()
    }
}

/// Score one drawing against the query.
pub fn score_drawing(query: &str, path: &str, texts: &[String]) -> Option<SearchHit> {
    let name = display_name(path);
    let mut best: Option<(i64, MatchKind, Option<String>)> = None;
    let mut consider = |s: i64, kind: MatchKind, snip: Option<String>| {
        if best.as_ref().is_none_or(|(b, _, _)| s > *b) {
            best = Some((s, kind, snip));
        }
    };
    if let Some(s) = fuzzy::score(query, &name) {
        consider(s * 2 + 40, MatchKind::Name, None);
    }
    if let Some(s) = fuzzy::score(query, path) {
        consider(s * 3 / 2, MatchKind::Path, None);
    }
    if let Some((s, snip)) = text_score(query, texts) {
        consider(s, MatchKind::Text, Some(snip));
    }
    best.map(|(score, matched, snippet)| SearchHit {
        path: path.to_string(),
        name,
        score,
        matched,
        snippet,
    })
}

/// Search the whole workspace. An empty query lists drawings by path.
pub fn search(ws: &Workspace, query: &str, limit: usize) -> Result<Vec<SearchHit>> {
    let paths = ws.drawings()?;
    let mut hits: Vec<SearchHit> = Vec::new();
    for path in paths {
        if query.trim().is_empty() {
            hits.push(SearchHit {
                name: display_name(&path),
                path,
                score: 0,
                matched: MatchKind::Name,
                snippet: None,
            });
            continue;
        }
        let texts = ws
            .read_bytes(&path)
            .map(|b| drawing_texts(&b))
            .unwrap_or_default();
        if let Some(hit) = score_drawing(query, &path, &texts) {
            hits.push(hit);
        }
    }
    hits.sort_by(|a, b| b.score.cmp(&a.score).then_with(|| a.path.cmp(&b.path)));
    hits.truncate(limit);
    Ok(hits)
}

/// Text of all live text elements (used by summaries).
pub fn element_text(e: &Value) -> Option<&str> {
    e.get("text").and_then(Value::as_str)
}
