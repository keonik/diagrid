//! `.tldr` export (tldraw).
//!
//! Every table is a group: a rectangle for the body, one for the header with the table name, and
//! a text shape per column. Every relation is a chain of arrows following the routed path; the
//! first arrow is bound to the table it starts at and the last to the table it ends at, so moving
//! a table pulls its relations along.
//!
//! What tldraw cannot say is approximated, and the exact value stays in the shape's `meta`:
//! colours are the nearest of tldraw's 13, the arrow heads are tldraw's (`bar`, `dot`,
//! `inverted`), not crow's feet, and the text is tldraw's own font.
//!
//! The file declares the schema of tldraw 5.7.0; tldraw migrates files from older schemas on load.

use crate::parse::Card;
use crate::render::{Scene, FONT, HEAD_H, ROW_H};
use serde_json::{json, Value};

/// `createTLSchema().serialize()` of tldraw 5.7.0
const SCHEMA: &str = r#"{"schemaVersion":2,"sequences":{"com.tldraw.store":5,"com.tldraw.asset":1,"com.tldraw.camera":1,"com.tldraw.document":2,"com.tldraw.instance":26,"com.tldraw.instance_page_state":5,"com.tldraw.page":1,"com.tldraw.instance_presence":6,"com.tldraw.pointer":1,"com.tldraw.shape":4,"com.tldraw.user":1,"com.tldraw.asset.image":6,"com.tldraw.asset.video":5,"com.tldraw.asset.bookmark":2,"com.tldraw.shape.arrow":8,"com.tldraw.shape.bookmark":4,"com.tldraw.shape.draw":5,"com.tldraw.shape.embed":4,"com.tldraw.shape.frame":1,"com.tldraw.shape.geo":14,"com.tldraw.shape.group":0,"com.tldraw.shape.highlight":4,"com.tldraw.shape.image":7,"com.tldraw.shape.line":5,"com.tldraw.shape.note":15,"com.tldraw.shape.text":4,"com.tldraw.shape.video":6,"com.tldraw.binding.arrow":1}}"#;

pub(crate) const PAGE: &str = "page:page";
/// tldraw's size `s` is 18 px; text is scaled to the table's own font
const BASE_FONT: f32 = 18.0;
/// tldraw's line height for text, as a multiple of the font size
const LINE: f32 = 1.35;

fn rgb(c: &str) -> Option<[u8; 3]> {
    let c = c.trim();
    if let Some(h) = c.strip_prefix('#') {
        let v = |s: &str| u8::from_str_radix(s, 16).ok();
        return match h.len() {
            3 => Some([v(&h[0..1])? * 17, v(&h[1..2])? * 17, v(&h[2..3])? * 17]),
            6 => Some([v(&h[0..2])?, v(&h[2..4])?, v(&h[4..6])?]),
            _ => None,
        };
    }
    if let Some(inner) = c.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')')) {
        let n: Vec<u8> = inner.split(',').filter_map(|p| p.trim().parse().ok()).collect();
        return (n.len() == 3).then(|| [n[0], n[1], n[2]]);
    }
    Some(match c.to_lowercase().as_str() {
        "black" => [0, 0, 0],
        "white" => [255, 255, 255],
        "red" => [255, 0, 0],
        "green" => [0, 128, 0],
        "blue" => [0, 0, 255],
        "yellow" => [255, 255, 0],
        "orange" => [255, 165, 0],
        "purple" => [128, 0, 128],
        "pink" => [255, 192, 203],
        "gray" | "grey" => [128, 128, 128],
        _ => return None,
    })
}

