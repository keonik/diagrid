//! Radar charts as SVG, laid out as Mermaid 13 does (`packages/diagram-radar/src/layout`): a
//! 600 px square with 50 px margins, rings of `ticks` circles or polygons, one spoke per axis
//! clockwise from the top, curves as filled shapes (rounded splines on a circle graticule), the
//! legend at the top right and the title above.

use std::f32::consts::{FRAC_PI_2, TAU};
use crate::clock::Instant;

use super::{Document, parse_with};
use crate::chartkit::svg::{self, Rendered, Tm, num, plain};
use crate::chartkit::{cfg_num, merged_config};
use crate::look::{Look, mix};

const LABEL_PAD: f32 = 4.0;
const ANCHOR_THRESHOLD: f32 = 0.01;
const LEGEND_ROW: f32 = 20.0;
const LEGEND_TEXT_GAP: f32 = 4.0;
const LEGEND_FACTOR: f32 = 0.75;
const LEGEND_LABEL_GAP: f32 = 4.0;
const TITLE_LABEL_GAP: f32 = 4.0;
const FONT: f32 = 12.0;
const TITLE_FONT: f32 = 16.0;
const SWATCH: f32 = 12.0;
const LH: f32 = 1.149;

fn one_line(s: &str) -> String {
    let p = plain(s);
    if p.contains('\n') { p.replace('\n', " ") } else { p.into_owned() }
}

