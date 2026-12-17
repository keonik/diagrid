//! The layout as data: what `--json` writes, what the SVG embeds in
//! `<metadata id="erd-layout">`, and what `--layout` reads back.
//!
//! Only `entities[].id`, `x` and `y` are read back. Sizes come from the content
//! and routes are always recomputed from positions, so editing a position is
//! enough: nothing else has to be kept consistent by hand.
use crate::parse::{Card, Model};
use crate::render::Scene;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Serialize, Deserialize, Default)]
pub struct LayoutDoc {
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub units: String,
    #[serde(default)]
    pub origin: String,
    #[serde(default)]
    pub canvas: Canvas,
    pub entities: Vec<EntityPos>,
    #[serde(default)]
    pub relations: Vec<RelationOut>,
    /// each line by key (see `pins::edge_keys`) with its route and the bend points it was given;
    /// the bend points are what reads back
    #[serde(default)]
    pub edges: Vec<serde_json::Value>,
}

#[derive(Serialize, Deserialize, Default)]
pub struct Canvas {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

#[derive(Serialize, Deserialize)]
pub struct EntityPos {
    pub id: String,
    /// top-left corner
    pub x: f32,
    pub y: f32,
    #[serde(default)]
    pub w: f32,
    #[serde(default)]
    pub h: f32,
    #[serde(default)]
    pub rows: usize,
}

#[derive(Serialize, Deserialize, Default)]
pub struct RelationOut {
    pub id: String,
    pub from: String,
    pub to: String,
    pub label: String,
    pub from_cardinality: String,
    pub to_cardinality: String,
    pub dashed: bool,
    /// where the line is drawn, box border to box border; recomputed, never read back
    pub route: Vec<[f32; 2]>,
}

fn card(c: Card) -> &'static str {
    match c {
        Card::One => "one",
        Card::ZeroOne => "zero-or-one",
        Card::OneMany => "one-or-many",
        Card::ZeroMany => "zero-or-many",
        Card::None => "none",
        Card::Arrow => "arrow",
    }
}

fn r1(v: f32) -> f32 {
    (v * 10.0).round() / 10.0
}

pub fn doc(s: &Scene) -> LayoutDoc {
    doc_with(s, &[])
}

/// [`doc`] with the bend points of lines the user shaped (by relation, as `render::apply_vias` returns)
pub fn doc_with(s: &Scene, used: &[Option<(String, Vec<(f32, f32)>)>]) -> LayoutDoc {
    let ends: Vec<(String, String)> = s.model.rels.iter().map(|r| (s.model.entities[r.a].name.clone(), s.model.entities[r.b].name.clone())).collect();
    let keys = crate::pins::edge_keys(&ends);
    let pts = |v: &[(f32, f32)]| v.iter().map(|p| serde_json::json!([r1(p.0), r1(p.1)])).collect::<Vec<_>>();
    let lines: Vec<serde_json::Value> = keys
        .iter()
        .enumerate()
        .map(|(k, key)| {
            let via = used.get(k).and_then(|u| u.as_ref()).map(|(_, v)| pts(v)).unwrap_or_default();
            serde_json::json!({"id": key, "from": ends[k].0, "to": ends[k].1, "route": pts(&s.edges[k].pts), "via": via, "ortho": false})
        })
        .collect();
    let (x0, y0, x1, y1) = crate::render::bounds(s);
    LayoutDoc {
        format: "erd-layout".into(),
        version: 1,
        units: "px".into(),
        origin: "top-left of each box; +x right, +y down; same coordinate space as the SVG viewBox".into(),
        canvas: Canvas { x: r1(x0), y: r1(y0), w: r1(x1 - x0), h: r1(y1 - y0) },
        entities: s
            .model
            .entities
            .iter()
            .enumerate()
            .map(|(i, e)| EntityPos { id: e.name.clone(), x: r1(s.pos[i].0), y: r1(s.pos[i].1), w: r1(s.boxes[i].size.w), h: r1(s.boxes[i].size.h), rows: e.attrs.len() })
            .collect(),
        edges: lines,
        relations: s
            .model
            .rels
            .iter()
            .zip(s.edges)
            .enumerate()
            .map(|(k, (r, e))| RelationOut {
                id: format!("r{k}"),
                from: s.model.entities[r.a].name.clone(),
                to: s.model.entities[r.b].name.clone(),
                label: r.label.clone(),
                from_cardinality: card(r.ca).into(),
                to_cardinality: card(r.cb).into(),
                dashed: r.dashed,
                route: e.pts.iter().map(|p| [r1(p.0), r1(p.1)]).collect(),
            })
            .collect(),
    }
}

