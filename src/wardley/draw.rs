//! Wardley maps end to end: text -> model -> Mermaid's layout -> SVG.
//!
//! A port of Mermaid 13's wardley layout and renderer (themselves v12's `wardleyRenderer.ts`
//! with the drawing taken out): the canvas and the projection of `[visibility, evolution]`,
//! the stages and grid, the pipelines (which move their parent), links with their flow heads,
//! trends, nodes (circle, strategy overlay, market dots, inertia bar, square for a pipeline
//! parent), annotations and their box, notes and the (de)accelerators. Every length is from
//! Mermaid's metrics table or the `wardley-beta` config; every colour is the theme's.

use std::collections::HashMap;
use std::fmt::Write;

use super::model::{Document, Label};
use super::{Limits, parse_with};
use crate::look::{Look, mix};
use crate::text::Metrics;

/// What [`render`] gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

const DEFAULT_STAGES: [&str; 4] = ["Genesis", "Custom Built", "Product", "Commodity"];
/// the height of one line and the distance from its top to its baseline, in font sizes (Arimo)
const LINE: f32 = 1.15;
const ASCENT: f32 = 0.905;
const BOLD: f32 = 1.05;

#[derive(Clone, Copy)]
struct Cfg {
    width: f64,
    height: f64,
    padding: f64,
    node_radius: f64,
    node_label_offset: f64,
    axis_font: f64,
    label_font: f64,
    show_grid: bool,
}

const DEFAULTS: Cfg = Cfg { width: 900.0, height: 600.0, padding: 48.0, node_radius: 6.0, node_label_offset: 8.0, axis_font: 12.0, label_font: 10.0, show_grid: false };

/// the `wardley-beta` section of the front matter's `config` and `init` directives, each key
/// checked as Mermaid checks it (a number at or above its minimum, else the default)
fn config(src: &str, size: Option<&super::model::Size>, notes: &mut Vec<String>) -> Cfg {
    let mut c = DEFAULTS;
    if src.contains("wardley-beta") && (src.contains("---") || src.contains("%%{")) {
        for v in crate::flowchart::configs(src) {
            let Some(sec) = v.get("wardley-beta").and_then(|s| s.as_object()) else { continue };
            let num = |k: &str, min: f64, cur: f64, notes: &mut Vec<String>| -> f64 {
                let Some(x) = sec.get(k) else { return cur };
                let n = x.as_f64().or_else(|| x.as_str().and_then(|s| s.trim().parse().ok()));
                match n {
                    Some(n) if n.is_finite() && n >= min => n,
                    _ => {
                        notes.push(format!("wardley-beta.{k} is not a number of {min} or more; using {cur}"));
                        cur
                    }
                }
            };
            c.width = num("width", 1.0, c.width, notes);
            c.height = num("height", 1.0, c.height, notes);
            c.padding = num("padding", 0.0, c.padding, notes);
            c.node_radius = num("nodeRadius", f64::MIN_POSITIVE, c.node_radius, notes);
            c.node_label_offset = num("nodeLabelOffset", 0.0, c.node_label_offset, notes);
            c.axis_font = num("axisFontSize", 0.0, c.axis_font, notes);
            c.label_font = num("labelFontSize", 0.0, c.label_font, notes);
            if let Some(b) = sec.get("showGrid") {
                c.show_grid = crate::shared::yaml::js_truthy(b);
            }
        }
    }
    if let Some(s) = size {
        if s.width >= 1.0 {
            c.width = s.width;
        }
        if s.height >= 1.0 {
            c.height = s.height;
        }
    }
    if c.padding * 2.0 >= c.width.min(c.height) {
        let d = if DEFAULTS.padding * 2.0 < c.width.min(c.height) { DEFAULTS.padding } else { 0.0 };
        notes.push(format!("the padding {} leaves no chart on a {} x {} canvas; using {d}", c.padding, c.width, c.height));
        c.padding = d;
    }
    c
}

#[derive(Clone, Copy, PartialEq)]
struct P {
    x: f64,
    y: f64,
}

