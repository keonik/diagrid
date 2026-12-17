//! Agentflow diagrams end to end: Mermaid text -> model -> layered layout -> SVG.
//!
//! What Mermaid 13 draws, measured from its own SVG: nodes are 150 px wide and the label's height
//! plus 30 high, with the shape of their kind (task: rounded box, tool: box with two bars, input:
//! slanted, decision: rhombus, refdoc: wavy-bottomed document with a bar, action: hexagon);
//! connectors are tasks; labels wrap at 120 px; flows are rounded frames with their title on top
//! (a collapsed one is a small card with three dots); edges are rounded right-angled lines, `-->`
//! with an arrowhead, `--x` with a cross, `-.-` dotted; labels sit in small rounded tags. The
//! placement is `crate::layered`'s, not Mermaid's engine's.
//!
//! Left out: per-flow `direction` (the whole diagram lays out one way), `@{ }` metadata other
//! than the shape, label and position keys the model reads, links, callbacks and tooltips.

use std::collections::HashMap;
use std::fmt::Write;

use super::model::{Document, LabelType, Shape};
use super::{Limits, parse_with};
use crate::flow::plain_label;
use crate::flowdraw::Style;
use crate::layered;
use crate::look::Look;
use crate::text::Metrics;

const FONT: f32 = 16.0;
/// the height of one line of text (Arimo at 16 px, Mermaid's 1.15)
const LH: f32 = 18.4;
/// distance from a line's top to its baseline
const BASE: f32 = 14.48;
/// labels wrap at this width
const WRAP: f32 = 120.0;
const MIN_W: f32 = 150.0;
const PAD: f32 = 8.0;

/// What [`render`] gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

struct Tm<'a> {
    asc: [f32; 128],
    m: &'a Metrics<'a>,
}

impl<'a> Tm<'a> {
    fn new(m: &'a Metrics<'a>) -> Self {
        let mut asc = [0.0; 128];
        let mut b = [0u8; 4];
        for (i, a) in asc.iter_mut().enumerate().skip(32) {
            *a = m.width((i as u8 as char).encode_utf8(&mut b), FONT);
        }
        Tm { asc, m }
    }

    fn w(&self, s: &str) -> f32 {
        let mut t = 0.0;
        for c in s.chars() {
            if (c as u32) < 128 {
                t += self.asc[c as usize];
            } else {
                let mut b = [0u8; 4];
                t += self.m.width(c.encode_utf8(&mut b), FONT);
            }
        }
        t
    }

    /// greedy word wrap at `limit` px; explicit line breaks stay; a long word keeps its line
    fn wrap(&self, text: &str, limit: f32) -> Vec<String> {
        let mut out = Vec::new();
        let space = self.w(" ");
        for para in text.split('\n') {
            let mut line = String::new();
            let mut lw = 0.0;
            for word in para.split(' ').filter(|w| !w.is_empty()) {
                let ww = self.w(word);
                if !line.is_empty() && lw + space + ww > limit {
                    out.push(std::mem::take(&mut line));
                    lw = 0.0;
                }
                if !line.is_empty() {
                    line.push(' ');
                    lw += space;
                }
                line.push_str(word);
                lw += ww;
            }
            out.push(line);
        }
        if out.is_empty() {
            out.push(String::new());
        }
        out
    }
}

fn plain(text: &str, ty: LabelType) -> String {
    let t = if text.contains("\\n") { text.replace("\\n", "\n") } else { text.to_string() };
    if t.contains(['<', '&', '*', '`', '_']) || ty == LabelType::Markdown {
        plain_label(&t, if ty == LabelType::Markdown { crate::flowchart::LabelType::Markdown } else { crate::flowchart::LabelType::Text })
    } else {
        t
    }
}

/// the box of a shape and where its label sits
struct NodeView {
    id: String,
    shape: Option<Shape>,
    /// a collapsed flow's card
    card: bool,
    lines: Vec<String>,
    w: f32,
    h: f32,
    /// the label's shift up from the centre (negative)
    dy: f32,
    style: Style,
    cluster: Option<usize>,
}

fn direction(d: &str) -> layered::Direction {
    match d {
        "LR" => layered::Direction::LR,
        "RL" => layered::Direction::RL,
        "BT" => layered::Direction::BT,
        _ => layered::Direction::TB,
    }
}

fn node_size(shape: Shape, lw: f32, th: f32) -> (f32, f32, f32) {
    let wide = (lw + 30.0).max(MIN_W);
    let inner = (lw + 15.0).max(135.0);
    match shape {
        Shape::Rounded => (wide, th + 30.0, 0.0),
        Shape::FrRect => (inner + 16.0, th + 15.0, 0.0),
        Shape::LeanR | Shape::Hex => {
            let h = th + 15.0;
            (inner + h / 2.0, h, 0.0)
        }
        Shape::Diam => {
            let s = wide + th;
            (s, s, 0.0)
        }
        Shape::LinDoc => (wide + 38.0, th + 40.0, -5.0),
    }
}