/// The bend points a layout gives lines (key -> points); anything unreadable gives none, as
/// [`read_text`] has already said what is wrong with the layout.
pub fn vias_text(text: &str) -> HashMap<String, Vec<(f32, f32)>> {
    let t = text.trim_start();
    let json = if t.starts_with('<') {
        const OPEN: &str = "<metadata id=\"erd-layout\"><![CDATA[";
        let Some(start) = t.find(OPEN).map(|s| s + OPEN.len()) else { return HashMap::new() };
        let Some(end) = t[start..].find("]]>") else { return HashMap::new() };
        &t[start..start + end]
    } else {
        t
    };
    let mut out = HashMap::new();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else { return out };
    for e in v.get("edges").and_then(|e| e.as_array()).into_iter().flatten() {
        let Some(key) = e.get("id").and_then(|k| k.as_str()) else { continue };
        let pts: Vec<(f32, f32)> = e.get("via").and_then(|v| v.as_array()).into_iter().flatten().filter_map(|p| Some((p.get(0)?.as_f64()? as f32, p.get(1)?.as_f64()? as f32))).collect();
        if !pts.is_empty() {
            out.insert(key.to_string(), pts);
        }
    }
    out
}

/// Reads a layout from a file: JSON, an `.svg` this tool wrote, or an `.excalidraw` (or
/// `.excalidraw.svg`) scene. Returns entity id -> top-left, and the ids it did not recognise.
pub fn read(path: &str, model: &Model) -> Result<(HashMap<usize, (f32, f32)>, Vec<String>), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    read_text(&text, model)
}

/// [`read`] for text already in hand; the kind is told from the content, not a file name
pub fn read_text(text: &str, model: &Model) -> Result<(HashMap<usize, (f32, f32)>, Vec<String>), String> {
    let t = text.trim_start();
    let json = if t.starts_with('<') {
        const OPEN: &str = "<metadata id=\"erd-layout\"><![CDATA[";
        match t.find(OPEN) {
            Some(start) => {
                let start = start + OPEN.len();
                let end = t[start..].find("]]>").ok_or("unterminated erd-layout metadata")? + start;
                t[start..end].to_string()
            }
            None => match crate::excalidraw_svg::extract(t) {
                Ok(scene) => return crate::excalidraw::read(&scene, model),
                Err(_) => return Err("no erd-layout metadata in that SVG (was it written by eel?)".into()),
            },
        }
    } else if t.contains("\"elements\"") && serde_json::from_str::<serde_json::Value>(t).is_ok_and(|v| v.get("elements").is_some()) {
        return crate::excalidraw::read(t, model);
    } else {
        text.to_string()
    };
    let doc: LayoutDoc = serde_json::from_str(&json).map_err(|e| format!("layout JSON: {e}"))?;
    let index: HashMap<&str, usize> = model.entities.iter().enumerate().map(|(i, e)| (e.name.as_str(), i)).collect();
    let (mut pinned, mut unknown) = (HashMap::new(), vec![]);
    for e in doc.entities {
        match index.get(e.id.as_str()) {
            Some(&i) if e.x.is_finite() && e.y.is_finite() => {
                pinned.insert(i, (e.x, e.y));
            }
            Some(_) => return Err(format!("entity {}: x and y must be finite numbers", e.id)),
            None => unknown.push(e.id),
        }
    }
    Ok((pinned, unknown))
}