/// the union of what is drawn
struct Bounds {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Bounds {
    fn pt(&mut self, p: P) {
        if p.x.is_finite() && p.y.is_finite() {
            self.x0 = self.x0.min(p.x);
            self.y0 = self.y0.min(p.y);
            self.x1 = self.x1.max(p.x);
            self.y1 = self.y1.max(p.y);
        }
    }
    fn disc(&mut self, c: P, r: f64) {
        self.pt(P { x: c.x - r, y: c.y - r });
        self.pt(P { x: c.x + r, y: c.y + r });
    }
    fn line(&mut self, a: P, b: P, w: f64) {
        self.disc(a, w / 2.0);
        self.disc(b, w / 2.0);
    }
    fn framed(&mut self, x: f64, y: f64, w: f64, h: f64, stroke: f64) {
        self.pt(P { x: x - stroke / 2.0, y: y - stroke / 2.0 });
        self.pt(P { x: x + w + stroke / 2.0, y: y + h + stroke / 2.0 });
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Anchor {
    Start,
    Middle,
}

#[derive(Clone, Copy, PartialEq)]
enum Base {
    Auto,
    Middle,
    Central,
}

struct Pen<'a> {
    m: &'a Metrics<'a>,
    b: Bounds,
    o: String,
    font_fill: String,
}

fn n(o: &mut String, v: f64) {
    if v.fract() == 0.0 && v.abs() < 1e12 {
        let _ = write!(o, "{}", v as i64);
    } else {
        let s = format!("{v:.2}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        o.push_str(if s == "-0" { "0" } else { s });
    }
}

fn esc(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if (c as u32) < 32 && c != '\n' => {}
            c => out.push(c),
        }
    }
}

struct TextSpec<'a> {
    text: &'a str,
    size: f64,
    bold: bool,
    at: P,
    anchor: Anchor,
    base: Base,
    rotate: f64,
    class: &'a str,
    fill: &'a str,
}

impl<'a> Pen<'a> {
    fn text(&mut self, t: TextSpec) {
        let lines: Vec<&str> = t.text.split('\n').collect();
        let width = lines.iter().map(|l| self.m.width(l, t.size as f32) as f64).fold(0.0, f64::max) * if t.bold { BOLD as f64 } else { 1.0 };
        let lh = t.size * LINE as f64;
        let height = lh * lines.len() as f64;
        let x = t.at.x - if t.anchor == Anchor::Middle { width / 2.0 } else { 0.0 };
        let y = if t.base == Base::Auto { t.at.y - t.size * ASCENT as f64 } else { t.at.y - lh / 2.0 };
        // the box's corners, turned about the anchor
        let (sin, cos) = (t.rotate.to_radians().sin(), t.rotate.to_radians().cos());
        for (cx, cy) in [(x, y), (x + width, y), (x + width, y + height), (x, y + height)] {
            let (dx, dy) = (cx - t.at.x, cy - t.at.y);
            self.b.pt(P { x: t.at.x + dx * cos - dy * sin, y: t.at.y + dx * sin + dy * cos });
        }
        let o = &mut self.o;
        o.push_str("<text");
        if !t.class.is_empty() {
            let _ = write!(o, " class=\"{}\"", t.class);
        }
        o.push_str(" x=\"");
        n(o, t.at.x);
        o.push_str("\" y=\"");
        n(o, t.at.y);
        let _ = write!(o, "\" font-size=\"{}\"", t.size);
        if t.bold {
            o.push_str(" font-weight=\"bold\"");
        }
        o.push_str(if t.anchor == Anchor::Middle { " text-anchor=\"middle\"" } else { " text-anchor=\"start\"" });
        match t.base {
            Base::Middle => o.push_str(" dominant-baseline=\"middle\""),
            Base::Central => o.push_str(" dominant-baseline=\"central\""),
            Base::Auto => {}
        }
        let _ = write!(o, " fill=\"{}\"", t.fill);
        if t.rotate != 0.0 {
            o.push_str(" transform=\"rotate(");
            n(o, t.rotate);
            o.push(' ');
            n(o, t.at.x);
            o.push(' ');
            n(o, t.at.y);
            o.push_str(")\"");
        }
        o.push('>');
        for (i, l) in lines.iter().enumerate() {
            if i == 0 {
                esc(l, o);
            } else {
                o.push_str("<tspan x=\"");
                n(o, t.at.x);
                o.push_str("\" dy=\"");
                n(o, lh);
                o.push_str("\">");
                esc(l, o);
                o.push_str("</tspan>");
            }
        }
        o.push_str("</text>");
    }

    fn line(&mut self, a: P, b: P, attrs: &str) {
        let o = &mut self.o;
        o.push_str("<line x1=\"");
        n(o, a.x);
        o.push_str("\" y1=\"");
        n(o, a.y);
        o.push_str("\" x2=\"");
        n(o, b.x);
        o.push_str("\" y2=\"");
        n(o, b.y);
        o.push('"');
        o.push_str(attrs);
        o.push_str("/>");
    }