/// a node's outline in its own frame (centre 0), for the shapes that are not their box
fn outline(shape: Shape, w: f32, h: f32) -> Option<Vec<(f32, f32)>> {
    let (x, y) = (w / 2.0, h / 2.0);
    Some(match shape {
        Shape::Diam => vec![(0.0, -y), (x, 0.0), (0.0, y), (-x, 0.0)],
        Shape::LeanR => {
            let q = h / 4.0;
            vec![(-x + q, -y), (x, -y), (x - q, y), (-x, y)]
        }
        Shape::Hex => {
            let q = h / 4.0;
            vec![(-x + q, -y), (x - q, -y), (x, 0.0), (x - q, y), (-x + q, y), (-x, 0.0)]
        }
        Shape::LinDoc => {
            let base = y - 10.0;
            let mut v = vec![(-x, -y), (x, -y)];
            let n = 12;
            for i in 0..=n {
                let t = i as f32 / n as f32;
                v.push((x * (1.0 - t), base - 24.0 * t * (1.0 - t)));
            }
            for i in 1..=n {
                let t = i as f32 / n as f32;
                v.push((-x * t, base + 24.0 * t * (1.0 - t)));
            }
            v
        }
        _ => return None,
    })
}

/// where the ray `o + k d` (k >= 0) first meets the closed polygon
fn first_hit(o: (f32, f32), d: (f32, f32), poly: &[(f32, f32)]) -> Option<(f32, f32)> {
    let mut best = f32::INFINITY;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        let (ex, ey) = (b.0 - a.0, b.1 - a.1);
        let den = d.0 * ey - d.1 * ex;
        if den == 0.0 {
            continue;
        }
        let (ax, ay) = (a.0 - o.0, a.1 - o.1);
        let k = (ax * ey - ay * ex) / den;
        let s = (ax * d.1 - ay * d.0) / den;
        if k >= 0.0 && (0.0..=1.0).contains(&s) && k < best {
            best = k;
        }
    }
    best.is_finite().then(|| (o.0 + best * d.0, o.1 + best * d.1))
}

/// a route end that sits on a side of the box `(x, y, w, h)` moved in to the shape's outline
fn on_outline(p: (f32, f32), r: (f32, f32, f32, f32), poly: &[(f32, f32)]) -> (f32, f32) {
    let (cx, cy) = (r.0 + r.2 / 2.0, r.1 + r.3 / 2.0);
    let l = (p.0 - cx, p.1 - cy);
    let (hw, hh) = (r.2 / 2.0, r.3 / 2.0);
    let tol = 0.5;
    let at = if (l.1.abs() - hh).abs() < tol && l.0.abs() <= hw + tol {
        let dy = if l.1 < 0.0 { 1.0 } else { -1.0 };
        first_hit((l.0, -dy * (hh + tol)), (0.0, dy), poly)
    } else if (l.0.abs() - hw).abs() < tol && l.1.abs() <= hh + tol {
        let dx = if l.0 < 0.0 { 1.0 } else { -1.0 };
        first_hit((-dx * (hw + tol), l.1), (dx, 0.0), poly)
    } else {
        None
    };
    match at {
        Some(a) => (a.0 + cx, a.1 + cy),
        None => p,
    }
}

fn smooth(o: &mut String, pts: &[(f32, f32)], r: f32) {
    let _ = write!(o, "M{},{}", f(pts[0].0), f(pts[0].1));
    for i in 1..pts.len() {
        if i + 1 == pts.len() {
            let _ = write!(o, "L{},{}", f(pts[i].0), f(pts[i].1));
            break;
        }
        let (a, b, c) = (pts[i - 1], pts[i], pts[i + 1]);
        let (l1, l2) = ((b.0 - a.0).hypot(b.1 - a.1), (c.0 - b.0).hypot(c.1 - b.1));
        let k = r.min(l1 / 2.0).min(l2 / 2.0);
        let cross = (b.0 - a.0) * (c.1 - b.1) - (b.1 - a.1) * (c.0 - b.0);
        if l1 < 0.01 || l2 < 0.01 || k < 0.5 || cross.abs() < 1e-3 * l1 * l2 {
            let _ = write!(o, "L{},{}", f(b.0), f(b.1));
            continue;
        }
        let (p, q) = ((b.0 - (b.0 - a.0) / l1 * k, b.1 - (b.1 - a.1) / l1 * k), (b.0 + (c.0 - b.0) / l2 * k, b.1 + (c.1 - b.1) / l2 * k));
        let _ = write!(o, "L{},{}A{k},{k} 0 0,{} {},{}", f(p.0), f(p.1), if cross > 0.0 { 1 } else { 0 }, f(q.0), f(q.1));
    }
}

/// a number with at most two decimals, trailing zeros dropped
fn f(v: f32) -> String {
    let v = if v.is_finite() { v } else { 0.0 };
    let t = (v * 100.0).round() / 100.0;
    if t == t.trunc() { format!("{}", t as i64) } else { format!("{t}") }
}

fn esc(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if (c as u32) < 32 && c != '\n' && c != '\t' => {}
            c => out.push(c),
        }
    }
}

fn unit(a: (f32, f32), b: (f32, f32)) -> Option<(f32, f32)> {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let l = dx.hypot(dy);
    (l > 1e-3).then(|| (dx / l, dy / l))
}

