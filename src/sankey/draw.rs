//! Sankey diagrams end to end: Mermaid text -> model -> d3-sankey layout -> SVG.
//!
//! Follows what Mermaid 13 draws: node rectangles in `nodeWidth` columns, labels beside them
//! (left-column labels to the right of their node, right-column labels to the left), links as
//! cubic bands stroked at half opacity, by default with a gradient from the source's colour to the
//! target's. Node colours come from the theme's categorical series.

use std::collections::HashMap;
use std::fmt::Write;

use serde_json::Value;

use super::layout::{self, Align};
use super::model::Document;
use super::util::{MAX_LEN, Tm, config_section, esc, js_num, length, n2, plain};
use super::{Limits, parse_with};
use crate::look::{Look, parse_color};
use crate::text::Metrics;

const FONT: f64 = 14.0;
/// the font's ascent and descent at 14 px (Arimo)
const ASCENT: f64 = 12.67;
const DESCENT: f64 = 2.97;
/// the height of one line of text
const LH: f64 = 16.1;
const LABEL_GAP: f64 = 6.0;
const VALUE_PADDING: f64 = 15.0;
const OUTLINE: f64 = 4.0;
const MARGIN: f64 = 10.0;

/// What [`render`] gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out or changes
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

#[derive(Clone, PartialEq)]
enum LinkColor {
    Gradient,
    Source,
    Target,
    One(String),
}

struct Config {
    width: f64,
    height: f64,
    node_width: f64,
    node_padding: f64,
    align: Align,
    show_values: bool,
    prefix: String,
    suffix: String,
    outlined: bool,
    link_color: LinkColor,
    node_colors: HashMap<String, String>,
}

fn read_config(src: &str, notes: &mut Vec<String>) -> Config {
    let mut c = Config {
        width: 600.0,
        height: 400.0,
        node_width: 10.0,
        node_padding: 12.0,
        align: Align::Justify,
        show_values: true,
        prefix: String::new(),
        suffix: String::new(),
        outlined: false,
        link_color: LinkColor::Gradient,
        node_colors: HashMap::new(),
    };
    let s = config_section(src, "sankey");
    if s.is_empty() {
        return c;
    }
    let mut len = |key: &str, into: &mut f64| {
        if let Some(v) = s.get(key) {
            match length(v, 0.0) {
                Some(n) if n <= MAX_LEN => *into = n,
                Some(_) => {
                    *into = MAX_LEN;
                    notes.push(format!("sankey.{key} is over {MAX_LEN}; drawn at {MAX_LEN}"));
                }
                None => notes.push(format!("sankey.{key} is {v}, not a number of 0 or more; using the default {into}")),
            }
        }
    };
    len("width", &mut c.width);
    len("height", &mut c.height);
    len("nodeWidth", &mut c.node_width);
    len("nodePadding", &mut c.node_padding);
    if let Some(v) = s.get("nodeAlignment") {
        match v.as_str() {
            Some("left") => c.align = Align::Left,
            Some("right") => c.align = Align::Right,
            Some("center") => c.align = Align::Center,
            Some("justify") => c.align = Align::Justify,
            _ => notes.push(format!("sankey.nodeAlignment is {v}, not one of left, right, center, justify; using justify")),
        }
    }
    match s.get("showValues") {
        Some(Value::Bool(b)) => c.show_values = *b,
        Some(v) => notes.push(format!("sankey.showValues is {v}, not true or false; using true")),
        None => {}
    }
    for (key, into) in [("prefix", &mut c.prefix), ("suffix", &mut c.suffix)] {
        match s.get(key) {
            Some(Value::String(t)) => *into = t.clone(),
            Some(v) => notes.push(format!("sankey.{key} is {v}, not a string; using none")),
            None => {}
        }
    }
    if let Some(v) = s.get("labelStyle") {
        match v.as_str() {
            Some("legacy") => c.outlined = false,
            Some("outlined") => c.outlined = true,
            _ => notes.push(format!("sankey.labelStyle is {v}, not legacy or outlined; using legacy")),
        }
    }
    if let Some(v) = s.get("linkColor") {
        match v.as_str() {
            Some("gradient") => c.link_color = LinkColor::Gradient,
            Some("source") => c.link_color = LinkColor::Source,
            Some("target") => c.link_color = LinkColor::Target,
            Some(t) => match parse_color(t) {
                Some(col) => c.link_color = LinkColor::One(col),
                None => notes.push(format!("sankey.linkColor {v} is not a colour; using the gradient")),
            },
            None => notes.push(format!("sankey.linkColor is {v}, not a colour; using the gradient")),
        }
    }
    match s.get("nodeColors") {
        Some(Value::Object(m)) => {
            for (id, v) in m {
                match v.as_str().and_then(parse_color) {
                    Some(col) => {
                        c.node_colors.insert(id.clone(), col);
                    }
                    None => notes.push(format!("sankey.nodeColors.{id} {v} is not a colour; the theme's colour is used")),
                }
            }
        }
        Some(v) => notes.push(format!("sankey.nodeColors is {v}, not an object of colours; using none")),
        None => {}
    }
    c
}

