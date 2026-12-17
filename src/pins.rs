//! Node positions that a drawing is asked to keep: the `--layout` input for flowchart, class and
//! state diagrams, and the layout those diagrams write back.
//!
//! A position is a node's top-left corner in the layout's own coordinate space (the SVG's). Only
//! the id and the position are read; sizes and routes are always recomputed. Accepted, told apart
//! by their content (not by file name, so the browser can pass text):
//!
//! * eel layout JSON: `{"nodes":[{"id":"A","x":10,"y":20}]}` (`entities` works too, as in the ER layout);
//! * an eel SVG: its `<metadata id="eel-layout">` block, written when a layout was asked for, or,
//!   failing that, the box of the first shape of each `<g class="node" data-id="...">`;
//! * an `.excalidraw` scene, or an `.excalidraw.svg` with one embedded: a node moved in Excalidraw
//!   is found by `customData.eel.pin`, which records where the node was when eel wrote the file.
use serde_json::{json, Value};
use std::collections::HashMap;

/// node id -> top-left
pub type Pins = HashMap<String, (f32, f32)>;

const META_OPEN: &str = "<metadata id=\"eel-layout\"><![CDATA[";

fn r1(v: f32) -> f64 {
    (v as f64 * 10.0).round() / 10.0
}

/// the layout as JSON: `(id, top-left, size)` per node
pub fn layout_json(nodes: &[(String, (f32, f32), (f32, f32))]) -> String {
    let list: Vec<Value> = nodes.iter().map(|(id, p, s)| json!({"id": id, "x": r1(p.0), "y": r1(p.1), "w": r1(s.0), "h": r1(s.1)})).collect();
    serde_json::to_string(&json!({"format": "eel-layout", "version": 1, "units": "px", "origin": "top-left of each box; +x right, +y down; same coordinate space as the SVG viewBox", "nodes": list})).expect("layout json")
}

/// `svg` with the layout JSON in a `<metadata>` element right after the opening tag
pub fn embed(svg: &str, json: &str) -> String {
    let block = format!("{META_OPEN}{json}]]></metadata>");
    match svg.find("<svg").and_then(|i| svg[i..].find('>').map(|j| i + j + 1)) {
        Some(at) => format!("{}{block}{}", &svg[..at], &svg[at..]),
        None => format!("{svg}{block}"),
    }
}

/// the pins in `text` (see the module docs); also the ids it names more than once are an error
pub fn parse(text: &str) -> Result<Pins, String> {
    let t = text.trim_start();
    if t.starts_with('<') {
        if let Some(start) = t.find(META_OPEN) {
            let start = start + META_OPEN.len();
            let end = t[start..].find("]]>").ok_or("unterminated eel-layout metadata")? + start;
            return from_layout(&t[start..end]);
        }
        if let Ok(scene) = crate::excalidraw_svg::extract(t) {
            return from_excalidraw(&scene);
        }
        return from_svg_nodes(t);
    }
    let v: Value = serde_json::from_str(t).map_err(|e| format!("layout JSON: {e}"))?;
    if v.get("elements").is_some() {
        from_excalidraw(t)
    } else {
        from_layout(t)
    }
}

fn finite(x: Option<f64>, y: Option<f64>, id: &str) -> Result<(f32, f32), String> {
    match (x, y) {
        (Some(x), Some(y)) if x.is_finite() && y.is_finite() => Ok((x as f32, y as f32)),
        _ => Err(format!("node {id}: x and y must be finite numbers")),
    }
}

fn from_layout(json: &str) -> Result<Pins, String> {
    let v: Value = serde_json::from_str(json).map_err(|e| format!("layout JSON: {e}"))?;
    let list = v.get("nodes").or_else(|| v.get("entities")).and_then(Value::as_array).ok_or("layout JSON has no `nodes` array")?;
    let mut pins = Pins::new();
    for n in list {
        let id = n.get("id").and_then(Value::as_str).ok_or("a node in the layout has no `id`")?;
        pins.insert(id.to_string(), finite(n.get("x").and_then(Value::as_f64), n.get("y").and_then(Value::as_f64), id)?);
    }
    Ok(pins)
}