/// A route with every slanted segment as two straight runs joined by a step half way between the
/// ranks
fn orthogonal(route: &[(f32, f32)], vertical: bool) -> Vec<(f32, f32)> {
    let mut out = Vec::with_capacity(route.len() * 2);
    out.push(route[0]);
    for w in route.windows(2) {
        let (a, b) = (w[0], w[1]);
        let (dx, dy) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
        if dx > 1.0 && dy > 1.0 {
            if vertical {
                let ym = (a.1 + b.1) / 2.0;
                out.push((a.0, ym));
                out.push((b.0, ym));
            } else {
                let xm = (a.0 + b.0) / 2.0;
                out.push((xm, a.1));
                out.push((xm, b.1));
            }
        }
        out.push(b);
    }
    out
}

/// puts the two ends of a route on the faces of their boxes that face along the flow
fn fix_ends(r: &mut [(f32, f32)], a: (f32, f32, f32, f32), b: (f32, f32, f32, f32), vertical: bool) {
    let n = r.len();
    if n < 2 {
        return;
    }
    let clamp = |v: f32, lo: f32, len: f32| v.clamp(lo + len.min(20.0) / 2.0, lo + len - len.min(20.0) / 2.0);
    if vertical {
        if r[1].1 > r[0].1 + 0.5 {
            r[0] = (clamp(r[1].0, a.0, a.2), a.1 + a.3);
        } else if r[1].1 < r[0].1 - 0.5 {
            r[0] = (clamp(r[1].0, a.0, a.2), a.1);
        }
        if r[n - 2].1 < r[n - 1].1 - 0.5 {
            r[n - 1] = (clamp(r[n - 2].0, b.0, b.2), b.1);
        } else if r[n - 2].1 > r[n - 1].1 + 0.5 {
            r[n - 1] = (clamp(r[n - 2].0, b.0, b.2), b.1 + b.3);
        }
    } else {
        if r[1].0 > r[0].0 + 0.5 {
            r[0] = (a.0 + a.2, clamp(r[1].1, a.1, a.3));
        } else if r[1].0 < r[0].0 - 0.5 {
            r[0] = (a.0, clamp(r[1].1, a.1, a.3));
        }
        if r[n - 2].0 < r[n - 1].0 - 0.5 {
            r[n - 1] = (b.0, clamp(r[n - 2].1, b.1, b.3));
        } else if r[n - 2].0 > r[n - 1].0 + 0.5 {
            r[n - 1] = (b.0 + b.2, clamp(r[n - 2].1, b.1, b.3));
        }
    }
}

/// the part of a route outside the rectangle `c` that it leaves (`start`: from the first point) or
/// enters, cut at the border
fn clip_to(route: &mut Vec<(f32, f32)>, c: (f32, f32, f32, f32), start: bool) {
    let inside = |p: (f32, f32)| p.0 > c.0 + 0.01 && p.0 < c.0 + c.2 - 0.01 && p.1 > c.1 + 0.01 && p.1 < c.1 + c.3 - 0.01;
    if route.len() < 2 {
        return;
    }
    if start {
        let Some(k) = route.iter().position(|&p| !inside(p)) else { return };
        if k == 0 {
            return;
        }
        let (a, b) = (route[k - 1], route[k]);
        let p = border_point(a, b, c);
        route.drain(..k);
        route.insert(0, p);
    } else {
        let Some(k) = route.iter().rposition(|&p| !inside(p)) else { return };
        if k + 1 == route.len() {
            return;
        }
        let (a, b) = (route[k], route[k + 1]);
        let p = border_point(b, a, c);
        route.truncate(k + 1);
        route.push(p);
    }
}

/// where the segment from the inside point `a` to the outside point `b` crosses the border of `c`
fn border_point(a: (f32, f32), b: (f32, f32), c: (f32, f32, f32, f32)) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let mut t = 1.0f32;
    if dx > 0.0 {
        t = t.min((c.0 + c.2 - a.0) / dx);
    } else if dx < 0.0 {
        t = t.min((c.0 - a.0) / dx);
    }
    if dy > 0.0 {
        t = t.min((c.1 + c.3 - a.1) / dy);
    } else if dy < 0.0 {
        t = t.min((c.1 - a.1) / dy);
    }
    let t = t.clamp(0.0, 1.0);
    (a.0 + dx * t, a.1 + dy * t)
}

/// what an edge end is: a node, or a flow's frame
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Node(usize),
    Frame(usize),
}

struct EdgeView<'a> {
    e: &'a super::model::Edge,
    from: End,
    to: End,
    lines: Vec<String>,
    lw: f32,
    style: Style,
    /// the index in the layered edge list, when the layout routes it
    lay: Option<usize>,
}