/// the tldraw colour closest to `c`: by hue when it has one (a dark green stays green, not black),
/// by lightness when it is grey
pub(crate) fn nearest(c: &str) -> &'static str {
    let Some([r, g, b]) = rgb(c) else { return "black" };
    let (r, g, b) = (r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0);
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let l = (max + min) / 2.0;
    let d = max - min;
    let sat = if d == 0.0 { 0.0 } else { d / (1.0 - (2.0 * l - 1.0).abs()) };
    if sat < 0.18 {
        return if l < 0.3 { "black" } else if l < 0.8 { "grey" } else { "white" };
    }
    let hue = {
        let h = if max == r { ((g - b) / d).rem_euclid(6.0) } else if max == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        h * 60.0
    };
    let light = l > 0.68;
    match hue {
        h if !(15.0..345.0).contains(&h) => if light { "light-red" } else { "red" },
        h if h < 40.0 => "orange",
        h if h < 70.0 => "yellow",
        h if h < 165.0 => if light { "light-green" } else { "green" },
        h if h < 255.0 => if light || h < 200.0 { "light-blue" } else { "blue" },
        h if h < 290.0 => if light { "light-violet" } else { "violet" },
        _ => "light-violet",
    }
}

/// the n-th fractional index: `a0`..`az`, `b00`..`bzz`, `c000`..
fn index(n: usize) -> String {
    const D: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let digits = |mut v: usize, len: usize| {
        let mut s = vec![b'0'; len];
        for k in (0..len).rev() {
            s[k] = D[v % 62];
            v /= 62;
        }
        String::from_utf8(s).unwrap()
    };
    if n < 62 {
        format!("a{}", digits(n, 1))
    } else if n < 62 + 62 * 62 {
        format!("b{}", digits(n - 62, 2))
    } else {
        format!("c{}", digits(n - 62 - 62 * 62, 3))
    }
}

fn rich(text: &str) -> Value {
    let paragraphs: Vec<Value> = text
        .split('\n')
        .map(|l| if l.is_empty() { json!({"type": "paragraph"}) } else { json!({"type": "paragraph", "content": [{"type": "text", "text": l}]}) })
        .collect();
    json!({"type": "doc", "content": paragraphs})
}

fn head(c: Card) -> &'static str {
    // tldraw has no crow's feet: a bar for one, a dot for zero, an inverted triangle for many
    match c {
        Card::One => "bar",
        Card::ZeroOne => "dot",
        Card::OneMany | Card::ZeroMany => "inverted",
        Card::None => "none",
        Card::Arrow => "arrow",
    }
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

pub(crate) struct Ids {
    n: usize,
}

impl Ids {
    pub(crate) fn new() -> Ids {
        Ids { n: 0 }
    }

    pub(crate) fn next(&mut self) -> String {
        self.n += 1;
        index(self.n - 1)
    }
}

fn shape(id: &str, kind: &str, parent: &str, idx: String, x: f32, y: f32, props: Value, meta: Value) -> Value {
    let r = |v: f32| (v * 10.0).round() / 10.0;
    json!({"x": r(x), "y": r(y), "rotation": 0, "isLocked": false, "opacity": 1, "meta": meta, "id": id, "type": kind, "parentId": parent, "index": idx, "props": props, "typeName": "shape"})
}

#[allow(clippy::too_many_arguments)]
fn geo(id: &str, parent: &str, idx: String, x: f32, y: f32, w: f32, h: f32, label: &str, color: &str, fill: &str, meta: Value) -> Value {
    shape(
        id,
        "geo",
        parent,
        idx,
        x,
        y,
        json!({"w": (w * 10.0).round() / 10.0, "h": (h * 10.0).round() / 10.0, "geo": "rectangle", "dash": "solid", "growY": 0, "url": "", "scale": FONT / BASE_FONT, "flipX": false, "flipY": false,
               "labelColor": "black", "color": color, "fill": fill, "size": "s", "font": "sans", "align": "middle", "verticalAlign": "middle", "richText": rich(label)}),
        meta,
    )
}

