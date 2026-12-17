//! Quadrant charts as SVG, laid out as Mermaid 13 does (`quadrantBuilder`): a 500 px square
//! chart, the title above, the quadrants tiling a square inset by the axis labels, the points
//! placed by their coordinates, the x axis below the square once there is a point.

use crate::clock::Instant;

use super::{Document, Text, parse_with};
use crate::chartkit::svg::{self, Rendered, Tm, esc, num, plain};
use crate::chartkit::{cfg_num, cfg_str, merged_config};
use crate::look::{Look, mix, readable};

struct Cfg {
    w: f32,
    h: f32,
    title_font: f32,
    title_pad: f32,
    quad_pad: f32,
    x_pad: f32,
    y_pad: f32,
    x_font: f32,
    y_font: f32,
    quad_font: f32,
    quad_top: f32,
    point_pad: f32,
    point_font: f32,
    point_r: f32,
    x_top: bool,
    y_left: bool,
    internal: f32,
    external: f32,
}

fn config(cfg: &serde_json::Map<String, serde_json::Value>, notes: &mut Vec<String>) -> Cfg {
    let mut n = |k: &str, d: f32| -> f32 {
        match cfg.get("quadrantChart").and_then(|s| s.get(k)) {
            None => d,
            Some(v) => match v.as_f64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok())) {
                Some(x) if x.is_finite() && x >= 0.0 && x <= 1e5 => x as f32,
                _ => {
                    notes.push(format!("quadrantChart.{k} is not a size; using {d}"));
                    d
                }
            },
        }
    };
    let _ = cfg_num;
    Cfg {
        w: n("chartWidth", 500.0),
        h: n("chartHeight", 500.0),
        title_font: n("titleFontSize", 20.0),
        title_pad: n("titlePadding", 10.0),
        quad_pad: n("quadrantPadding", 5.0),
        x_pad: n("xAxisLabelPadding", 5.0),
        y_pad: n("yAxisLabelPadding", 5.0),
        x_font: n("xAxisLabelFontSize", 16.0),
        y_font: n("yAxisLabelFontSize", 16.0),
        quad_font: n("quadrantLabelFontSize", 16.0),
        quad_top: n("quadrantTextTopPadding", 5.0),
        point_pad: n("pointTextPadding", 5.0),
        point_font: n("pointLabelFontSize", 12.0),
        point_r: n("pointRadius", 5.0),
        x_top: cfg_str(cfg, "quadrantChart", "xAxisPosition") != Some("bottom"),
        y_left: cfg_str(cfg, "quadrantChart", "yAxisPosition") != Some("right"),
        internal: n("quadrantInternalBorderStrokeWidth", 1.0),
        external: n("quadrantExternalBorderStrokeWidth", 2.0),
    }
}

/// a label as lines: `<br>` breaks, then words wrapped to `wrap` px
fn lines(text: &str, tm: &Tm, wrap: f32) -> Vec<String> {
    let p = plain(text);
    let mut out = Vec::new();
    for l in p.split('\n') {
        if !wrap.is_finite() || tm.w(l) <= wrap {
            out.push(l.to_string());
            continue;
        }
        let mut cur = String::new();
        for word in l.split(' ') {
            let t = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
            if !cur.is_empty() && tm.w(&t) > wrap {
                out.push(std::mem::take(&mut cur));
                cur = word.to_string();
            } else {
                cur = t;
            }
        }
        out.push(cur);
    }
    out
}

struct Label {
    x: f32,
    y: f32,
    size: f32,
    middle: bool,
    hanging_top: bool,
    rotate: bool,
    lines: Vec<String>,
    w: f32,
    lift: f32,
    fill: String,
}

impl Label {
    fn height(&self) -> f32 {
        self.lines.len() as f32 * self.size * 1.15
    }
}