/// parse, build, lay out and draw an agentflow. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top; `fast` trades layout quality
/// for speed on big diagrams.
pub fn render(src: &str, theme: &str, fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, &Limits::NONE)?;
    let metrics = Metrics::new(include_bytes!("../../assets/Arimo.ttf"));
    let tm = Tm::new(&metrics);
    let mut skipped = 0usize;

    // class definitions
    let classdefs: HashMap<&str, &[String]> = doc.classes.iter().map(|c| (c.id.as_str(), c.styles.as_slice())).collect();
    let style_of = |classes: &[String], own: &[String], skipped: &mut usize| {
        let mut st = Style::default();
        if let Some(d) = classdefs.get("default") {
            *skipped += st.apply(d);
        }
        for c in classes {
            if let Some(d) = classdefs.get(c.as_str()) {
                *skipped += st.apply(d);
            }
        }
        *skipped += st.apply(own);
        st
    };

    // flows drawn as frames (not collapsed, not hidden), outermost first; collapsed ones are cards
    let flow_pos: HashMap<&str, usize> = doc.flows.iter().enumerate().map(|(i, f)| (f.id.as_str(), i)).collect();
    let mut frame_of: HashMap<&str, usize> = HashMap::new();
    let frames: Vec<usize>; // index into doc.flows
    {
        let depth = |mut i: usize| {
            let mut d = 0;
            while let Some(&p) = doc.flows[i].parent.as_deref().and_then(|p| flow_pos.get(p)) {
                i = p;
                d += 1;
                if d > doc.flows.len() {
                    break;
                }
            }
            d
        };
        let mut order: Vec<usize> = (0..doc.flows.len()).filter(|&i| doc.flows[i].collapsed_into.is_none() && !doc.flows[i].collapsed).collect();
        order.sort_by_key(|&i| depth(i));
        for (k, &i) in order.iter().enumerate() {
            frame_of.insert(doc.flows[i].id.as_str(), k);
        }
        frames = order;
    }
    let cluster_of = |parent: Option<&str>| parent.and_then(|p| frame_of.get(p).copied());

    // nodes: collapsed cards, then vertices
    let mut views: Vec<NodeView> = Vec::new();
    let mut node_ix: HashMap<&str, usize> = HashMap::new();
    for fl in doc.flows.iter().filter(|f| f.collapsed && f.collapsed_into.is_none()) {
        let title = plain(&fl.title, fl.label_type);
        let lines = tm.wrap(&title, 120.0);
        let lw = lines.iter().map(|l| tm.w(l)).fold(0.0, f32::max);
        let th = lines.len() as f32 * LH;
        node_ix.insert(fl.id.as_str(), views.len());
        let mut st = Style::default();
        skipped += st.apply(&fl.styles);
        views.push(NodeView { id: fl.id.clone(), shape: None, card: true, lines, w: (lw + 32.0).max(80.0), h: th + 44.0, dy: 0.0, style: st, cluster: cluster_of(fl.parent.as_deref()) });
    }
    for v in doc.vertices.iter().filter(|v| v.collapsed_into.is_none()) {
        let text = plain(&v.text, v.label_type);
        let lines = tm.wrap(&text, WRAP);
        let lw = lines.iter().map(|l| tm.w(l)).fold(0.0, f32::max);
        let th = lines.len() as f32 * LH;
        let (w, h, dy) = node_size(v.shape, lw, th);
        node_ix.insert(v.id.as_str(), views.len());
        let mut classes = vec!["node".to_string()];
        classes.extend(v.classes.iter().cloned());
        let st = style_of(&v.classes, &v.styles, &mut skipped);
        views.push(NodeView { id: v.id.clone(), shape: Some(v.shape), card: false, lines, w, h, dy, style: st, cluster: cluster_of(v.parent.as_deref()) });
    }

    // a flow's representative node, for the edges that name the flow
    let n_real = views.len();
    let mut rep: Vec<Option<usize>> = vec![None; frames.len()];
    let parent_cluster: Vec<Option<usize>> = frames.iter().map(|&i| cluster_of(doc.flows[i].parent.as_deref())).collect();
    for (ni, v) in views.iter().enumerate() {
        let mut c = v.cluster;
        let mut guard = 0;
        while let Some(k) = c {
            if rep[k].is_none() {
                rep[k] = Some(ni);
            }
            c = parent_cluster[k];
            guard += 1;
            if guard > frames.len() + 1 {
                break;
            }
        }
    }

    // edges
    let into: HashMap<&str, &str> = doc.vertices.iter().filter_map(|v| v.collapsed_into.as_deref().map(|c| (v.id.as_str(), c))).chain(doc.flows.iter().filter_map(|f| f.collapsed_into.as_deref().map(|c| (f.id.as_str(), c)))).collect();
    let end_of = |id: &str| -> Option<End> {
        if let Some(&n) = node_ix.get(id) {
            return Some(End::Node(n));
        }
        frame_of.get(id).map(|&k| End::Frame(k))
    };
    let mut eviews: Vec<EdgeView> = Vec::with_capacity(doc.edges.len());
    for e in &doc.edges {
        let s = into.get(e.start.as_str()).copied().unwrap_or(e.start.as_str());
        let t = into.get(e.end.as_str()).copied().unwrap_or(e.end.as_str());
        let (Some(from), Some(to)) = (end_of(s), end_of(t)) else { continue };
        if s == t && e.start != e.end {
            continue;
        }
        let text = plain(&e.text, e.label_type);
        let lines = if text.is_empty() { Vec::new() } else { tm.wrap(&text, 200.0) };
        let lw = lines.iter().map(|l| tm.w(l)).fold(0.0, f32::max);
        let mut own: Vec<String> = doc.default_style.clone().unwrap_or_default();
        own.extend(e.style.iter().flatten().cloned());
        let st = style_of(&e.classes, &own, &mut skipped);
        eviews.push(EdgeView { e, from, to, lines, lw, style: st, lay: None });
    }

    // empty frames that an edge names get a point to route to
    let mut nodes: Vec<layered::Node> = views.iter().map(|v| layered::Node { w: v.w, h: v.h }).collect();
    let mut proxy_members: Vec<Vec<usize>> = vec![Vec::new(); frames.len()];
    for ev in &eviews {
        for end in [ev.from, ev.to] {
            if let End::Frame(k) = end {
                if rep[k].is_none() {
                    rep[k] = Some(nodes.len());
                    proxy_members[k].push(nodes.len());
                    nodes.push(layered::Node { w: 1.0, h: 1.0 });
                }
            }
        }
    }
    let anchor = |e: End| match e {
        End::Node(n) => n,
        End::Frame(k) => rep[k].unwrap_or(0),
    };
    // does the frame hold the end?
    let inside_frame = |k: usize, e: End| -> bool {
        let mut c = match e {
            End::Node(n) => views[n].cluster,
            End::Frame(j) => {
                if j == k {
                    return false;
                }
                Some(j)
            }
        };
        if let End::Frame(j) = e {
            // start at the frame's parent
            c = parent_cluster[j];
        }
        let mut guard = 0;
        while let Some(x) = c {
            if x == k {
                return true;
            }
            c = parent_cluster[x];
            guard += 1;
            if guard > frames.len() + 1 {
                break;
            }
        }
        false
    };
    let mut ledges: Vec<layered::Edge> = Vec::with_capacity(eviews.len());
    for ev in eviews.iter_mut() {
        let contained = match (ev.from, ev.to) {
            (End::Frame(k), other) | (other, End::Frame(k)) => inside_frame(k, other),
            _ => false,
        };
        let same_frame = matches!((ev.from, ev.to), (End::Frame(a), End::Frame(b)) if a == b);
        if contained || same_frame {
            continue;
        }
        let label = (!ev.lines.is_empty()).then(|| (ev.lw + 16.0, ev.lines.len() as f32 * LH + 8.0));
        ev.lay = Some(ledges.len());
        ledges.push(layered::Edge { from: anchor(ev.from), to: anchor(ev.to), label, min_len: ev.e.length.unwrap_or(1).max(1) });
    }

    // clusters
    let mut clusters: Vec<layered::Cluster> = Vec::with_capacity(frames.len());
    let mut titles: Vec<Vec<String>> = Vec::with_capacity(frames.len());
    for (k, &fi) in frames.iter().enumerate() {
        let fl = &doc.flows[fi];
        let title = plain(&fl.title, fl.label_type);
        let lines = tm.wrap(&title, f32::INFINITY);
        let tw = lines.iter().map(|l| tm.w(l)).fold(0.0, f32::max);
        let th = if title.is_empty() { 0.0 } else { lines.len() as f32 * LH };
        let nodes_in: Vec<usize> = views.iter().enumerate().filter(|(_, v)| v.cluster == Some(k)).map(|(i, _)| i).chain(proxy_members[k].iter().copied()).collect();
        let children: Vec<usize> = (0..frames.len()).filter(|&j| parent_cluster[j] == Some(k)).collect();
        clusters.push(layered::Cluster { nodes: nodes_in, children, pad: 20.0, title: (tw, if th > 0.0 { th - 4.0 } else { 0.0 }) });
        titles.push(if title.is_empty() { Vec::new() } else { lines });
    }
    let _ = n_real;

    let t1 = t0.elapsed();
    let params = layered::Params { direction: direction(&doc.direction), fast, ..Default::default() };
    let lay = layered::layout(&nodes, &ledges, &clusters, &params);
    let t2 = t0.elapsed();

    let svg = write_svg(&doc, &views, &nodes, &eviews, &ledges, &lay, &frames, &titles, &look, &tm);
    let t3 = t0.elapsed();

    let mut notes = Vec::new();
    if skipped > 0 {
        notes.push(format!("{skipped} style properties are not drawn (only fill, stroke, stroke-width, stroke-dasharray and color are)"));
    }
    if doc.flows.iter().any(|f| f.dir.is_some()) {
        notes.push("a flow's own `direction` is not drawn: the whole diagram lays out one way".into());
    }
    if !doc.links.is_empty() || !doc.callbacks.is_empty() || !doc.tooltips.is_empty() {
        notes.push("links, callbacks and tooltips are not drawn".into());
    }
    if doc.title.is_some() {
        notes.push("the front matter title is not drawn".into());
    }
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    Ok(Rendered { svg, notes, phases: (ms(t1), ms(t2 - t1), ms(t3 - t2)) })
}

