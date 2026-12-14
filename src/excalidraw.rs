//! `.excalidraw` export and import.
//!
//! Export: every table is a group (body rectangle, header rectangle, header text,
//! one text per column) and every relation an arrow bound to its two body
//! rectangles, so dragging a table in Excalidraw drags its arrows along.
//! Import: the body rectangle of each table carries `customData.erd` with the
//! entity name, so positions can be read back whatever else was edited. Only
//! x and y are used, as with the JSON layout.
use crate::parse::{Card, Model};
use crate::render::{Scene, FONT, HEAD_H, ROW_H};
use crate::text::Metrics;
use serde_json::{json, Map, Value};
use std::collections::HashMap;

const DEFAULT_INK: &str = "#1f2240";
const PAD: f32 = 10.0;
/// Excalidraw's "Helvetica" renders as Liberation Sans, which is Arimo-metric
const HELVETICA: u32 = 2;

fn seed(s: &str) -> u32 {
    let mut h: u32 = 2166136261;
    for b in s.bytes() {
        h = (h ^ b as u32).wrapping_mul(16777619);
    }
    h & 0x7fff_ffff
}

fn base(id: &str, kind: &str, x: f32, y: f32, w: f32, h: f32) -> Map<String, Value> {
    let r = |v: f32| (v * 10.0).round() / 10.0;
    let mut m = Map::new();
    for (k, v) in [
        ("id", json!(id)),
        ("type", json!(kind)),
        ("x", json!(r(x))),
        ("y", json!(r(y))),
        ("width", json!(r(w))),
        ("height", json!(r(h))),
        ("angle", json!(0)),
        ("strokeColor", json!(DEFAULT_INK)),
        ("backgroundColor", json!("transparent")),
        ("fillStyle", json!("solid")),
        ("strokeWidth", json!(1)),
        ("strokeStyle", json!("solid")),
        ("roughness", json!(0)),
        ("opacity", json!(100)),
        ("groupIds", json!([])),
        ("frameId", Value::Null),
        ("roundness", Value::Null),
        ("seed", json!(seed(id))),
        ("version", json!(1)),
        ("versionNonce", json!(seed(id) ^ 0x5bd1e995)),
        ("isDeleted", json!(false)),
        ("boundElements", Value::Null),
        ("updated", json!(1)),
        ("link", Value::Null),
        ("locked", json!(false)),
    ] {
        m.insert(k.into(), v);
    }
    m
}

#[allow(clippy::too_many_arguments)]
fn text(id: &str, x: f32, y: f32, w: f32, h: f32, body: &str, size: f32, align: &str, color: &str, container: Option<&str>) -> Map<String, Value> {
    let mut m = base(id, "text", x, y, w, h);
    m.insert("strokeColor".into(), json!(color));
    for (k, v) in [
        ("text", json!(body)),
        ("originalText", json!(body)),
        ("fontSize", json!(size)),
        ("fontFamily", json!(HELVETICA)),
        ("textAlign", json!(align)),
        ("verticalAlign", json!(if container.is_some() { "middle" } else { "top" })),
        ("containerId", json!(container)),
        ("autoResize", json!(true)),
        // one text line is exactly one table row tall
        ("lineHeight", json!(if container.is_some() { 1.25 } else { ROW_H / size })),
    ] {
        m.insert(k.into(), v);
    }
    m
}

fn arrowhead(c: Card) -> Value {
    // Excalidraw has no "zero or ..." heads: ZeroOne uses a hollow circle, ZeroMany
    // the plain fork. The exact cardinality stays in `customData.erd` on the arrow.
    json!(match c {
        Card::One => "crowfoot_one",
        Card::ZeroOne => "circle_outline",
        Card::OneMany => "crowfoot_one_or_many",
        Card::ZeroMany => "crowfoot_many",
        Card::None => return Value::Null,
        Card::Arrow => "arrow",
    })
}