#[derive(Clone, Copy)]
struct R {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

fn meets(a: R, b: R) -> bool {
    a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
}

/// the share of the radius a value takes between `min` and `max`
fn relative_radius(v: f64, min: f64, max: f64, radius: f32) -> f32 {
    if !(max > min || max < min) {
        return 0.0;
    }
    let (lo, hi) = (min.min(max), min.max(max));
    let clipped = v.max(lo).min(hi);
    if clipped == max {
        return radius;
    }
    if clipped == min {
        return 0.0;
    }
    let share = (clipped - min) / (max - min);
    if share.is_finite() { radius * share as f32 } else { 0.0 }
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
    let size = |k: &str, d: f32| -> f32 { cfg_num(cfgm, "radar", k).filter(|v| *v >= 0.0 && *v <= 1e5).map_or(d, |v| v as f32) };
    let (w, h) = (size("width", 600.0), size("height", 600.0));
    let (mt, mr, mb, ml) = (size("marginTop", 50.0), size("marginRight", 50.0), size("marginBottom", 50.0), size("marginLeft", 50.0));
    let axis_scale = size("axisScaleFactor", 1.0);
    let label_factor = size("axisLabelFactor", 1.05);
    let tension = cfg_num(cfgm, "radar", "curveTension").filter(|v| v.is_finite()).unwrap_or(0.17) as f32;
    let metrics = svg::metrics();
    let (axis_tm, title_tm) = (Tm::new(&metrics, FONT), Tm::new(&metrics, TITLE_FONT));

    let n = doc.axes.len();
    let (cx, cy) = (ml + w / 2.0, mt + h / 2.0);
    let radius = w.min(h) / 2.0;
    let angle = |i: usize| TAU * i as f32 / n as f32 - FRAC_PI_2;
    let toward = |a: f32, r: f32| (cx + r * a.cos(), cy + r * a.sin());
    let polygon = doc.options.graticule == "polygon";
    let ticks = if doc.options.ticks.is_finite() && doc.options.ticks > 0.0 { doc.options.ticks as f32 } else { 0.0 };

    let (mut x0, mut y0, mut x1, mut y1) = (0.0f32, 0.0f32, w + ml + mr, h + mt + mb);
    let mut grow = |x: f32, y: f32| {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    };

    let mut body = String::with_capacity(2048 + doc.curves.len() * 400);
    let ring_col = mix(&look.line, &look.bg, 0.45);
    let ring_fill = &look.line;
    // rings
    if !(polygon && n == 0) {
        for k in 1..=(ticks.ceil() as usize) {
            let r = radius * k as f32 / ticks;
            if !polygon {
                body.push_str("<circle cx=\"");
                num(&mut body, cx);
                body.push_str("\" cy=\"");
                num(&mut body, cy);
                body.push_str("\" r=\"");
                num(&mut body, r);
                body.push('"');
                grow(cx - r - 0.5, cy - r - 0.5);
                grow(cx + r + 0.5, cy + r + 0.5);
            } else {
                body.push_str("<polygon points=\"");
                for i in 0..n {
                    let (x, y) = toward(angle(i), r);
                    if i > 0 {
                        body.push(' ');
                    }
                    num(&mut body, x);
                    body.push(',');
                    num(&mut body, y);
                    grow(x, y);
                }
                body.push('"');
            }
            body.push_str(" fill=\"");
            body.push_str(ring_fill);
            body.push_str("\" fill-opacity=\"0.06\" stroke=\"");
            body.push_str(&ring_col);
            body.push_str("\" stroke-width=\"1\"/>");
        }
    }
    // spokes and their labels
    let axis_len = radius * axis_scale;
    let label_r = radius * label_factor + LABEL_PAD;
    let mut label_rects: Vec<R> = Vec::with_capacity(n);
    let mut labels = String::new();
    for (i, a) in doc.axes.iter().enumerate() {
        let ang = angle(i);
        let (ex, ey) = toward(ang, axis_len);
        body.push_str("<line x1=\"");
        num(&mut body, cx);
        body.push_str("\" y1=\"");
        num(&mut body, cy);
        body.push_str("\" x2=\"");
        num(&mut body, ex);
        body.push_str("\" y2=\"");
        num(&mut body, ey);
        body.push_str("\" stroke=\"");
        body.push_str(&look.line);
        body.push_str("\" stroke-width=\"2\"/>");
        let (ax, ay) = toward(ang, label_r);
        let text = one_line(if a.markdown && a.label.len() >= 2 { &a.label[1..a.label.len() - 1] } else { &a.label });
        let tw = axis_tm.w(&text);
        let th = FONT * LH;
        let (c, s) = (ang.cos(), ang.sin());
        let anchor = if c > ANCHOR_THRESHOLD { "start" } else if c < -ANCHOR_THRESHOLD { "end" } else { "middle" };
        let (top, base) = if s > ANCHOR_THRESHOLD { (ay, ay + FONT * 0.8) } else if s < -ANCHOR_THRESHOLD { (ay - FONT * 0.8 - (th - FONT * LH), ay) } else { (ay - th / 2.0, ay + FONT * 0.35) };
        let left = ax - tw * match anchor { "start" => 0.0, "middle" => 0.5, _ => 1.0 };
        let top = if s < -ANCHOR_THRESHOLD { base - FONT * 0.8 } else { top };
        label_rects.push(R { x: left, y: top, w: tw, h: th });
        grow(left, top - FONT * 0.12);
        grow(left + tw, top + th);
        svg::text(&mut labels, ax, base, &look.text, anchor, &format!("font-size=\"{FONT}\""), &text);
        grow(ex, ey);
    }
    body.push_str(&labels);

    // curves
    let min = doc.options.min;
    let max = doc.options.max.unwrap_or_else(|| {
        let m = doc.curves.iter().flat_map(|c| c.entries.iter()).map(|e| e.value).fold(f64::NEG_INFINITY, f64::max);
        if m == f64::NEG_INFINITY { 0.0 } else { m }
    });
    let mut skipped = 0;
    for (ci, c) in doc.curves.iter().enumerate() {
        if n == 0 || c.entries.len() != n {
            skipped += 1;
            continue;
        }
        let col = look.series(ci);
        let pts: Vec<(f32, f32)> = c.entries.iter().enumerate().map(|(i, e)| toward(angle(i), relative_radius(e.value, min, max, radius))).collect();
        for p in &pts {
            grow(p.0, p.1);
        }
        if polygon {
            body.push_str("<polygon points=\"");
            for (i, p) in pts.iter().enumerate() {
                if i > 0 {
                    body.push(' ');
                }
                num(&mut body, p.0);
                body.push(',');
                num(&mut body, p.1);
            }
            body.push('"');
        } else {
            body.push_str("<path d=\"M");
            num(&mut body, pts[0].0);
            body.push(',');
            num(&mut body, pts[0].1);
            for i in 0..n {
                let at = |k: isize| pts[(k.rem_euclid(n as isize)) as usize];
                let (p0, p1, p2, p3) = (at(i as isize - 1), at(i as isize), at(i as isize + 1), at(i as isize + 2));
                let c1 = (p1.0 + (p2.0 - p0.0) * tension, p1.1 + (p2.1 - p0.1) * tension);
                let c2 = (p2.0 - (p3.0 - p1.0) * tension, p2.1 - (p3.1 - p1.1) * tension);
                body.push_str("C");
                for (k, (x, y)) in [c1, c2, p2].iter().enumerate() {
                    if k > 0 {
                        body.push(' ');
                    }
                    num(&mut body, *x);
                    body.push(',');
                    num(&mut body, *y);
                    grow(*x, *y);
                }
            }
            body.push_str("Z\"");
        }
        body.push_str(" fill=\"");
        body.push_str(&col);
        body.push_str("\" fill-opacity=\"0.5\" stroke=\"");
        body.push_str(&col);
        body.push_str("\" stroke-width=\"2\" stroke-linejoin=\"round\"/>");
    }
    if skipped > 0 {
        notes.push(format!("{skipped} curve(s) not drawn: a curve needs one value per axis"));
    }

    // legend, moved right of any axis label it meets
    if doc.options.show_legend && !doc.curves.is_empty() {
        let mut x = cx + LEGEND_FACTOR * (w / 2.0 + mr);
        let y_top = cy - LEGEND_FACTOR * (h / 2.0 + mt);
        let texts: Vec<String> = doc.curves.iter().map(|c| one_line(if c.markdown && c.label.len() >= 2 { &c.label[1..c.label.len() - 1] } else { &c.label })).collect();
        // bounded: each pass moves the legend past one more label
        for _ in 0..=n {
            let mut right = f32::NEG_INFINITY;
            for (i, t) in texts.iter().enumerate() {
                let y = y_top + i as f32 * LEGEND_ROW;
                let sw = R { x, y, w: SWATCH, h: SWATCH };
                let lb = R { x: x + SWATCH + LEGEND_TEXT_GAP, y, w: axis_tm.w(t), h: FONT * LH };
                for l in &label_rects {
                    if meets(sw, *l) || meets(lb, *l) {
                        right = right.max(l.x + l.w);
                    }
                }
            }
            if right == f32::NEG_INFINITY {
                break;
            }
            x = right + LEGEND_LABEL_GAP;
        }
        for (i, t) in texts.iter().enumerate() {
            let y = y_top + i as f32 * LEGEND_ROW;
            let col = look.series(i);
            body.push_str("<rect x=\"");
            num(&mut body, x);
            body.push_str("\" y=\"");
            num(&mut body, y);
            body.push_str("\" width=\"12\" height=\"12\" fill=\"");
            body.push_str(&col);
            body.push_str("\" fill-opacity=\"0.5\" stroke=\"");
            body.push_str(&col);
            body.push_str("\"/>");
            let tx = x + SWATCH + LEGEND_TEXT_GAP;
            svg::text(&mut body, tx, y + FONT * 0.8, &look.text, "start", &format!("font-size=\"{FONT}\""), t);
            grow(x, y);
            grow(tx + axis_tm.w(t), y + FONT * LH);
        }
    }

    // title
    if let Some(t) = doc.title.as_deref().filter(|t| !t.is_empty()) {
        let text = one_line(t);
        let (tw, th) = (title_tm.w(&text), TITLE_FONT * LH);
        let mut top = 0.0f32;
        let mut r = R { x: cx - tw / 2.0, y: top, w: tw, h: th };
        for _ in 0..=n {
            match label_rects.iter().find(|l| meets(r, **l)) {
                Some(l) => {
                    top = l.y - TITLE_LABEL_GAP - th;
                    r.y = top;
                }
                None => break,
            }
        }
        svg::text(&mut body, cx, top + TITLE_FONT * 0.8, &look.text, "middle", &format!("font-size=\"{TITLE_FONT}\""), &text);
        grow(r.x, top - 1.0);
        grow(r.x + tw, top + th);
    }

    let (vx, vy) = (x0.floor(), y0.floor());
    let (vw, vh) = ((x1.ceil() - vx).max(1.0), (y1.ceil() - vy).max(1.0));
    let mut o = String::with_capacity(body.len() + 512);
    svg::open(&mut o, vx, vy, vw, vh, &look.font, FONT, &look.bg, &doc.acc_title, &doc.acc_descr, "radar");
    o.push_str(&body);
    o.push_str("</svg>");
    o
}