#[allow(clippy::too_many_arguments)]
fn write_svg(doc: &Document, views: &[NodeView], nodes: &[layered::Node], eviews: &[EdgeView], ledges: &[layered::Edge], lay: &layered::Layout, frames: &[usize], titles: &[Vec<String>], look: &Look, tm: &Tm) -> String {
    // the layout's own size, grown to hold whatever its routes and labels reach (many parallel
    // edges fan out past it)
    let (mut x0, mut y0, mut x1, mut y1) = (0.0f32, 0.0f32, lay.size.0, lay.size.1);
    for r in &lay.routes {
        for p in r {
            x0 = x0.min(p.0);
            y0 = y0.min(p.1);
            x1 = x1.max(p.0);
            y1 = y1.max(p.1);
        }
    }
    for (li, l) in lay.labels.iter().enumerate() {
        if let (Some((lx, ly)), Some(e)) = (l, ledges.get(li)) {
            let (lw, lh) = e.label.unwrap_or((0.0, 0.0));
            x0 = x0.min(*lx);
            y0 = y0.min(*ly);
            x1 = x1.max(lx + lw);
            y1 = y1.max(ly + lh);
        }
    }
    let (ox, oy) = (PAD - x0.min(0.0), PAD - y0.min(0.0));
    let (w, h) = ((x1 - x0.min(0.0) + 2.0 * PAD).max(16.0), (y1 - y0.min(0.0) + 2.0 * PAD).max(16.0));
    let mut o = String::with_capacity(2048 + views.len() * 600 + eviews.len() * 500);
    let _ = write!(o, "<svg xmlns=\"http://www.w3.org/2000/svg\" class=\"mermaid-agentflow\" viewBox=\"0 0 {} {}\" width=\"{}\" height=\"{}\" font-family=\"{}\" font-size=\"{FONT}\">", f(w), f(h), f(w), f(h), look.font.replace('"', "&quot;"));
    if !doc.acc_title.is_empty() {
        o.push_str("<title>");
        esc(&doc.acc_title, &mut o);
        o.push_str("</title>");
    }
    if !doc.acc_descr.is_empty() {
        o.push_str("<desc>");
        esc(&doc.acc_descr, &mut o);
        o.push_str("</desc>");
    }
    let _ = write!(o, "<rect width=\"{}\" height=\"{}\" fill=\"{}\"/>", f(w), f(h), look.bg);
    let _ = write!(o, "<g transform=\"translate({},{})\">", f(ox), f(oy));

    // frames, outermost first
    for (k, &fi) in frames.iter().enumerate() {
        let Some(&(x, y, cw, ch)) = lay.clusters.get(k) else { continue };
        let fl = &doc.flows[fi];
        let mut st = Style::default();
        st.apply(&fl.styles);
        let stroke = st.stroke.as_deref().unwrap_or(&look.node_stroke);
        let fill = st.fill.as_deref().unwrap_or("none");
        let _ = write!(o, "<g class=\"cluster\" data-id=\"");
        esc(&fl.id, &mut o);
        let _ = write!(o, "\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"0.75\"/>", f(x), f(y), f(cw), f(ch));
        let ink = st.color.as_deref().unwrap_or(&look.cluster_text);
        for (j, line) in titles[k].iter().enumerate() {
            let _ = write!(o, "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"{ink}\">", f(x + cw / 2.0), f(y + 8.0 + BASE + LH * j as f32));
            esc(line, &mut o);
            o.push_str("</text>");
        }
        o.push_str("</g>");
    }

    // edges
    let vertical = matches!(doc.direction.as_str(), "TB" | "BT" | "BR");
    let rect = |i: usize| (lay.pos[i].0, lay.pos[i].1, nodes[i].w, nodes[i].h);
    let frame_rect = |k: usize| lay.clusters.get(k).copied().unwrap_or((0.0, 0.0, 0.0, 0.0));
    let anchor_node = |e: End| match e {
        End::Node(n) => Some(n),
        End::Frame(_) => None,
    };
    let mut label_boxes: Vec<(usize, (f32, f32), (f32, f32))> = Vec::new();
    let mut label_marks = String::new();
    for (ei, ev) in eviews.iter().enumerate() {
        let stroke = ev.style.stroke.as_deref().unwrap_or(&look.line);
        let sw = ev.style.stroke_width.as_deref().unwrap_or("1");
        let mut route: Vec<(f32, f32)> = match ev.lay {
            Some(li) => {
                let Some(r) = lay.routes.get(li).filter(|r| r.len() >= 2) else { continue };
                let mut fixed = r.clone();
                let (a, b) = (ledges[li].from, ledges[li].to);
                if a != b {
                    fix_ends(&mut fixed, rect(a), rect(b), vertical);
                }
                // shapes that are not their box: the ends move in to the outline
                let n = fixed.len();
                if let (End::Node(a), true) = (ev.from, a != b) {
                    if let Some(poly) = views[a].shape.and_then(|s| outline(s, views[a].w, views[a].h)) {
                        fixed[0] = on_outline(fixed[0], rect(a), &poly);
                    }
                }
                if let (End::Node(b), true) = (ev.to, a != b) {
                    if let Some(poly) = views[b].shape.and_then(|s| outline(s, views[b].w, views[b].h)) {
                        fixed[n - 1] = on_outline(fixed[n - 1], rect(b), &poly);
                    }
                }
                let mut rt = orthogonal(&fixed, vertical);
                if let End::Frame(k) = ev.from {
                    clip_to(&mut rt, frame_rect(k), true);
                }
                if let End::Frame(k) = ev.to {
                    clip_to(&mut rt, frame_rect(k), false);
                }
                rt
            }
            None => {
                // between a flow and what it holds: straight out of the inner box to the nearest
                // stretch of the frame
                let (inner, outer_k, inner_is_from) = match (ev.from, ev.to) {
                    (End::Frame(k), other) if !matches!(other, End::Frame(j) if j == k) => (other, k, false),
                    (other, End::Frame(k)) => (other, k, true),
                    _ => continue,
                };
                let ir = match inner {
                    End::Node(n) => rect(n),
                    End::Frame(j) => frame_rect(j),
                };
                let fr = frame_rect(outer_k);
                let gaps = [(ir.1 - fr.1, (0.0, -1.0)), (fr.0 + fr.2 - (ir.0 + ir.2), (1.0, 0.0)), (fr.1 + fr.3 - (ir.1 + ir.3), (0.0, 1.0)), (ir.0 - fr.0, (-1.0, 0.0))];
                let mut best = gaps[0];
                for g in gaps {
                    if g.0 < best.0 {
                        best = g;
                    }
                }
                let d = best.1;
                let (cx, cy) = (ir.0 + ir.2 / 2.0, ir.1 + ir.3 / 2.0);
                let a = (cx + d.0 * ir.2 / 2.0, cy + d.1 * ir.3 / 2.0);
                let b = (if d.0 == 0.0 { a.0 } else { fr.0 + if d.0 > 0.0 { fr.2 } else { 0.0 } }, if d.1 == 0.0 { a.1 } else { fr.1 + if d.1 > 0.0 { fr.3 } else { 0.0 } });
                let mut rt = vec![a, b];
                if !inner_is_from {
                    rt.reverse();
                }
                rt
            }
        };
        let _ = anchor_node;
        if route.len() < 2 {
            continue;
        }
        let sem = ev.e.semantic;
        let n = route.len();
        let mut markers = String::new();
        if let Some(d) = unit(route[n - 1], route[n - 2]) {
            let tip = route[n - 1];
            let nrm = (-d.1, d.0);
            match (ev.e.r#type, sem) {
                ("arrow_point", _) => {
                    let (a, b) = ((tip.0 + d.0 * 8.0 + nrm.0 * 4.0, tip.1 + d.1 * 8.0 + nrm.1 * 4.0), (tip.0 + d.0 * 8.0 - nrm.0 * 4.0, tip.1 + d.1 * 8.0 - nrm.1 * 4.0));
                    let _ = write!(markers, "<path class=\"marker\" d=\"M{},{}L{},{}L{},{}Z\" fill=\"{stroke}\" stroke=\"none\"/>", f(tip.0), f(tip.1), f(a.0), f(a.1), f(b.0), f(b.1));
                    route[n - 1] = (tip.0 + d.0 * 7.0, tip.1 + d.1 * 7.0);
                }
                ("arrow_cross", _) => {
                    let c = (tip.0 + d.0 * 4.5, tip.1 + d.1 * 4.5);
                    let _ = write!(markers, "<path class=\"marker\" d=\"M{},{}L{},{}M{},{}L{},{}\" stroke=\"{stroke}\" stroke-width=\"2\"/>", f(c.0 - 4.5), f(c.1 - 4.5), f(c.0 + 4.5), f(c.1 + 4.5), f(c.0 - 4.5), f(c.1 + 4.5), f(c.0 + 4.5), f(c.1 - 4.5));
                    route[n - 1] = c;
                }
                _ => {}
            }
        }
        o.push_str("<path class=\"edge\" d=\"");
        smooth(&mut o, &route, 5.0);
        let _ = write!(o, "\" fill=\"none\" stroke=\"{stroke}\" stroke-width=\"{sw}\" stroke-linecap=\"{}\"", if ev.e.stroke == "dotted" { "butt" } else { "round" });
        if ev.e.stroke == "dotted" {
            o.push_str(" stroke-dasharray=\"2\"");
        } else if let Some(d) = &ev.style.dash {
            let _ = write!(o, " stroke-dasharray=\"{d}\"");
        }
        o.push_str("/>");
        o.push_str(&markers);
        if let (Some(li), false) = (ev.lay, ev.lines.is_empty()) {
            if let Some(Some((lx, ly))) = lay.labels.get(li) {
                label_boxes.push((ei, (*lx, *ly), ledges[li].label.unwrap_or((0.0, 0.0))));
            }
        }
    }
    for (ei, (lx, ly), (lw, lh)) in label_boxes {
        let ev = &eviews[ei];
        let _ = write!(label_marks, "<g class=\"edgeLabel\"><rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"6\" fill=\"{}\" stroke=\"{}\"/>", f(lx), f(ly), f(lw), f(lh), look.label_bg, look.line);
        let ink = ev.style.color.as_deref().unwrap_or(&look.text);
        for (j, line) in ev.lines.iter().enumerate() {
            let _ = write!(label_marks, "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\" fill=\"{ink}\">", f(lx + lw / 2.0), f(ly + 4.0 + BASE + LH * j as f32));
            esc(line, &mut label_marks);
            label_marks.push_str("</text>");
        }
        label_marks.push_str("</g>");
    }
    o.push_str(&label_marks);

    // nodes
    for (i, v) in views.iter().enumerate() {
        let (x, y) = lay.pos[i];
        let (nw, nh) = (v.w, v.h);
        let (cx, cy) = (x + nw / 2.0, y + nh / 2.0);
        let fill = v.style.fill.as_deref().unwrap_or(&look.node_fill);
        let stroke = v.style.stroke.as_deref().unwrap_or(&look.node_stroke);
        let sw = v.style.stroke_width.as_deref().unwrap_or("1");
        let ink = v.style.color.as_deref().unwrap_or(&look.node_text);
        let paint = format!("fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"{sw}\"");
        let dash = v.style.dash.as_deref().map(|d| format!(" stroke-dasharray=\"{d}\"")).unwrap_or_default();
        let kind = match v.shape {
            None => "collapsed",
            Some(Shape::Rounded) => "task",
            Some(Shape::FrRect) => "tool",
            Some(Shape::LeanR) => "input",
            Some(Shape::Diam) => "decision",
            Some(Shape::LinDoc) => "refdoc",
            Some(Shape::Hex) => "action",
        };
        let _ = write!(o, "<g class=\"node af-kind-{kind}\" data-id=\"");
        esc(&v.id, &mut o);
        let _ = write!(o, "\" transform=\"translate({},{})\">", f(cx), f(cy));
        let (hx, hy) = (nw / 2.0, nh / 2.0);
        match v.shape {
            None => {
                let _ = write!(o, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"10\" {paint}{dash}/>", f(-hx), f(-hy), f(nw), f(nh));
                let sep = -hy + 8.0 + v.lines.len() as f32 * LH + 8.0;
                let _ = write!(o, "<line x1=\"{}\" y1=\"{}\" x2=\"{}\" y2=\"{}\" stroke=\"{stroke}\" stroke-opacity=\"0.5\" stroke-width=\"0.75\" stroke-dasharray=\"3, 3\"/>", f(-hx + 8.0), f(sep), f(hx - 8.0), f(sep));
                for dx in [-10.0, 0.0, 10.0] {
                    let _ = write!(o, "<circle cx=\"{}\" cy=\"{}\" r=\"2.5\" opacity=\"0.5\" fill=\"{stroke}\"/>", f(dx), f(sep + 10.0));
                }
            }
            Some(Shape::Rounded) => {
                let _ = write!(o, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" rx=\"5\" {paint}{dash}/>", f(-hx), f(-hy), f(nw), f(nh));
            }
            Some(Shape::FrRect) => {
                let _ = write!(o, "<rect x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\" {paint}{dash}/><path d=\"M{},{}L{},{}M{},{}L{},{}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" fill=\"none\"/>", f(-hx), f(-hy), f(nw), f(nh), f(-hx + 8.0), f(-hy), f(-hx + 8.0), f(hy), f(hx - 8.0), f(-hy), f(hx - 8.0), f(hy));
            }
            Some(s @ (Shape::LeanR | Shape::Hex | Shape::Diam)) => {
                let poly = outline(s, nw, nh).unwrap_or_default();
                let pts: Vec<String> = poly.iter().map(|p| format!("{},{}", f(p.0), f(p.1))).collect();
                let _ = write!(o, "<polygon points=\"{}\" {paint}{dash}/>", pts.join(" "));
            }
            Some(Shape::LinDoc) => {
                let base = hy - 10.0;
                let _ = write!(o, "<path d=\"M{},{}L{},{}L{},{}Q{},{} 0,{}Q{},{} {},{}Z\" {paint}{dash}/>", f(-hx), f(-hy), f(hx), f(-hy), f(hx), f(base), f(hx / 2.0), f(base - 12.0), f(base), f(-hx / 2.0), f(base + 12.0), f(-hx), f(base));
                // the bar, 8 px in, down to the wave
                let bx = -hx + 8.0;
                let t = (bx.abs() / hx).clamp(0.0, 1.0);
                let by = base + 2.0 * t * (1.0 - t) * 12.0;
                let _ = write!(o, "<path d=\"M{},{}L{},{}\" stroke=\"{stroke}\" stroke-width=\"{sw}\" fill=\"none\"/>", f(bx), f(-hy), f(bx), f(by));
            }
        }
        let n = v.lines.len() as f32;
        let top = v.dy - n * LH / 2.0;
        let top = if v.card { -hy + 8.0 } else { top };
        let _ = write!(o, "<text text-anchor=\"middle\" fill=\"{ink}\">");
        for (j, line) in v.lines.iter().enumerate() {
            let _ = write!(o, "<tspan x=\"0\" y=\"{}\">", f(top + BASE + LH * j as f32));
            esc(line, &mut o);
            o.push_str("</tspan>");
        }
        o.push_str("</text></g>");
    }
    let _ = tm;
    o.push_str("</g></svg>");
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_an_agentflow() {
        let r = render("agentflow TB\n  A[\"Data Source\"] --> B[\"Process\"]\n  B -.- C@{ shape: refdoc }\n  B --x D\n  E -- yes --> F\n  E@{ shape: decision }\n  flow team[\"Team\"]\n    G --> H\n  end\n  team --> A\n", "default", false).unwrap();
        assert!(r.svg.starts_with("<svg") && r.svg.ends_with("</svg>"));
        assert_eq!(r.svg.matches("class=\"node ").count(), 8);
        assert!(r.svg.contains("af-kind-decision") && r.svg.contains("af-kind-refdoc"));
        assert_eq!(r.svg.matches("class=\"cluster\"").count(), 1);
    }

    #[test]
    fn every_theme_draws() {
        for t in ["default", "forest", "dark", "neutral"] {
            assert!(render("agentflow\n  A --> B\n", t, true).is_ok());
        }
        assert!(render("agentflow\n  A --> B\n", "nope", true).is_err());
    }
}