/// a node's label lines: the name as plain text, then ` prefix<value>suffix` on its last line
fn label_text(name: &str, markdown: bool, value: f64, c: &Config) -> String {
    let written = if markdown && name.len() >= 2 { &name[1..name.len() - 1] } else { name };
    let mut t = plain(written).into_owned();
    if c.show_values {
        // Math.round(value * 100) / 100: halves round up
        let r = (value * 100.0 + 0.5).floor() / 100.0;
        t.push(' ');
        t.push_str(&c.prefix);
        t.push_str(&js_num(r));
        t.push_str(&c.suffix);
    }
    t
}

struct Label {
    text: String,
    x: f64,
    y: f64,
    end: bool,
    width: f64,
    lines: usize,
}

pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, &Limits::NONE)?;
    let mut notes = Vec::new();
    let cfg = read_config(src, &mut notes);
    let t1 = crate::clock::Instant::now();
    let metrics = Metrics::new(include_bytes!("../../assets/Arimo.ttf"));
    let tm = Tm::new(&metrics, FONT as f32);
    let (svg, t2) = draw(&doc, &cfg, &look, &tm, t1);
    let ms = |a: crate::clock::Instant, b: crate::clock::Instant| b.duration_since(a).as_secs_f64() * 1000.0;
    Ok(Rendered { svg, notes, phases: (ms(t0, t1), ms(t1, t2.0), ms(t2.0, t2.1)) })
}

fn solve(doc: &Document, cfg: &Config) -> layout::Graph {
    let mut index: HashMap<&str, usize> = HashMap::with_capacity(doc.nodes.len());
    for (i, n) in doc.nodes.iter().enumerate() {
        index.insert(n.id.as_str(), i);
    }
    let edges: Vec<(usize, usize, f64)> = doc.links.iter().map(|l| (index[l.source.as_str()], index[l.target.as_str()], l.flow)).collect();
    let padding = cfg.node_padding + if cfg.show_values { VALUE_PADDING } else { 0.0 };
    layout::sankey(doc.nodes.len(), &edges, &layout::Options { node_width: cfg.node_width, node_padding: padding, align: cfg.align, width: cfg.width, height: cfg.height })
}

/// where the layout puts each node, `[x, y, width, height]`, and each link, `[y0, y1, width]`, in
/// model order (for the comparison with Mermaid's own drawing in `tests/layout_sankey.rs`)
#[doc(hidden)]
pub fn layout_boxes(src: &str) -> Result<(Vec<[f64; 4]>, Vec<[f64; 3]>), String> {
    let doc = parse_with(src, &Limits::NONE)?;
    let cfg = read_config(src, &mut Vec::new());
    let g = solve(&doc, &cfg);
    let nodes = g.nodes.iter().map(|n| [n.x0, n.y0, n.x1 - n.x0, n.y1 - n.y0]).collect();
    let links = g.links.iter().map(|l| [l.y0, l.y1, l.width.max(1.0)]).collect();
    Ok((nodes, links))
}