    fn circle(&mut self, c: P, r: f64, attrs: &str) {
        let o = &mut self.o;
        o.push_str("<circle");
        o.push_str(attrs);
        o.push_str(" cx=\"");
        n(o, c.x);
        o.push_str("\" cy=\"");
        n(o, c.y);
        o.push_str("\" r=\"");
        n(o, r);
        o.push_str("\"/>");
    }

    fn rect(&mut self, x: f64, y: f64, w: f64, h: f64, attrs: &str) {
        let o = &mut self.o;
        o.push_str("<rect");
        o.push_str(attrs);
        o.push_str(" x=\"");
        n(o, x);
        o.push_str("\" y=\"");
        n(o, y);
        o.push_str("\" width=\"");
        n(o, w);
        o.push_str("\" height=\"");
        n(o, h);
        o.push_str("\"/>");
    }

    fn polygon(&mut self, pts: &[P], attrs: &str) {
        let o = &mut self.o;
        o.push_str("<path d=\"");
        for (i, p) in pts.iter().enumerate() {
            o.push(if i == 0 { 'M' } else { 'L' });
            n(o, p.x);
            o.push(' ');
            n(o, p.y);
        }
        o.push_str("Z\"");
        o.push_str(attrs);
        o.push_str("/>");
        for &p in pts {
            self.b.pt(p);
        }
    }

    /// v12's marker (`M 0 0 L 10 5 L 0 10 z`, `refX` 9 of 10) at `at`, pointing along `dir`
    fn head(&mut self, at: P, dir: P, size: f64, class: &str, fill: &str) {
        let tip = P { x: at.x + dir.x * 0.1 * size, y: at.y + dir.y * 0.1 * size };
        let base = P { x: at.x - dir.x * 0.9 * size, y: at.y - dir.y * 0.9 * size };
        let h = size / 2.0;
        let nrm = P { x: -dir.y * h, y: dir.x * h };
        let attrs = format!(" class=\"{class}\" fill=\"{fill}\" stroke=\"none\"");
        self.polygon(&[P { x: base.x + nrm.x, y: base.y + nrm.y }, tip, P { x: base.x - nrm.x, y: base.y - nrm.y }], &attrs);
    }
}

struct Colors {
    bg: String,
    axis: String,
    axis_text: String,
    grid: String,
    comp_fill: String,
    comp_stroke: String,
    comp_label: String,
    link: String,
    evolution: String,
    ann_stroke: String,
    ann_text: String,
    ann_fill: String,
    font: String,
    /// strokes on the fixed white fills (market dots, accelerators): the canvas colour on a dark theme
    on_white: String,
}

fn colors(look: &Look) -> Colors {
    Colors {
        bg: look.bg.clone(),
        axis: look.line.clone(),
        axis_text: look.text.clone(),
        grid: mix(&look.line, &look.bg, 0.35),
        comp_fill: if look.dark { look.node_fill.clone() } else { look.bg.clone() },
        comp_stroke: look.line.clone(),
        comp_label: look.text.clone(),
        link: look.line.clone(),
        evolution: if look.dark { "#ff6b6b".into() } else { "#dc3545".into() },
        ann_stroke: look.line.clone(),
        ann_text: look.text.clone(),
        ann_fill: if look.dark { look.node_fill.clone() } else { look.bg.clone() },
        font: look.font.clone(),
        on_white: if look.dark { look.bg.clone() } else { look.line.clone() },
    }
}

fn text_of(l: &Label) -> &str {
    &l.text
}

pub fn render(src: &str, theme: &str, fast: bool) -> Result<Rendered, String> {
    let _ = fast;
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, &Limits::NONE)?;
    let t1 = crate::clock::Instant::now();
    let m = Metrics::new(include_bytes!("../../assets/Arimo.ttf"));
    let mut notes = Vec::new();
    let svg = draw(src, &doc, &look, &m, &mut notes);
    let t2 = crate::clock::Instant::now();
    Ok(Rendered { svg, notes, phases: ((t1 - t0).as_secs_f64() * 1e3, 0.0, (t2 - t1).as_secs_f64() * 1e3) })
}