#[allow(clippy::too_many_arguments)]
fn arrow(id: &str, idx: String, from: (f32, f32), to: (f32, f32), start: &str, end: &str, label: &str, color: &str, dashed: bool, meta: Value) -> Value {
    let r = |v: f32| (v * 10.0).round() / 10.0;
    shape(
        id,
        "arrow",
        PAGE,
        idx,
        from.0,
        from.1,
        json!({"kind": "arc", "labelColor": "black", "color": color, "fill": "none", "dash": if dashed { "dashed" } else { "solid" }, "size": "m", "arrowheadStart": start, "arrowheadEnd": end, "font": "sans",
               "start": {"x": 0, "y": 0}, "end": {"x": r(to.0 - from.0), "y": r(to.1 - from.1)}, "bend": 0, "richText": rich(label), "labelPosition": 0.5, "scale": 0.62, "elbowMidPoint": 0.5}),
        meta,
    )
}

pub fn write(s: &Scene) -> String {
    let t = s.theme;
    let mut ids = Ids { n: 0 };
    let mut records: Vec<Value> = vec![
        json!({"gridSize": 10, "name": "", "meta": {}, "id": "document:document", "typeName": "document"}),
        json!({"meta": {}, "id": PAGE, "name": "ERD", "index": "a1", "typeName": "page"}),
    ];
    let mut bindings: Vec<Value> = vec![];

    // relations first, so the tables are drawn over their ends
    for (k, (e, r)) in s.edges.iter().zip(&s.model.rels).enumerate() {
        let n = e.pts.len().saturating_sub(1).max(1);
        let color = nearest(&t.line);
        // the label goes on the longest segment
        let longest = (0..n)
            .max_by(|&i, &j| {
                let len = |q: usize| e.pts.get(q + 1).map_or(0.0, |b| (b.0 - e.pts[q].0).hypot(b.1 - e.pts[q].1));
                len(i).partial_cmp(&len(j)).unwrap()
            })
            .unwrap_or(0);
        for i in 0..n {
            let (a, b) = (e.pts[i], *e.pts.get(i + 1).unwrap_or(&e.pts[i]));
            let id = format!("shape:rel{k}s{i}");
            let (sh, eh) = (if i == 0 { head(r.ca) } else { "none" }, if i == n - 1 { head(r.cb) } else { "none" });
            let label = if i == longest { r.label.as_str() } else { "" };
            let meta = json!({"diagrid": {"role": "relation", "id": format!("r{k}"), "from": s.model.entities[r.a].name, "to": s.model.entities[r.b].name, "from_cardinality": cardinality(r.ca), "to_cardinality": cardinality(r.cb)}});
            records.push(arrow(&id, ids.next(), a, b, sh, eh, label, color, r.dashed, meta));
            for (terminal, table, p, on) in [("start", r.a, a, i == 0), ("end", r.b, b, i == n - 1)] {
                if !on {
                    continue;
                }
                let (x, y) = s.pos[table];
                let bx = &s.boxes[table];
                bindings.push(json!({"meta": {}, "id": format!("binding:rel{k}{terminal}"), "type": "arrow", "fromId": id, "toId": format!("shape:body{table}"),
                    "props": {"isPrecise": true, "isExact": false, "normalizedAnchor": {"x": ((p.0 - x) / bx.size.w).clamp(0.0, 1.0), "y": ((p.1 - y) / bx.size.h).clamp(0.0, 1.0)}, "terminal": terminal, "snap": "none"},
                    "typeName": "binding"}));
            }
        }
    }

    for (i, e) in s.model.entities.iter().enumerate() {
        let (b, (x, y)) = (&s.boxes[i], s.pos[i]);
        let tone = t.tone_for(i, e);
        let group = format!("shape:table{i}");
        let (stroke, head_color) = (nearest(&tone.stroke), nearest(&tone.stroke));
        records.push(shape(&group, "group", PAGE, ids.next(), x, y, json!({}), json!({"diagrid": {"role": "table", "entity": e.name}})));
        // children sit at the group's origin
        records.push(geo(&format!("shape:body{i}"), &group, ids.next(), 0.0, 0.0, b.size.w, b.size.h, "", stroke, "none", json!({"diagrid": {"role": "body", "entity": e.name, "rows": e.attrs.len(), "stroke": tone.stroke, "fill": tone.body}})));
        records.push(geo(&format!("shape:head{i}"), &group, ids.next(), 0.0, 0.0, b.size.w, HEAD_H, &e.name, head_color, "semi", json!({"diagrid": {"role": "header", "fill": tone.head}})));
        // a text shape per cell, so each row keeps its height whatever tldraw's line height is
        let cols = [("type", 0.0, b.col_type), ("name", b.col_type, b.col_name), ("mark", b.col_type + b.col_name, b.col_mark), ("comment", b.col_type + b.col_name + b.col_mark, b.col_comment)];
        let scale = FONT / BASE_FONT;
        for (k, a) in e.attrs.iter().enumerate() {
            for (name, cx, cw) in cols {
                let value = match name {
                    "type" => a.ty.as_str(),
                    "name" => a.name.as_str(),
                    "mark" => a.marks.as_str(),
                    _ => a.comment.as_str(),
                };
                if cw <= 0.0 || value.is_empty() {
                    continue;
                }
                let color = match name {
                    "mark" => nearest(&tone.mark),
                    "comment" => "grey",
                    _ => nearest(&tone.ink),
                };
                let top = HEAD_H + ROW_H * k as f32 + (ROW_H - BASE_FONT * LINE * scale) / 2.0;
                records.push(shape(
                    &format!("shape:c{i}_{k}_{name}"),
                    "text",
                    &group,
                    ids.next(),
                    cx + 8.0,
                    top,
                    json!({"color": color, "size": "s", "font": "sans", "textAlign": "start", "w": (cw * 10.0).round() / 10.0, "richText": rich(value), "scale": scale, "autoSize": true}),
                    json!({"diagrid": {"role": "cell", "row": k, "column": name}}),
                ));
            }
        }
    }
    records.extend(bindings);
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema");
    serde_json::to_string(&json!({"tldrawFileFormatVersion": 1, "schema": schema, "records": records})).expect("tldraw json")
}