fn cardinality(c: Card) -> &'static str {
    match c {
        Card::One => "one",
        Card::ZeroOne => "zero-or-one",
        Card::OneMany => "one-or-many",
        Card::ZeroMany => "zero-or-many",
        Card::None => "none",
        Card::Arrow => "arrow",
    }
}

pub fn write(s: &Scene, metrics: &Metrics) -> String {
    let t = s.theme;
    let mut els: Vec<Value> = vec![];
    let mut arrows: Vec<Map<String, Value>> = vec![];
    let mut labels: Vec<Map<String, Value>> = vec![];
    let mut bound: HashMap<usize, Vec<Value>> = HashMap::new();

    for (k, (e, r)) in s.edges.iter().zip(&s.model.rels).enumerate() {
        let id = format!("erd-rel-{k}");
        let p0 = e.pts[0];
        let (mut x1, mut y1, mut x0, mut y0) = (f32::NEG_INFINITY, f32::NEG_INFINITY, f32::INFINITY, f32::INFINITY);
        for p in &e.pts {
            x0 = x0.min(p.0);
            y0 = y0.min(p.1);
            x1 = x1.max(p.0);
            y1 = y1.max(p.1);
        }
        let mut a = base(&id, "arrow", p0.0, p0.1, x1 - x0, y1 - y0);
        let pts: Vec<Value> = e.pts.iter().map(|p| json!([((p.0 - p0.0) * 10.0).round() / 10.0, ((p.1 - p0.1) * 10.0).round() / 10.0])).collect();
        let last = pts.last().cloned().unwrap_or(json!([0, 0]));
        let (ba, bb) = (format!("erd-box-{}", r.a), format!("erd-box-{}", r.b));
        for (k2, v) in [
            ("points", Value::Array(pts)),
            ("lastCommittedPoint", last),
            ("startBinding", json!({"elementId": ba, "focus": 0, "gap": 1})),
            ("endBinding", json!({"elementId": bb, "focus": 0, "gap": 1})),
            ("startArrowhead", arrowhead(r.ca)),
            ("endArrowhead", arrowhead(r.cb)),
            ("elbowed", json!(false)),
            ("strokeWidth", json!(1.5)),
            ("strokeColor", json!(t.line)),
            ("strokeStyle", json!(if r.dashed { "dashed" } else { "solid" })),
            ("customData", json!({"erd": {"role": "relation", "id": format!("r{k}"), "from": s.model.entities[r.a].name, "to": s.model.entities[r.b].name, "from_cardinality": cardinality(r.ca), "to_cardinality": cardinality(r.cb)}})),
        ] {
            a.insert(k2.into(), v);
        }
        bound.entry(r.a).or_default().push(json!({"id": id, "type": "arrow"}));
        bound.entry(r.b).or_default().push(json!({"id": id, "type": "arrow"}));
        if !r.label.is_empty() {
            let tid = format!("erd-label-{k}");
            let (tw, th) = (metrics.width(&r.label, 12.0), 15.0);
            let mid = e.pts[e.pts.len() / 2];
            let t = text(&tid, mid.0 - tw / 2.0, mid.1 - th / 2.0, tw, th, &r.label, 12.0, "center", &t.ink, Some(&id));
            a.insert("boundElements".into(), json!([{"id": tid, "type": "text"}]));
            labels.push(t);
        }
        arrows.push(a);
    }

    // arrows go underneath the tables
    for a in arrows {
        els.push(Value::Object(a));
    }
    for (i, e) in s.model.entities.iter().enumerate() {
        let (b, (x, y)) = (&s.boxes[i], s.pos[i]);
        let tone = t.tone_for(i, e);
        let (stroke, head) = (tone.stroke.clone(), tone.head.clone());
        let group = json!([format!("erd-group-{i}")]);

        let mut body = base(&format!("erd-box-{i}"), "rectangle", x, y, b.size.w, b.size.h);
        body.insert("strokeColor".into(), json!(stroke));
        body.insert("backgroundColor".into(), json!(tone.body));
        body.insert("groupIds".into(), group.clone());
        body.insert("boundElements".into(), Value::Array(bound.remove(&i).unwrap_or_default()));
        body.insert("customData".into(), json!({"erd": {"role": "box", "entity": e.name, "rows": e.attrs.len()}}));
        els.push(Value::Object(body));

        let mut header = base(&format!("erd-head-{i}"), "rectangle", x, y, b.size.w, HEAD_H);
        header.insert("strokeColor".into(), json!(stroke));
        header.insert("backgroundColor".into(), json!(head));
        header.insert("groupIds".into(), group.clone());
        els.push(Value::Object(header));

        let tw = metrics.width(&e.name, FONT);
        let mut title = text(&format!("erd-title-{i}"), x + (b.size.w - tw) / 2.0, y + (HEAD_H - ROW_H) / 2.0, tw, ROW_H, &e.name, FONT, "center", &tone.ink, None);
        title.insert("groupIds".into(), group.clone());
        els.push(Value::Object(title));

        // one text per column keeps the columns aligned without a monospace font
        type Get = Box<dyn Fn(&crate::parse::Attr) -> String>;
        let cols: [(&str, f32, Get, &str); 4] = [
            ("type", x + PAD, Box::new(|a| a.ty.clone()), &tone.ink),
            ("name", x + b.col_type + PAD, Box::new(|a| a.name.clone()), &tone.ink),
            ("mark", x + b.col_type + b.col_name + PAD, Box::new(|a| a.marks.clone()), &tone.mark),
            ("comment", x + b.col_type + b.col_name + b.col_mark + PAD, Box::new(|a| a.comment.clone()), &tone.ink),
        ];
        for (label, cx, get, color) in cols {
            let lines: Vec<String> = e.attrs.iter().map(|a| get(a)).collect();
            if lines.iter().all(|l| l.is_empty()) {
                continue;
            }
            let w = lines.iter().map(|l| metrics.width(l, FONT)).fold(0.0, f32::max);
            let mut t = text(&format!("erd-{label}-{i}"), cx, y + HEAD_H, w, ROW_H * lines.len() as f32, &lines.join("\n"), FONT, "left", color, None);
            t.insert("groupIds".into(), group.clone());
            els.push(Value::Object(t));
        }
    }
    for l in labels {
        els.push(Value::Object(l));
    }
    serde_json::to_string_pretty(&json!({
        "type": "excalidraw",
        "version": 2,
        "source": "diagrid",
        "elements": els,
        "appState": {"viewBackgroundColor": t.bg, "gridSize": null},
        "files": {}
    }))
    .expect("excalidraw serialises")
}