struct Box4 {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Box4 {
    fn put(&mut self, x: f32, y: f32) {
        self.x0 = self.x0.min(x);
        self.y0 = self.y0.min(y);
        self.x1 = self.x1.max(x);
        self.y1 = self.y1.max(y);
    }
}

fn coordinate(s: &str) -> Option<f32> {
    let t = s.trim();
    let v: f64 = if t.is_empty() { return None } else if let Some(h) = t.strip_prefix("0x").or_else(|| t.strip_prefix("0X")) { i64::from_str_radix(h, 16).ok()? as f64 } else { t.parse().ok()? };
    (0.0..=1.0).contains(&v).then_some(v as f32)
}

fn hex(c: &str) -> String {
    if c.starts_with('#') { c.to_string() } else { format!("#{c}") }
}

pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, usize::MAX)?;
    let cfg = merged_config(src);
    let t1 = Instant::now();
    let mut notes = Vec::new();
    let svg = draw(&doc, &look, &cfg, &mut notes);
    let t2 = Instant::now();
    let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.0;
    Ok(Rendered { svg, notes, phases: (ms(t0, t1), 0.0, ms(t1, t2)) })
}

fn draw(doc: &Document, look: &Look, cfgm: &serde_json::Map<String, serde_json::Value>, notes: &mut Vec<String>) -> String {
    let c = config(cfgm, notes);
    let metrics = svg::metrics();
    let shown = |t: &Option<Text>| t.as_ref().is_some_and(|t| !t.text.is_empty());
    let has_points = !doc.points.is_empty();
    let ax = doc.x_axis.as_ref();
    let ay = doc.y_axis.as_ref();
    let show_x = ax.is_some_and(|a| shown(&a.start) || shown(&a.end));
    let show_y = ay.is_some_and(|a| shown(&a.start) || shown(&a.end));
    let title = doc.title.as_deref().unwrap_or("");
    let show_title = !title.is_empty();
    // the x axis moves below the square once there is a point
    let x_top = if has_points { false } else { c.x_top };

    let x_space = if show_x { c.x_pad * 2.0 + c.x_font } else { 0.0 };
    let y_space = if show_y { c.y_pad * 2.0 + c.y_font } else { 0.0 };
    let title_space = if show_title { c.title_font + c.title_pad * 2.0 } else { 0.0 };
    let (xt, xb) = if x_top { (x_space, 0.0) } else { (0.0, x_space) };
    let (yl, yr) = if c.y_left { (y_space, 0.0) } else { (0.0, y_space) };
    let sl = c.quad_pad + yl;
    let st = c.quad_pad + xt + title_space;
    let sw = (c.w - c.quad_pad * 2.0 - yl - yr).max(0.0);
    let sh = (c.h - c.quad_pad * 2.0 - xt - xb - title_space).max(0.0);
    let (hw, hh) = (sw / 2.0, sh / 2.0);

    let tm = |size: f32| Tm::new(&metrics, size);
    let mut labels: Vec<Label> = Vec::new();
    let text_fill = &look.text;

    // quadrant fills: a soft tint of one series colour each, so the four read apart on any canvas
    let tint = [0usize, 1, 2, 3].map(|i| mix(&look.series([2, 0, 1, 3][i]), &look.bg, if look.dark { 0.24 } else { 0.18 }));
    let corners = [(sl + hw, st), (sl, st), (sl, st + hh), (sl + hw, st + hh)];
    let mut quads = String::new();
    for (i, (x, y)) in corners.iter().enumerate() {
        quads.push_str("<rect x=\"");
        num(&mut quads, *x);
        quads.push_str("\" y=\"");
        num(&mut quads, *y);
        quads.push_str("\" width=\"");
        num(&mut quads, hw);
        quads.push_str("\" height=\"");
        num(&mut quads, hh);
        quads.push_str("\" fill=\"");
        quads.push_str(&tint[i]);
        quads.push_str("\"/>");
        if let Some(t) = &doc.quadrants[i] {
            if !t.text.is_empty() {
                let t16 = tm(c.quad_font);
                let ls = lines(&t.text, &t16, hw * 0.9);
                let w = ls.iter().map(|l| t16.w(l)).fold(0.0, f32::max);
                labels.push(Label { x: x + hw / 2.0, y: if has_points { y + c.quad_top } else { y + hh / 2.0 }, size: c.quad_font, middle: true, hanging_top: has_points, rotate: false, lines: ls, w, lift: 0.0, fill: readable(text_fill, &tint[i], 4.5) });
            }
        }
    }

    // axis labels
    let mut top_extra = 0.0f32;
    if let Some(a) = ax {
        let two = shown(&a.end);
        let wrap = (if two { hw } else { sw }) * 0.9;
        let y = if x_top { c.x_pad + title_space } else { c.x_pad + st + sh + c.quad_pad };
        let t = tm(c.x_font);
        for (label, from) in [(&a.start, sl), (&a.end, sl + hw)] {
            let Some(l) = label.as_ref().filter(|l| !l.text.is_empty()) else { continue };
            let ls = lines(&l.text, &t, wrap);
            let w = ls.iter().map(|l| t.w(l)).fold(0.0, f32::max);
            let lift = if x_top { (ls.len() as f32 - 1.0) * c.x_font * 1.15 } else { 0.0 };
            top_extra = top_extra.max(lift);
            labels.push(Label { x: from + if two { hw / 2.0 } else { 0.0 }, y, size: c.x_font, middle: two, hanging_top: true, rotate: false, lines: ls, w, lift, fill: text_fill.clone() });
        }
    }
    if let Some(a) = ay {
        let two = shown(&a.end);
        let wrap = (if two { hh } else { sh }) * 0.9;
        let x = if c.y_left { c.y_pad } else { c.y_pad + sl + sw + c.quad_pad };
        let t = tm(c.y_font);
        for (label, from) in [(&a.start, st + sh), (&a.end, st + hh)] {
            let Some(l) = label.as_ref().filter(|l| !l.text.is_empty()) else { continue };
            let ls = lines(&l.text, &t, wrap);
            let w = ls.iter().map(|l| t.w(l)).fold(0.0, f32::max);
            let lift = if c.y_left { (ls.len() as f32 - 1.0) * c.y_font * 1.15 } else { 0.0 };
            labels.push(Label { x, y: from - if two { hh / 2.0 } else { 0.0 }, size: c.y_font, middle: two, hanging_top: true, rotate: true, lines: ls, w, lift, fill: text_fill.clone() });
        }
    }
    if show_title {
        let t = tm(c.title_font);
        let ls = lines(title, &t, f32::INFINITY);
        let w = ls.iter().map(|l| t.w(l)).fold(0.0, f32::max);
        let lift = (ls.len() as f32 - 1.0) * c.title_font * 1.15 + top_extra;
        labels.push(Label { x: c.w / 2.0, y: c.title_pad, size: c.title_font, middle: true, hanging_top: true, rotate: false, lines: ls, w, lift, fill: text_fill.clone() });
    }

    // points
    struct Dot {
        cx: f32,
        cy: f32,
        r: f32,
        fill: String,
        stroke: Option<String>,
        sw: f32,
    }
    let mut dots: Vec<Dot> = Vec::new();
    let mut skipped = 0;
    let pt = tm(c.point_font);
    for p in &doc.points {
        let (Some(tx), Some(ty)) = (coordinate(&p.x), coordinate(&p.y)) else {
            skipped += 1;
            continue;
        };
        let cls = p.class_name.as_ref().and_then(|n| doc.classes.iter().find(|(k, _)| k == n)).map(|(_, c)| &c.styles);
        let radius = p.styles.radius.or(cls.and_then(|c| c.radius)).map_or(c.point_r, |r| r as f32);
        let fill = p.styles.color.as_ref().or(cls.and_then(|c| c.color.as_ref())).map_or_else(|| look.series(0), |f| hex(f));
        let stroke = p.styles.stroke_color.as_ref().or(cls.and_then(|c| c.stroke_color.as_ref())).map(|s| hex(s));
        let sw_px = p.styles.stroke_width.or(cls.and_then(|c| c.stroke_width)).map_or(0.0, |w| w as f32);
        let cx = sl + tx * sw;
        let cy = st + sh - ty * sh;
        let ls = lines(&p.label.text, &pt, f32::INFINITY);
        let w = ls.iter().map(|l| pt.w(l)).fold(0.0, f32::max);
        labels.push(Label { x: cx, y: cy + c.point_pad, size: c.point_font, middle: true, hanging_top: true, rotate: false, lines: ls, w, lift: 0.0, fill: text_fill.clone() });
        dots.push(Dot { cx, cy, r: radius, fill, stroke, sw: sw_px });
    }
    if skipped > 0 {
        notes.push(format!("{skipped} point(s) left out: their coordinates are not numbers from 0 to 1"));
    }

    // the view box: the chart, grown over what is drawn past it
    let mut bx = Box4 { x0: 0.0, y0: 0.0, x1: c.w, y1: c.h };
    for d in &dots {
        let r = d.r + if d.stroke.is_some() { d.sw / 2.0 } else { 0.0 };
        bx.put(d.cx - r, d.cy - r);
        bx.put(d.cx + r, d.cy + r);
    }
    // the square's outline, which overhangs its lines by half their stroke
    let hs = c.external / 2.0;
    bx.put(sl - hs, st - hs);
    bx.put(sl + sw + hs, st + sh + hs);
    for l in &labels {
        // glyphs rise a little above the line's box
        let (x0, y0) = (if l.middle { -l.w / 2.0 } else { 0.0 }, -l.lift - l.size * 0.12 + if l.hanging_top { 0.0 } else { -l.height() / 2.0 });
        for (px, py) in [(x0, y0), (x0 + l.w, y0), (x0, y0 + l.height()), (x0 + l.w, y0 + l.height())] {
            if l.rotate {
                bx.put(l.x + py, l.y - px);
            } else {
                bx.put(l.x + px, l.y + py);
            }
        }
    }
    let (vx, vy) = (bx.x0.floor(), bx.y0.floor());
    let (vw, vh) = ((bx.x1.ceil() - vx).max(1.0), (bx.y1.ceil() - vy).max(1.0));

    let mut o = String::with_capacity(2048 + doc.points.len() * 300);
    svg::open(&mut o, vx, vy, vw, vh, &look.font, 16.0, &look.bg, &doc.acc_title, &doc.acc_descr, "quadrantChart");
    o.push_str(&quads);
    // the borders: four outer lines overhanging by half their stroke, two inner
    let half = c.external / 2.0;
    let (right, bottom, mx, my) = (sl + sw, st + sh, sl + sw / 2.0, st + sh / 2.0);
    let line = |o: &mut String, x1: f32, y1: f32, x2: f32, y2: f32, w: f32, col: &str| {
        for (k, v) in [("x1", x1), ("y1", y1), ("x2", x2), ("y2", y2)] {
            o.push_str(if k == "x1" { "<line " } else { " " });
            o.push_str(k);
            o.push_str("=\"");
            num(o, v);
            o.push('"');
        }
        o.push_str(" stroke=\"");
        o.push_str(col);
        o.push_str("\" stroke-width=\"");
        num(o, w);
        o.push_str("\"/>");
    };
    for (x1, y1, x2, y2) in [(sl - half, st, right + half, st), (right, st + half, right, bottom - half), (sl - half, bottom, right + half, bottom), (sl, st + half, sl, bottom - half)] {
        line(&mut o, x1, y1, x2, y2, c.external, &look.node_stroke);
    }
    line(&mut o, mx, st + half, mx, bottom - half, c.internal, &look.node_stroke);
    line(&mut o, sl + half, my, right - half, my, c.internal, &look.node_stroke);
    // points, the last first so that the first is on top
    for d in dots.iter().rev() {
        o.push_str("<circle cx=\"");
        num(&mut o, d.cx);
        o.push_str("\" cy=\"");
        num(&mut o, d.cy);
        o.push_str("\" r=\"");
        num(&mut o, d.r);
        o.push_str("\" fill=\"");
        o.push_str(&d.fill);
        o.push_str("\" stroke=\"");
        o.push_str(d.stroke.as_deref().unwrap_or(&look.bg));
        o.push_str("\" stroke-width=\"");
        num(&mut o, if d.stroke.is_some() { d.sw } else { 1.5 });
        o.push_str("\"/>");
    }
    for l in &labels {
        let lh = l.size * 1.15;
        let top = -l.lift + if l.hanging_top { 0.0 } else { -l.height() / 2.0 };
        o.push_str("<text fill=\"");
        o.push_str(&l.fill);
        o.push_str("\" font-size=\"");
        num(&mut o, l.size);
        o.push('"');
        if l.middle {
            o.push_str(" text-anchor=\"middle\"");
        }
        o.push_str(" transform=\"translate(");
        num(&mut o, l.x);
        o.push(',');
        num(&mut o, l.y);
        o.push(')');
        if l.rotate {
            o.push_str(" rotate(-90)");
        }
        o.push_str("\">");
        for (k, line) in l.lines.iter().enumerate() {
            o.push_str("<tspan x=\"0\" y=\"");
            num(&mut o, top + k as f32 * lh + l.size * 0.8);
            o.push_str("\">");
            esc(line, &mut o);
            o.push_str("</tspan>");
        }
        o.push_str("</text>");
    }
    o.push_str("</svg>");
    o
}