fn from_excalidraw(text: &str) -> Result<Pins, String> {
    let doc: Value = serde_json::from_str(text).map_err(|e| format!("excalidraw JSON: {e}"))?;
    let els = doc.get("elements").and_then(Value::as_array).ok_or("no `elements` array: is this an .excalidraw file?")?;
    let mut pins = Pins::new();
    let mut seen = false;
    for el in els {
        let Some(pin) = el.pointer("/customData/eel/pin") else { continue };
        if el.get("isDeleted").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        seen = true;
        let id = pin.get("id").and_then(Value::as_str).ok_or("an eel node in the .excalidraw file has no id")?;
        let g = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64);
        let (px, py) = finite(g(pin, "x"), g(pin, "y"), id)?;
        let at = pin.get("at").and_then(Value::as_array);
        let (ax, ay) = (at.and_then(|a| a.first()).and_then(Value::as_f64), at.and_then(|a| a.get(1)).and_then(Value::as_f64));
        let (ex, ey) = finite(g(el, "x"), g(el, "y"), id)?;
        let (ax, ay) = finite(ax, ay, id)?;
        pins.insert(id.to_string(), (px + ex - ax, py + ey - ay));
    }
    if !seen {
        return Err("no eel nodes found in that .excalidraw file (was it written by eel?)".into());
    }
    Ok(pins)
}

fn attr<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let s = tag.find(&key)? + key.len();
    Some(&tag[s..s + tag[s..].find('"')?])
}

fn num(tag: &str, name: &str) -> Option<f32> {
    attr(tag, name)?.parse().ok()
}

/// SVG without the metadata block: each node group's first shape is its box
fn from_svg_nodes(svg: &str) -> Result<Pins, String> {
    let mut pins = Pins::new();
    for g in svg.split("<g class=\"node\"").skip(1) {
        let Some(open_end) = g.find('>') else { continue };
        let Some(id) = attr(&g[..open_end + 1], "data-id") else { continue };
        let body = &g[open_end + 1..];
        let Some(shape_end) = body.find('>') else { continue };
        let shape = &body[..shape_end];
        let tag = shape.trim_start_matches('<');
        let pos = if tag.starts_with("rect") {
            num(shape, "x").zip(num(shape, "y"))
        } else if tag.starts_with("circle") {
            num(shape, "cx").zip(num(shape, "cy")).zip(num(shape, "r")).map(|((x, y), r)| (x - r, y - r))
        } else if tag.starts_with("ellipse") {
            num(shape, "cx").zip(num(shape, "cy")).zip(num(shape, "rx")).zip(num(shape, "ry")).map(|(((x, y), rx), ry)| (x - rx, y - ry))
        } else if tag.starts_with("polygon") {
            attr(shape, "points").and_then(|p| {
                let v: Vec<f32> = p.split([',', ' ']).filter(|s| !s.is_empty()).filter_map(|s| s.parse().ok()).collect();
                (v.len() >= 2).then(|| (v.iter().step_by(2).copied().fold(f32::INFINITY, f32::min), v.iter().skip(1).step_by(2).copied().fold(f32::INFINITY, f32::min)))
            })
        } else {
            None
        };
        if let Some(p) = pos {
            pins.insert(id.to_string(), p);
        }
    }
    if pins.is_empty() {
        return Err("no node positions in that SVG (was it written by eel?)".into());
    }
    Ok(pins)
}

/// the pins as `(node index, top-left)` for the layout, from `ids` (index -> node id, `None` for
/// a node that cannot be pinned), and the ids in `pins` that name no node
pub fn resolve(pins: &Pins, ids: &[Option<&str>]) -> (Vec<(usize, (f32, f32))>, Vec<String>) {
    let index: HashMap<&str, usize> = ids.iter().enumerate().filter_map(|(i, id)| id.map(|id| (id, i))).collect();
    let mut out: Vec<(usize, (f32, f32))> = vec![];
    let mut unknown: Vec<String> = vec![];
    for (id, p) in pins {
        match index.get(id.as_str()) {
            Some(&i) => out.push((i, *p)),
            None => unknown.push(id.clone()),
        }
    }
    out.sort_by_key(|p| p.0);
    unknown.sort();
    (out, unknown)
}

/// the one-line warning for ids the layout names that the diagram does not have
pub fn unknown_note(unknown: &[String]) -> Option<String> {
    (!unknown.is_empty()).then(|| format!("layout names nodes that are not in the diagram: {}", unknown.join(", ")))
}