/// the document and page records every file starts with
pub(crate) fn file_header() -> Vec<Value> {
    vec![
        json!({"gridSize": 10, "name": "", "meta": {}, "id": "document:document", "typeName": "document"}),
        json!({"meta": {}, "id": PAGE, "name": "Diagram", "index": "a1", "typeName": "page"}),
    ]
}

/// the finished file
pub(crate) fn file(records: Vec<Value>) -> String {
    let schema: Value = serde_json::from_str(SCHEMA).expect("schema");
    serde_json::to_string(&json!({"tldrawFileFormatVersion": 1, "schema": schema, "records": records})).expect("tldraw json")
}

/// a geometric shape with a label; `v_align` is `start` or `middle`
#[allow(clippy::too_many_arguments)]
pub(crate) fn geo_shape(id: &str, parent: &str, idx: String, x: f32, y: f32, w: f32, h: f32, geo_kind: &str, label: &str, color: &str, fill: &str, scale: f32, v_align: &str, meta: Value) -> Value {
    shape(
        id,
        "geo",
        parent,
        idx,
        x,
        y,
        json!({"w": (w * 10.0).round() / 10.0, "h": (h * 10.0).round() / 10.0, "geo": geo_kind, "dash": "solid", "growY": 0, "url": "", "scale": scale, "flipX": false, "flipY": false,
               "labelColor": "black", "color": color, "fill": fill, "size": "s", "font": "sans", "align": "middle", "verticalAlign": v_align, "richText": rich(label)}),
        meta,
    )
}

/// one arrow of a chain; `from`/`to` are page coordinates
#[allow(clippy::too_many_arguments)]
pub(crate) fn arrow_shape(id: &str, idx: String, from: (f32, f32), to: (f32, f32), start: &str, end: &str, label: &str, color: &str, dotted: bool, meta: Value) -> Value {
    arrow(id, idx, from, to, start, end, label, color, dotted, meta)
}