fn draw(doc: &Document, cfg: &Config, look: &Look, tm: &Tm, _t: crate::clock::Instant) -> (String, (crate::clock::Instant, crate::clock::Instant)) {
    let g = solve(doc, cfg);
    let t_layout = crate::clock::Instant::now();

    // the layer of the first node with the strictly largest value
    let mut top = 0.0;
    let mut central = 0;
    for n in &g.nodes {
        if n.value > top {
            top = n.value;
            central = n.layer;
        }
    }
    let dy = if cfg.show_values { 0.0 } else { 0.35 * FONT };
    let mut fills: Vec<String> = Vec::with_capacity(doc.nodes.len());
    let mut slot = 0;
    for n in &doc.nodes {
        match cfg.node_colors.get(&n.id) {
            Some(c) => fills.push(c.clone()),
            None => {
                fills.push(look.series(slot));
                slot += 1;
            }
        }
    }
    let mut labels: Vec<Label> = Vec::with_capacity(g.nodes.len());
    let (mut x0, mut y0, mut x1, mut y1) = (f64::INFINITY, f64::INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut grow = |a: f64, b: f64, c: f64, d: f64| {
        x0 = x0.min(a);
        y0 = y0.min(b);
        x1 = x1.max(c);
        y1 = y1.max(d);
    };
    let halo = if cfg.outlined { OUTLINE / 2.0 } else { 0.0 };
    for (i, n) in g.nodes.iter().enumerate() {
        let text = label_text(&doc.nodes[i].id, doc.nodes[i].markdown, n.value / g.scale, cfg);
        let end = if cfg.outlined { n.layer < central } else { n.x0 >= cfg.width / 2.0 };
        let x = if end { n.x0 - LABEL_GAP } else { n.x1 + LABEL_GAP };
        let y = (n.y0 + n.y1) / 2.0;
        let width = tm.wide(&text) as f64;
        let lines = text.split('\n').count();
        let (top, h) = if lines > 1 { (y - lines as f64 * LH / 2.0, lines as f64 * LH) } else { (y + dy - ASCENT, ASCENT + DESCENT) };
        let left = if end { x - width } else { x };
        grow(n.x0, n.y0, n.x1, n.y1);
        grow(left - halo, top - halo, left + width + halo, top + h + halo);
        labels.push(Label { text, x, y, end, width, lines });
    }
    for l in &g.links {
        let (s, t) = (&g.nodes[l.source], &g.nodes[l.target]);
        let sw = l.width.max(1.0);
        let top = l.y0.min(l.y1) - sw / 2.0;
        grow(s.x1.min(t.x0), top, s.x1.max(t.x0), l.y0.max(l.y1) + sw / 2.0);
    }
    if !x0.is_finite() {
        (x0, y0, x1, y1) = (0.0, 0.0, 0.0, 0.0);
    }
    let (vx, vy, vw, vh) = (x0 - MARGIN, y0 - MARGIN, x1 - x0 + 2.0 * MARGIN, y1 - y0 + 2.0 * MARGIN);

    let mut o = String::with_capacity(512 + g.nodes.len() * 260 + g.links.len() * 220);
    o.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"");
    for (k, v) in [vx, vy, vw, vh].into_iter().enumerate() {
        if k > 0 {
            o.push(' ');
        }
        n2(&mut o, v);
    }
    o.push_str("\" width=\"");
    n2(&mut o, vw);
    o.push_str("\" height=\"");
    n2(&mut o, vh);
    let _ = write!(o, "\" font-family=\"{}\" font-size=\"14\" role=\"img\" aria-roledescription=\"sankey\">", look.font);
    if let Some(t) = &doc.title {
        o.push_str("<title>");
        esc(t, &mut o);
        o.push_str("</title>");
    }
    // gradients, one per pair of nodes that a link joins
    let mut grad: HashMap<(usize, usize), usize> = HashMap::new();
    if cfg.link_color == LinkColor::Gradient {
        o.push_str("<defs>");
        for l in &g.links {
            let key = (l.source, l.target);
            if grad.contains_key(&key) {
                continue;
            }
            let id = grad.len();
            grad.insert(key, id);
            let _ = write!(o, "<linearGradient id=\"sk{id}\" gradientUnits=\"userSpaceOnUse\" x1=\"");
            n2(&mut o, g.nodes[l.source].x1);
            o.push_str("\" y1=\"0\" x2=\"");
            n2(&mut o, g.nodes[l.target].x0);
            let _ = write!(o, "\" y2=\"0\"><stop offset=\"0\" stop-color=\"{}\"/><stop offset=\"1\" stop-color=\"{}\"/></linearGradient>", fills[l.source], fills[l.target]);
        }
        o.push_str("</defs>");
    }
    let _ = write!(o, "<rect x=\"");
    n2(&mut o, vx);
    o.push_str("\" y=\"");
    n2(&mut o, vy);
    o.push_str("\" width=\"");
    n2(&mut o, vw);
    o.push_str("\" height=\"");
    n2(&mut o, vh);
    let _ = write!(o, "\" fill=\"{}\"/>", look.bg);

    // links under the nodes and the labels (Mermaid draws them over the labels; here the text
    // always stays readable). On a light canvas they multiply, as in Mermaid; on a dark one a
    // multiplied band would vanish, so they are drawn plainly.
    let _ = write!(o, "<g class=\"links\" fill=\"none\" stroke-opacity=\"{}\"{}>", if look.dark { "0.55" } else { "0.5" }, if look.dark { "" } else { " style=\"mix-blend-mode:multiply\"" });
    for l in &g.links {
        let (s, t) = (&g.nodes[l.source], &g.nodes[l.target]);
        let (xa, xb) = (s.x1, t.x0);
        let mx = (xa + xb) / 2.0;
        o.push_str("<path d=\"M");
        n2(&mut o, xa);
        o.push(',');
        n2(&mut o, l.y0);
        o.push('C');
        n2(&mut o, mx);
        o.push(',');
        n2(&mut o, l.y0);
        o.push(' ');
        n2(&mut o, mx);
        o.push(',');
        n2(&mut o, l.y1);
        o.push(' ');
        n2(&mut o, xb);
        o.push(',');
        n2(&mut o, l.y1);
        o.push_str("\" stroke=\"");
        match &cfg.link_color {
            LinkColor::Gradient => {
                let _ = write!(o, "url(#sk{})", grad[&(l.source, l.target)]);
            }
            LinkColor::Source => o.push_str(&fills[l.source]),
            LinkColor::Target => o.push_str(&fills[l.target]),
            LinkColor::One(c) => o.push_str(c),
        }
        o.push_str("\" stroke-width=\"");
        n2(&mut o, l.width.max(1.0));
        o.push_str("\"/>");
    }
    o.push_str("</g><g class=\"nodes\">");
    for (i, n) in g.nodes.iter().enumerate() {
        o.push_str("<rect x=\"");
        n2(&mut o, n.x0);
        o.push_str("\" y=\"");
        n2(&mut o, n.y0);
        o.push_str("\" width=\"");
        n2(&mut o, n.x1 - n.x0);
        o.push_str("\" height=\"");
        n2(&mut o, n.y1 - n.y0);
        let _ = write!(o, "\" fill=\"{}\"/>", fills[i]);
    }
    let _ = write!(o, "</g><g class=\"node-labels\" fill=\"{}\">", look.text);
    let label = |o: &mut String, l: &Label, extra: &str| {
        let anchor = if l.end { "end" } else { "start" };
        if l.lines <= 1 {
            o.push_str("<text x=\"");
            n2(o, l.x);
            o.push_str("\" y=\"");
            n2(o, l.y + dy);
            let _ = write!(o, "\" text-anchor=\"{anchor}\"{extra}>");
            esc(&l.text, o);
            o.push_str("</text>");
        } else {
            // a block of lines, centred on the node's middle, left-aligned inside its box
            let left = if l.end { l.x - l.width } else { l.x };
            let top = l.y - l.lines as f64 * LH / 2.0;
            for (k, line) in l.text.split('\n').enumerate() {
                o.push_str("<text x=\"");
                n2(o, left);
                o.push_str("\" y=\"");
                n2(o, top + k as f64 * LH + ASCENT + (LH - ASCENT - DESCENT) / 2.0);
                let _ = write!(o, "\" text-anchor=\"start\"{extra}>");
                esc(line, o);
                o.push_str("</text>");
            }
        }
    };
    if cfg.outlined {
        let extra = format!(" stroke=\"{}\" stroke-width=\"{OUTLINE}\" stroke-linejoin=\"round\"", look.bg);
        for l in &labels {
            label(&mut o, l, &extra);
        }
    }
    for l in &labels {
        label(&mut o, l, "");
    }
    o.push_str("</g></svg>");
    let t_svg = crate::clock::Instant::now();
    (o, (t_layout, t_svg))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_a_valid_svg() {
        let r = render("sankey-beta\nCoal,Electricity,12.5\nElectricity,Homes,10\nElectricity,Losses,2.5", "default", false).unwrap();
        assert!(r.svg.starts_with("<svg") && r.svg.ends_with("</svg>"));
        assert!(r.svg.contains("Coal 12.5"));
        assert!(!r.svg.contains("NaN"));
    }
}