fn draw(src: &str, doc: &Document, look: &Look, m: &Metrics, notes: &mut Vec<String>) -> String {
    let c = colors(look);
    let cfg = config(src, doc.size.as_ref(), notes);
    let (w, h, pad) = (cfg.width, cfg.height, cfg.padding);
    let (cw, ch) = (w - pad * 2.0, h - pad * 2.0);
    let fx = |v: f64| pad + v / 100.0 * cw;
    let fy = |v: f64| h - pad - v / 100.0 * ch;
    if doc.nodes.iter().any(|n| n.drawn.markdown.is_some()) || doc.notes.iter().any(|n| n.drawn.markdown.is_some()) {
        notes.push("markdown strings are drawn as plain text".into());
    }
    let mut pen = Pen { m, b: Bounds { x0: 0.0, y0: 0.0, x1: w, y1: h }, o: String::with_capacity(2048 + doc.nodes.len() * 600 + doc.links.len() * 400), font_fill: c.axis_text.clone() };
    let _ = &pen.font_fill;

    pen.o.push_str("<g class=\"wardley-map\">");
    // the title and the axes
    if let (Some(_), Some(dt)) = (&doc.title, &doc.drawn_title) {
        pen.text(TextSpec { text: text_of(dt), size: cfg.axis_font * 1.05, bold: true, at: P { x: w / 2.0, y: pad / 2.0 }, anchor: Anchor::Middle, base: Base::Middle, rotate: 0.0, class: "wardley-title", fill: &c.axis_text });
    }
    pen.o.push_str("<g class=\"wardley-axes\">");
    let axis = format!(" stroke=\"{}\" stroke-width=\"1\"", c.axis);
    let (ax0, ax1) = (P { x: pad, y: h - pad }, P { x: w - pad, y: h - pad });
    pen.line(ax0, ax1, &axis);
    pen.b.line(ax0, ax1, 1.0);
    let (ay0, ay1) = (P { x: pad, y: pad }, P { x: pad, y: h - pad });
    pen.line(ay0, ay1, &axis);
    pen.b.line(ay0, ay1, 1.0);
    pen.text(TextSpec { text: "Evolution", size: cfg.axis_font, bold: true, at: P { x: pad + cw / 2.0, y: h - pad / 4.0 }, anchor: Anchor::Middle, base: Base::Auto, rotate: 0.0, class: "wardley-axis-label wardley-axis-label-x", fill: &c.axis_text });
    pen.text(TextSpec { text: "Visibility", size: cfg.axis_font, bold: true, at: P { x: pad / 3.0, y: pad + ch / 2.0 }, anchor: Anchor::Middle, base: Base::Auto, rotate: -90.0, class: "wardley-axis-label wardley-axis-label-y", fill: &c.axis_text });
    pen.o.push_str("</g>");

    // stages
    let default_drawn: Vec<Label> = DEFAULT_STAGES.iter().map(|s| Label::plain(*s)).collect();
    let (names, drawn): (Vec<&str>, &[Label]) = match &doc.evolution {
        Some(e) if !e.stages.is_empty() => (e.stages.iter().map(String::as_str).collect(), &e.drawn),
        _ => (DEFAULT_STAGES.to_vec(), &default_drawn),
    };
    let count = names.len();
    let mut spans: Vec<(f64, f64)> = Vec::with_capacity(count);
    match &doc.evolution {
        Some(e) if e.boundaries.len() == count => {
            let mut prev = 0.0;
            let mut clamped = false;
            for &b in &e.boundaries {
                let v = b.clamp(0.0, 1.0);
                clamped |= v != b;
                spans.push((prev, v));
                prev = v;
            }
            if clamped {
                notes.push("evolution boundaries outside 0 to 1 are drawn clamped".into());
            }
        }
        _ => {
            let share = 1.0 / count as f64;
            for i in 0..count {
                spans.push((i as f64 * share, (i + 1) as f64 * share));
            }
        }
    }
    pen.o.push_str("<g class=\"wardley-stages\">");
    let label_y = h - pad / 1.5;
    let dash = format!(" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"5 5\" opacity=\"0.8\"", c.axis);
    for i in 0..count {
        let (start, end) = (pad + spans[i].0 * cw, pad + spans[i].1 * cw);
        if i > 0 {
            let (a, b) = (P { x: start, y: pad }, P { x: start, y: h - pad });
            pen.line(a, b, &dash);
            pen.b.line(a, b, 1.0);
        }
        pen.text(TextSpec { text: text_of(&drawn[i.min(drawn.len() - 1)]), size: cfg.axis_font - 2.0, bold: false, at: P { x: (start + end) / 2.0, y: label_y }, anchor: Anchor::Middle, base: Base::Auto, rotate: 0.0, class: "wardley-stage-label", fill: &c.axis_text });
    }
    pen.o.push_str("</g>");

    if cfg.show_grid {
        pen.o.push_str("<g class=\"wardley-grid\">");
        let attrs = format!(" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"2 6\"", c.grid);
        for i in 1..4 {
            let ratio = i as f64 / 4.0;
            let (x, y) = (pad + cw * ratio, h - pad - ch * ratio);
            for (a, b) in [(P { x, y: pad }, P { x, y: h - pad }), (P { x: pad, y }, P { x: w - pad, y })] {
                pen.line(a, b, &attrs);
                pen.b.line(a, b, 1.0);
            }
        }
        pen.o.push_str("</g>");
    }

    // positions; the pipelines move their parents
    let r = cfg.node_radius;
    let square = r * 1.6;
    let mut by_id: HashMap<&str, usize> = HashMap::with_capacity(doc.nodes.len());
    for (i, nd) in doc.nodes.iter().enumerate() {
        by_id.entry(nd.id.as_str()).or_insert(i);
    }
    let mut pos: Vec<P> = doc.nodes.iter().map(|nd| P { x: fx(nd.x), y: fy(nd.y) }).collect();
    let mut boxes: Vec<(f64, f64, f64, f64)> = Vec::new();
    let mut joins: Vec<(P, P)> = Vec::new();
    for p in &doc.pipelines {
        let kids: Vec<usize> = p.component_ids.iter().filter_map(|id| by_id.get(id.as_str()).copied()).collect();
        if kids.is_empty() {
            continue;
        }
        let mut sorted = kids.clone();
        sorted.sort_by(|&a, &b| doc.nodes[a].x.partial_cmp(&doc.nodes[b].x).unwrap_or(std::cmp::Ordering::Equal));
        for k in sorted.windows(2) {
            joins.push((pos[k[0]], pos[k[1]]));
        }
        let min_x = kids.iter().map(|&k| pos[k].x).fold(f64::INFINITY, f64::min);
        let max_x = kids.iter().map(|&k| pos[k].x).fold(f64::NEG_INFINITY, f64::max);
        let box_h = r * 4.0;
        let top = pos[*kids.last().unwrap()].y - box_h / 2.0;
        if let Some(&pi) = by_id.get(p.node_id.as_str()) {
            pos[pi] = P { x: (min_x + max_x) / 2.0, y: top - square / 6.0 };
        }
        boxes.push((min_x - 15.0, top, max_x - min_x + 30.0, box_h));
    }
    if !boxes.is_empty() {
        pen.o.push_str("<g class=\"wardley-pipelines\">");
        for &(x, y, bw, bh) in &boxes {
            pen.rect(x, y, bw, bh, &format!(" class=\"wardley-pipeline-box\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\" rx=\"4\" ry=\"4\"", c.axis));
            pen.b.framed(x, y, bw, bh, 1.5);
        }
        pen.o.push_str("</g>");
        if !joins.is_empty() {
            pen.o.push_str("<g class=\"wardley-pipeline-links\">");
            for &(a, b) in &joins {
                pen.line(a, b, &format!(" class=\"wardley-pipeline-evolution-link\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 4\"", c.link));
                pen.b.line(a, b, 1.0);
            }
            pen.o.push_str("</g>");
        }
    }

    // links
    let child_of: HashMap<&str, &Vec<String>> = doc.pipelines.iter().map(|p| (p.node_id.as_str(), &p.component_ids)).collect();
    struct Drawn {
        link: usize,
        from: P,
        to: P,
        u: P,
        mid: P,
        dy: f64,
        dx: f64,
    }
    let mut drawn_links: Vec<Drawn> = Vec::with_capacity(doc.links.len());
    for (li, l) in doc.links.iter().enumerate() {
        let (Some(&si), Some(&ti)) = (by_id.get(l.source.as_str()), by_id.get(l.target.as_str())) else { continue };
        if l.source == l.target {
            continue;
        }
        if child_of.get(l.target.as_str()).is_some_and(|ids| ids.contains(&l.source)) {
            continue;
        }
        let (s, t) = (pos[si], pos[ti]);
        let (dx, dy) = (t.x - s.x, t.y - s.y);
        let len = dx.hypot(dy);
        if len == 0.0 {
            continue;
        }
        let u = P { x: dx / len, y: dy / len };
        let er = |i: usize| if doc.nodes[i].is_pipeline_parent { square / std::f64::consts::SQRT_2 } else { r };
        let from = P { x: s.x + u.x * er(si), y: s.y + u.y * er(si) };
        let to = P { x: t.x - u.x * er(ti), y: t.y - u.y * er(ti) };
        drawn_links.push(Drawn { link: li, from, to, u, mid: P { x: (s.x + t.x) / 2.0, y: (s.y + t.y) / 2.0 }, dx, dy });
    }
    if !drawn_links.is_empty() {
        pen.o.push_str("<g class=\"wardley-links\">");
        for d in &drawn_links {
            let l = &doc.links[d.link];
            let mut attrs = format!(" class=\"{}\" stroke=\"{}\" stroke-width=\"1\"", if l.dashed { "wardley-link wardley-link--dashed" } else { "wardley-link" }, c.link);
            if l.dashed {
                attrs.push_str(" stroke-dasharray=\"6 6\"");
            }
            pen.line(d.from, d.to, &attrs);
            pen.b.line(d.from, d.to, 1.0);
            let flow = l.flow.as_deref();
            if matches!(flow, Some("backward" | "bidirectional")) {
                pen.head(d.from, P { x: -d.u.x, y: -d.u.y }, 5.0, "wardley-link-head", &c.link);
            }
            if matches!(flow, Some("forward" | "bidirectional")) {
                pen.head(d.to, d.u, 5.0, "wardley-link-head", &c.link);
            }
        }
        for d in &drawn_links {
            let l = &doc.links[d.link];
            let Some(dl) = l.drawn.as_ref().filter(|d| !d.text.is_empty()) else { continue };
            let at = P { x: d.mid.x + d.u.y * 8.0, y: d.mid.y - d.u.x * 8.0 };
            let mut rot = d.dy.atan2(d.dx).to_degrees();
            if rot > 90.0 || rot < -90.0 {
                rot += 180.0;
            }
            pen.text(TextSpec { text: &dl.text, size: cfg.label_font, bold: false, at, anchor: Anchor::Middle, base: Base::Middle, rotate: rot, class: "wardley-link-label", fill: &c.axis_text });
        }
        pen.o.push_str("</g>");
    }

    // trends
    if !doc.trends.is_empty() {
        pen.o.push_str("<g class=\"wardley-trends\">");
        let shorten = r + 2.0;
        for t in &doc.trends {
            let Some(&i) = by_id.get(t.node_id.as_str()) else { continue };
            let from = pos[i];
            let target = P { x: fx(t.target_x), y: fy(t.target_y) };
            let (dx, dy) = (target.x - from.x, target.y - from.y);
            let len = dx.hypot(dy);
            let u = if len > 0.0 { P { x: dx / len, y: dy / len } } else { P { x: 1.0, y: 0.0 } };
            let to = if len > shorten { P { x: target.x - u.x * shorten, y: target.y - u.y * shorten } } else { target };
            pen.line(from, to, &format!(" class=\"wardley-trend\" stroke=\"{}\" stroke-width=\"1\" stroke-dasharray=\"4 4\"", c.evolution));
            pen.b.line(from, to, 1.0);
            pen.head(to, u, 6.0, "wardley-trend-head", &c.evolution);
        }
        pen.o.push_str("</g>");
    }

    // nodes
    if !doc.nodes.is_empty() {
        pen.o.push_str("<g class=\"wardley-nodes\">");
        let stroke = format!(" stroke=\"{}\" stroke-width=\"1\"", c.comp_stroke);
        for (i, nd) in doc.nodes.iter().enumerate() {
            let p = pos[i];
            let strategy = nd.source_strategy.as_deref();
            let anchor = nd.class_name == "anchor";
            let _ = write!(pen.o, "<g class=\"wardley-node wardley-node--{}\">", nd.class_name);
            if let Some(s) = strategy {
                let (cls, fill, st) = match s {
                    "outsource" => ("wardley-outsource-overlay", "#666", c.comp_stroke.as_str()),
                    "buy" => ("wardley-buy-overlay", "#ccc", c.comp_stroke.as_str()),
                    "build" => ("wardley-build-overlay", "#eee", "#000"),
                    _ => ("wardley-market-overlay", "#fff", c.comp_stroke.as_str()),
                };
                pen.circle(p, r * 2.0, &format!(" class=\"{cls}\" fill=\"{fill}\" stroke=\"{st}\" stroke-width=\"1\""));
                pen.b.disc(p, r * 2.0 + 0.5);
            }
            let glyph_r = if nd.is_pipeline_parent {
                square / 2.0
            } else if strategy == Some("market") || anchor {
                0.0
            } else {
                r
            };
            if !nd.is_pipeline_parent && glyph_r > 0.0 {
                pen.circle(p, r, &format!(" fill=\"{}\"{stroke}", c.comp_fill));
                pen.b.disc(p, r + 0.5);
            }
            if strategy == Some("market") {
                let spread = r * 1.2;
                let (dx, dy) = (spread * (std::f64::consts::PI / 6.0).cos(), spread * (std::f64::consts::PI / 6.0).sin());
                let dots = [P { x: p.x, y: p.y - spread }, P { x: p.x - dx, y: p.y + dy }, P { x: p.x + dx, y: p.y + dy }];
                for (a, b) in [(0, 1), (1, 2), (2, 0)] {
                    pen.line(dots[a], dots[b], &format!(" class=\"wardley-market-line\" stroke=\"{}\" stroke-width=\"1\"", c.on_white));
                }
                for d in dots {
                    pen.circle(d, r * 0.7, &format!(" class=\"wardley-market-dot\" fill=\"#fff\" stroke=\"{}\" stroke-width=\"2\"", c.on_white));
                    pen.b.disc(d, r * 0.7 + 1.0);
                }
            }
            if nd.is_pipeline_parent {
                pen.rect(p.x - glyph_r, p.y - glyph_r, glyph_r * 2.0, glyph_r * 2.0, &format!(" fill=\"{}\"{stroke}", c.comp_fill));
                pen.b.disc(p, glyph_r + 0.5);
            }
            if nd.inertia {
                let half = if nd.is_pipeline_parent { square / 2.0 } else { r };
                let mut off = half + 15.0;
                if strategy.is_some() {
                    off += r + 10.0;
                }
                let (a, b) = (P { x: p.x + off, y: p.y - half }, P { x: p.x + off, y: p.y + half });
                pen.line(a, b, &format!(" class=\"wardley-inertia\" stroke=\"{}\" stroke-width=\"6\"", c.comp_stroke));
                pen.b.line(a, b, 6.0);
            }
            // the label
            if anchor {
                let at = P { x: p.x + nd.label_offset_x.unwrap_or(0.0), y: p.y + nd.label_offset_y.unwrap_or(-3.0) };
                pen.text(TextSpec { text: text_of(&nd.drawn), size: cfg.label_font, bold: true, at, anchor: Anchor::Middle, base: Base::Middle, rotate: 0.0, class: "wardley-node-label", fill: &c.axis_text });
            } else {
                let shift = if strategy.is_some() { 10.0 } else { 0.0 };
                let at = P { x: p.x + nd.label_offset_x.unwrap_or(cfg.node_label_offset + shift), y: p.y + nd.label_offset_y.unwrap_or(-(cfg.node_label_offset + shift)) };
                pen.text(TextSpec { text: text_of(&nd.drawn), size: cfg.label_font, bold: false, at, anchor: Anchor::Start, base: Base::Auto, rotate: 0.0, class: "wardley-node-label", fill: &c.comp_label });
            }
            pen.o.push_str("</g>");
        }
        pen.o.push_str("</g>");
    }

    // annotations and their box
    let texts: Vec<&super::model::Annotation> = {
        let mut v: Vec<_> = doc.annotations.iter().filter(|a| !a.text.is_empty()).collect();
        v.sort_by(|a, b| a.number.partial_cmp(&b.number).unwrap_or(std::cmp::Ordering::Equal));
        v
    };
    let abox = doc.annotations_box.as_ref().filter(|_| !doc.annotations.is_empty() && !texts.is_empty());
    if !doc.annotations.is_empty() || abox.is_some() {
        pen.o.push_str("<g class=\"wardley-annotations\">");
        for a in &doc.annotations {
            let p = P { x: fx(a.x), y: fy(a.y) };
            pen.o.push_str("<g class=\"wardley-annotation\">");
            pen.circle(p, 10.0, &format!(" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\"", c.ann_fill, c.ann_stroke));
            pen.b.disc(p, 10.75);
            pen.text(TextSpec { text: &num_text(a.number), size: 10.0, bold: true, at: p, anchor: Anchor::Middle, base: Base::Central, rotate: 0.0, class: "", fill: &c.ann_text });
            pen.o.push_str("</g>");
        }
        if let Some(at) = abox {
            let lines: Vec<String> = texts.iter().map(|a| format!("{}. {}", num_text(a.number), a.drawn.text)).collect();
            let widest = lines.iter().map(|l| m.width(l, 11.0) as f64).fold(0.0, f64::max);
            let width = widest + 20.0 + 105.0;
            let tallest = 11.0 * LINE as f64;
            let height = lines.len() as f64 * 16.0 + 20.0 + tallest / 2.0;
            let x = pad.max(fx(at.x).min(w - pad - width));
            let y = pad.max(fy(at.y).min(h - pad - height));
            pen.o.push_str("<g class=\"wardley-annotations-box\">");
            pen.rect(x, y, width, height, &format!(" fill=\"{}\" stroke=\"{}\" stroke-width=\"1.5\" rx=\"4\" ry=\"4\"", c.ann_fill, c.ann_stroke));
            pen.b.framed(x, y, width, height, 1.5);
            for (i, l) in lines.iter().enumerate() {
                pen.text(TextSpec { text: l, size: 11.0, bold: false, at: P { x: x + 10.0, y: y + 10.0 + (i + 1) as f64 * 16.0 }, anchor: Anchor::Start, base: Base::Middle, rotate: 0.0, class: "", fill: &c.ann_text });
            }
            pen.o.push_str("</g>");
        }
        pen.o.push_str("</g>");
    }

    // notes
    if !doc.notes.is_empty() {
        pen.o.push_str("<g class=\"wardley-notes\">");
        for nt in &doc.notes {
            pen.text(TextSpec { text: text_of(&nt.drawn), size: 11.0, bold: true, at: P { x: fx(nt.x), y: fy(nt.y) }, anchor: Anchor::Start, base: Base::Auto, rotate: 0.0, class: "", fill: &c.axis_text });
        }
        pen.o.push_str("</g>");
    }

    // accelerators (pointing right) and deaccelerators (pointing left)
    for (list, cls, left) in [(&doc.accelerators, "wardley-accelerators", false), (&doc.deaccelerators, "wardley-deaccelerators", true)] {
        if list.is_empty() {
            continue;
        }
        let _ = write!(pen.o, "<g class=\"{cls}\">");
        for a in list {
            let (x, y) = (fx(a.x), fy(a.y));
            let (top, bottom) = (y - 15.0, y + 15.0);
            let shaft_end = if left { x + 20.0 } else { x + 60.0 - 20.0 };
            let (tail, tip) = if left { (x + 60.0, x) } else { (x, x + 60.0) };
            let outline = [P { x: tail, y: top }, P { x: shaft_end, y: top }, P { x: shaft_end, y: top - 8.0 }, P { x: tip, y }, P { x: shaft_end, y: bottom + 8.0 }, P { x: shaft_end, y: bottom }, P { x: tail, y: bottom }];
            pen.polygon(&outline, &format!(" fill=\"#fff\" stroke=\"{}\" stroke-width=\"1\"", c.on_white));
            pen.text(TextSpec { text: text_of(&a.drawn), size: 10.0, bold: true, at: P { x: x + 30.0, y: bottom + 15.0 }, anchor: Anchor::Middle, base: Base::Auto, rotate: 0.0, class: "", fill: &c.axis_text });
        }
        pen.o.push_str("</g>");
    }
    pen.o.push_str("</g>");

    // the picture is the canvas, grown over everything drawn
    let (x0, y0, x1, y1) = (pen.b.x0, pen.b.y0, pen.b.x1, pen.b.y1);
    let (bw, bh) = (x1 - x0, y1 - y0);
    let mut out = String::with_capacity(pen.o.len() + 400);
    out.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"");
    for (i, v) in [x0, y0, bw, bh].iter().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        n(&mut out, *v);
    }
    out.push_str("\" width=\"");
    n(&mut out, bw.ceil());
    out.push_str("\" height=\"");
    n(&mut out, bh.ceil());
    let _ = write!(out, "\" font-family=\"{}\">", c.font);
    if !doc.acc_title.is_empty() {
        out.push_str("<title>");
        esc(&doc.acc_title, &mut out);
        out.push_str("</title>");
    }
    if !doc.acc_descr.is_empty() {
        out.push_str("<desc>");
        esc(&doc.acc_descr, &mut out);
        out.push_str("</desc>");
    }
    out.push_str("<rect class=\"wardley-background\" x=\"");
    n(&mut out, x0);
    out.push_str("\" y=\"");
    n(&mut out, y0);
    out.push_str("\" width=\"");
    n(&mut out, bw);
    out.push_str("\" height=\"");
    n(&mut out, bh);
    let _ = write!(out, "\" fill=\"{}\"/>", c.bg);
    out.push_str(&pen.o);
    out.push_str("</svg>");
    out
}

fn num_text(v: f64) -> String {
    super::conv::js_num(v)
}
