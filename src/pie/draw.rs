//! Pie charts as SVG, on Mermaid 13's canvas: 450 px square, the pie 185 px in radius at its
//! centre, a legend of 18 px swatches 22 px apart, the title above. Slices under 1% are not
//! drawn and the rest fill the circle, as in Mermaid.

use std::f32::consts::{PI, TAU};
use crate::clock::Instant;

use super::{Document, parse_with};
use crate::chartkit::svg::{self, Rendered, Tm, esc, num, plain};
use crate::chartkit::{cfg_num, cfg_str, merged_config};
use crate::look::Look;

const HEIGHT: f32 = 450.0;
const MARGIN: f32 = 40.0;
const RADIUS: f32 = HEIGHT / 2.0 - MARGIN;
const SWATCH: f32 = 18.0;
const ROW: f32 = SWATCH + 4.0;
const TEXT_X: f32 = SWATCH + 4.0;
const TEXT_Y: f32 = SWATCH - 4.0;
const TITLE_Y: f32 = (HEIGHT - 50.0) / 2.0;
const LEGEND_FONT: f32 = 17.0;
const SECTION_FONT: f32 = 17.0;
const TITLE_FONT: f32 = 25.0;
const MIN_PERCENT: f64 = 1.0;

fn one_line(s: &str) -> String {
    let p = plain(s);
    if p.contains('\n') { p.replace('\n', " ") } else { p.into_owned() }
}

/// `v` as JavaScript's `toFixed(0)` writes a percentage
fn percent(v: f64) -> String {
    format!("{}%", (v + 1e-9).round() as i64)
}

fn point(r: f32, a: f32) -> (f32, f32) {
    // angles run clockwise from 12 o'clock
    (r * (a - PI / 2.0).cos(), r * (a - PI / 2.0).sin())
}

fn slice_path(o: &mut String, a0: f32, a1: f32, inner: f32, outer: f32) {
    let da = (a1 - a0).abs();
    let xy = |o: &mut String, r: f32, a: f32| {
        let (x, y) = point(r, a);
        num(o, x);
        o.push(',');
        num(o, y);
    };
    let arc = |o: &mut String, r: f32, large: bool, sweep: bool, x: f32, y: f32| {
        o.push('A');
        num(o, r);
        o.push(',');
        num(o, r);
        let _ = std::fmt::Write::write_fmt(o, format_args!(" 0 {},{} ", u8::from(large), u8::from(sweep)));
        num(o, x);
        o.push(',');
        num(o, y);
    };
    if da > TAU - 1e-6 {
        // a whole circle: two half arcs
        for (r, sweep) in [(outer, true), (inner, false)] {
            if r <= 1e-6 {
                continue;
            }
            let (x, y) = point(r, a0);
            o.push('M');
            num(o, x);
            o.push(',');
            num(o, y);
            arc(o, r, true, sweep, -x, -y);
            arc(o, r, true, sweep, x, y);
        }
        o.push('Z');
        return;
    }
    o.push('M');
    xy(o, outer, a0);
    let (x, y) = point(outer, a1);
    arc(o, outer, da >= PI, true, x, y);
    if inner > 1e-6 {
        o.push('L');
        xy(o, inner, a1);
        let (x, y) = point(inner, a0);
        arc(o, inner, da >= PI, false, x, y);
    } else {
        o.push_str("L0,0");
    }
    o.push('Z');
}

/// parse and draw a Mermaid `pie` chart. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top; `fast` changes nothing
/// (a pie has no layout to trade).
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, usize::MAX)?;
    let cfg = merged_config(src);
    let t1 = Instant::now();
    let svg = draw(&doc, &look, &cfg);
    let t2 = Instant::now();
    let mut notes = Vec::new();
    if doc.sections.iter().any(|s| s.label.contains('\n')) || doc.title.as_deref().is_some_and(|t| t.contains('\n')) {
        notes.push("line breaks in labels are drawn as spaces".to_string());
    }
    let ms = |a: Instant, b: Instant| b.duration_since(a).as_secs_f64() * 1000.0;
    Ok(Rendered { svg, notes, phases: (ms(t0, t1), 0.0, ms(t1, t2)) })
}