/// positions of the tables in an `.excalidraw` file, by entity name
pub fn read(text: &str, model: &Model) -> Result<(HashMap<usize, (f32, f32)>, Vec<String>), String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("excalidraw JSON: {e}"))?;
    let elements = doc.get("elements").and_then(Value::as_array).ok_or("no `elements` array: is this an .excalidraw file?")?;
    let index: HashMap<&str, usize> = model.entities.iter().enumerate().map(|(i, e)| (e.name.as_str(), i)).collect();
    let (mut pinned, mut unknown) = (HashMap::new(), vec![]);
    let mut seen_any = false;
    for el in elements {
        let Some(erd) = el.pointer("/customData/erd") else { continue };
        if erd.get("role").and_then(Value::as_str) != Some("box") || el.get("isDeleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        seen_any = true;
        let (Some(name), Some(x), Some(y)) = (erd.get("entity").and_then(Value::as_str), el.get("x").and_then(Value::as_f64), el.get("y").and_then(Value::as_f64)) else {
            return Err("an erd box in the .excalidraw file has no entity, x or y".into());
        };
        match index.get(name) {
            Some(&i) => {
                pinned.insert(i, (x as f32, y as f32));
            }
            None => unknown.push(name.to_string()),
        }
    }
    if !seen_any {
        return Err("no tables found in that .excalidraw file (was it written by diagrid?)".into());
    }
    Ok((pinned, unknown))
}