fn draw(doc: &Document, look: &Look, cfg: &serde_json::Map<String, serde_json::Value>) -> String {
    let metrics = svg::metrics();
    let legend_tm = Tm::new(&metrics, LEGEND_FONT);
    let title_tm = Tm::new(&metrics, TITLE_FONT);
    let text_position = cfg_num(cfg, "pie", "textPosition").unwrap_or(0.75) as f32;
    let donut = cfg_num(cfg, "pie", "donutHole").filter(|v| *v > 0.0 && *v <= 0.9).unwrap_or(0.0) as f32;
    let position = cfg_str(cfg, "pie", "legendPosition").filter(|p| matches!(*p, "top" | "bottom" | "left" | "right" | "center")).unwrap_or("right");

    // legend rows and their widths
    let rows: Vec<String> = doc
        .sections
        .iter()
        .map(|s| {
            let label = one_line(if s.markdown && s.label.len() >= 2 { &s.label[1..s.label.len() - 1] } else { &s.label });
            if doc.show_data { format!("{label} [{}]", fmt_value(s.value)) } else { label }
        })
        .collect();
    let longest = rows.iter().map(|r| legend_tm.w(r)).fold(0.0, f32::max);
    let middle = HEIGHT / 2.0;
    // a legend taller than the canvas breaks into columns (except over the pie)
    let per_col = if position == "center" { usize::MAX } else { ((HEIGHT / ROW) as usize).max(1) };
    let columns = rows.len().div_ceil(per_col).max(1);
    let total = rows.len().min(per_col) as f32 * ROW;
    let column_pitch = TEXT_X + longest + ROW;
    let spread = (columns - 1) as f32 * column_pitch;

    // where the legend goes, and how far the pie moves (Mermaid's pieRenderer)
    let centred = -(spread + longest) / 2.0 - TEXT_X;
    let side = HEIGHT + MARGIN + TEXT_X + longest + spread;
    let (row_x, row_y, shift, chart_w, chart_h) = match position {
        "center" => (centred, -total / 2.0, (0.0, 0.0), HEIGHT + MARGIN, HEIGHT),
        "top" => (centred, -RADIUS, (0.0, total + ROW), HEIGHT + MARGIN, HEIGHT + total),
        "bottom" => (centred, RADIUS + ROW, (0.0, 0.0), HEIGHT + MARGIN, HEIGHT + total),
        "left" => (-RADIUS - TEXT_X, -total / 2.0, (longest + TEXT_X + spread, 0.0), side, HEIGHT),
        _ => (12.0 * SWATCH, -total / 2.0, (0.0, 0.0), side, HEIGHT),
    };
    let (cx, cy) = (middle + shift.0, middle + shift.1);

    let title = doc.title.as_deref().map(one_line);
    let title_w = title.as_deref().map_or(0.0, |t| title_tm.w(t));
    let title_x = if columns > 1 { cx } else { middle };
    // the view box: Mermaid's canvas, grown to hold everything that is drawn
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (0.0f32, chart_w, 0.0f32, chart_h);
    let mut grow = |x0: f32, y0: f32, x1: f32, y1: f32| {
        min_x = min_x.min(x0);
        max_x = max_x.max(x1);
        min_y = min_y.min(y0);
        max_y = max_y.max(y1);
    };
    grow(cx - RADIUS - 2.0, cy - RADIUS - 2.0, cx + RADIUS + 2.0, cy + RADIUS + 2.0);
    if !rows.is_empty() {
        grow(middle + row_x, middle + row_y, middle + row_x + spread + TEXT_X + longest, middle + row_y + total);
    }
    if title.is_some() {
        grow(title_x - title_w / 2.0, middle - TITLE_Y - TITLE_FONT, title_x + title_w / 2.0, middle - TITLE_Y + TITLE_FONT * 0.35);
    }
    let (w, h) = (max_x - min_x, max_y - min_y);

    let mut o = String::with_capacity(1024 + doc.sections.len() * 420);
    svg::open(&mut o, min_x, min_y, w, h, &look.font, SECTION_FONT, &look.bg, &doc.acc_title, &doc.acc_descr, "pie");
    o.push_str("<g transform=\"translate(");
    num(&mut o, cx);
    o.push(',');
    num(&mut o, cy);
    o.push_str(")\">");
    o.push_str("<circle cx=\"0\" cy=\"0\" r=\"");
    num(&mut o, RADIUS + 1.0);
    o.push_str("\" fill=\"none\" stroke=\"");
    o.push_str(&look.line);
    o.push_str("\" stroke-width=\"2\"/>");

    // slices under 1% are left out; the others share the circle
    let sum: f64 = doc.sections.iter().map(|s| s.value).sum::<f64>();
    let (unit, sum) = if sum.is_finite() { (1.0, sum) } else {
        let m = doc.sections.iter().map(|s| s.value).fold(0.0, f64::max);
        (m, doc.sections.iter().map(|s| s.value / m).sum())
    };
    let share = |v: f64| if sum > 0.0 { v / unit / sum * 100.0 } else { 0.0 };
    let shown: Vec<usize> = (0..doc.sections.len()).filter(|&i| share(doc.sections[i].value) >= MIN_PERCENT).collect();
    let shown_sum: f64 = shown.iter().map(|&i| doc.sections[i].value / unit).sum();
    let k = if shown_sum > 0.0 { f64::from(TAU) / shown_sum } else { 0.0 };
    let mut a0 = 0.0f64;
    let mut labels = String::new();
    let inner = donut * RADIUS;
    let text_r = RADIUS * text_position;
    for &i in &shown {
        let s = &doc.sections[i];
        let a1 = a0 + s.value / unit * k;
        let fill = look.series(i);
        o.push_str("<path d=\"");
        slice_path(&mut o, a0 as f32, a1 as f32, inner, RADIUS);
        o.push_str("\" fill=\"");
        o.push_str(&fill);
        o.push_str("\" stroke=\"");
        o.push_str(&look.bg);
        o.push_str("\" stroke-width=\"2\"/>");
        let mid = ((a0 + a1) / 2.0) as f32;
        let (x, y) = point(text_r, mid);
        let ink = look.on(&fill);
        svg::text(&mut labels, x, y, &ink, "middle", "", &percent(share(s.value)));
        a0 = a1;
    }
    o.push_str(&labels);
    o.push_str("</g>");

    if let Some(t) = &title {
        svg::text(&mut o, title_x, middle - TITLE_Y, &look.text, "middle", &format!("font-size=\"{TITLE_FONT}\""), t);
    }
    for (i, row) in rows.iter().enumerate() {
        let (col, at) = (i / per_col, i % per_col);
        let x = middle + row_x + col as f32 * column_pitch;
        let ry = middle + row_y + at as f32 * ROW;
        o.push_str("<rect x=\"");
        num(&mut o, x);
        o.push_str("\" y=\"");
        num(&mut o, ry);
        o.push_str("\" width=\"18\" height=\"18\" fill=\"");
        o.push_str(&look.series(i));
        o.push_str("\"/>");
        svg::text(&mut o, x + TEXT_X, ry + TEXT_Y, &look.text, "start", "", row);
    }
    o.push_str("</svg>");
    let _ = esc;
    o
}

/// a value as JavaScript writes a number
fn fmt_value(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e21 { format!("{}", v as i128) } else { format!("{v}") }
}
