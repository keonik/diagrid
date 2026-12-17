//! Event models end to end: Mermaid text -> model -> lanes, boxes and relations -> SVG.
//!
//! The picture follows Mermaid 13's own: three swimlanes (more for namespaced frames), a box per
//! frame in its kind's colours with the name and, in mono, its data, and an arrowed line per
//! relation. Colours come from the theme (`Look`): screens and processors are the theme's box;
//! commands, read models and events take three hues of its series.

use std::fmt::Write;

use super::layout::{self, ASCENT_EM, FONT, LANE_FONT, LANE_LABEL_X, LANE_LABEL_Y, LANE_SPACING, LINE_EM, Label, Route};
use super::{Document, Limits, parse_with};
use crate::look::{Look, mix, readable};

/// What [`render`] gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

const PADDING: f64 = 30.0;

fn esc(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if (c as u32) < 32 && c != '\t' => {}
            c => out.push(c),
        }
    }
}

/// a number with at most two decimals, no trailing zeros
fn num(o: &mut String, v: f64) {
    let v = if v.is_finite() { v } else { 0.0 };
    let t = (v * 100.0).round() as i64;
    if t == 0 {
        o.push('0');
        return;
    }
    if t < 0 {
        o.push('-');
    }
    let a = t.unsigned_abs();
    let _ = write!(o, "{}", a / 100);
    let f = a % 100;
    if f != 0 {
        if f % 10 == 0 { let _ = write!(o, ".{}", f / 10); } else { let _ = write!(o, ".{f:02}"); }
    }
}

struct Palette {
    look: Look,
    kinds: [(String, String); 5], // ui, pcr, cmd, rmo, evt: fill, stroke
    lane_text: String,
    box_text: String,
}

fn palette(look: Look) -> Palette {
    let tone = |series: usize| {
        let stroke = look.series(series);
        let fill = mix(&stroke, &look.bg, if look.dark { 0.24 } else { 0.12 });
        (fill, stroke)
    };
    let plain = (look.node_fill.clone(), look.node_stroke.clone());
    let kinds = [plain.clone(), plain, tone(6), tone(1), tone(2)];
    let lane_text = readable(&mix(&look.text, &look.cluster_fill, 0.45), &look.cluster_fill, 4.5);
    let box_text = look.node_text.clone();
    Palette { look, kinds, lane_text, box_text }
}

fn kind_ix(k: &str) -> usize {
    match k {
        "ui" => 0,
        "pcr" => 1,
        "cmd" => 2,
        "rmo" => 3,
        _ => 4,
    }
}

fn name_text(o: &mut String, l: &Label, cx: f64, top: f64, fill: &str, id: &str) {
    let _ = write!(o, "<text data-id=\"{id}\" fill=\"{fill}\" font-size=\"14\" text-anchor=\"middle\"");
    if l.lines.len() == 1 {
        o.push_str(" x=\"");
        num(o, cx);
        o.push_str("\" y=\"");
        num(o, top + ASCENT_EM * FONT);
        o.push_str("\">");
        esc(&l.lines[0], o);
    } else {
        o.push('>');
        for (i, line) in l.lines.iter().enumerate() {
            o.push_str("<tspan x=\"");
            num(o, cx);
            o.push_str("\" y=\"");
            num(o, top + ASCENT_EM * FONT + i as f64 * FONT * LINE_EM);
            o.push_str("\">");
            esc(line, o);
            o.push_str("</tspan>");
        }
    }
    o.push_str("</text>");
}

fn data_text(o: &mut String, l: &Label, x: f64, top: f64, fill: &str, id: &str) {
    let _ = write!(o, "<text data-id=\"{id}\" fill=\"{fill}\" font-size=\"14\" font-family=\"monospace\" xml:space=\"preserve\">");
    for (i, line) in l.lines.iter().enumerate() {
        if line.is_empty() {
            continue;
        }
        o.push_str("<tspan x=\"");
        num(o, x + l.indents[i]);
        o.push_str("\" y=\"");
        num(o, top + ASCENT_EM * FONT + i as f64 * FONT * LINE_EM);
        o.push_str("\">");
        esc(line, o);
        o.push_str("</tspan>");
    }
    o.push_str("</text>");
}

/// parse, lay out and draw an event model. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top. `fast` has no effect: the
/// layout is linear.
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, &Limits::NONE)?;
    let (st, lay) = layout::build(&doc);
    let t1 = crate::clock::Instant::now();
    let svg = draw(&doc, &st, &lay, palette(look));
    let t2 = crate::clock::Instant::now();
    let ms = |a: crate::clock::Instant, b: crate::clock::Instant| b.duration_since(a).as_secs_f64() * 1000.0;
    Ok(Rendered {
        svg,
        notes: notes(&doc),
        phases: (ms(t0, t1) * 0.5, ms(t0, t1) * 0.5, ms(t1, t2)),
    })
}

/// what the text says that the drawing leaves out
fn notes(doc: &Document) -> Vec<String> {
    let mut n = Vec::new();
    if !doc.entities.is_empty() || !doc.notes.is_empty() || !doc.gwts.is_empty() {
        n.push("entities, notes and gwt specifications are not drawn (Mermaid does not draw them either)".to_string());
    }
    n
}

fn draw(doc: &Document, st: &super::structure::Structure, lay: &layout::Layout, p: Palette) -> String {
    let b = lay.bounds;
    let (vx, vy) = (b.x - PADDING, b.y - PADDING);
    let (w, h) = ((b.w + 2.0 * PADDING).ceil(), (b.h + 2.0 * PADDING).ceil());
    let mut o = String::with_capacity(1024 + lay.boxes.len() * 900 + lay.relations.len() * 300);
    o.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"");
    num(&mut o, vx);
    o.push(' ');
    num(&mut o, vy);
    let _ = write!(o, " {w} {h}\" width=\"{w}\" height=\"{h}\" font-family=\"{}\" role=\"img\" aria-roledescription=\"eventmodeling\">", p.look.font.replace('"', "&quot;"));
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
    o.push_str("<rect x=\"");
    num(&mut o, vx);
    o.push_str("\" y=\"");
    num(&mut o, vy);
    let _ = write!(o, "\" width=\"{w}\" height=\"{h}\" fill=\"{}\"/>", p.look.bg);
    for l in &lay.lanes {
        let id = format!("lane:{}", l.index);
        let _ = write!(o, "<g class=\"em-swimlane\" data-id=\"{id}\"><rect data-id=\"{id}\" x=\"0\" y=\"");
        num(&mut o, l.rect.y);
        o.push_str("\" rx=\"3\" width=\"");
        num(&mut o, l.rect.w);
        o.push_str("\" height=\"");
        num(&mut o, l.rect.h);
        let _ = write!(o, "\" fill=\"{}\" stroke=\"{}\"/><text data-id=\"{id}\" fill=\"{}\" font-size=\"{LANE_FONT}\" font-weight=\"600\" letter-spacing=\"{LANE_SPACING}\" x=\"{LANE_LABEL_X}\" y=\"", p.look.cluster_fill, p.look.cluster_stroke, p.lane_text);
        num(&mut o, l.rect.y + LANE_LABEL_Y);
        o.push_str("\" text-anchor=\"start\">");
        esc(&l.label, &mut o);
        o.push_str("</text></g>");
    }
    for bx in &lay.boxes {
        let f = &doc.frames[bx.frame];
        let id = format!("frame:{}", f.id);
        let (fill, stroke) = &p.kinds[kind_ix(&f.kind)];
        let ink = readable(&p.box_text, fill, 4.5);
        let _ = write!(o, "<g class=\"em-box\" data-id=\"{id}\"><rect data-id=\"{id}\" x=\"");
        num(&mut o, bx.rect.x);
        o.push_str("\" y=\"");
        num(&mut o, bx.rect.y);
        o.push_str("\" rx=\"8\" width=\"");
        num(&mut o, bx.rect.w);
        o.push_str("\" height=\"");
        num(&mut o, bx.rect.h);
        let _ = write!(o, "\" fill=\"{fill}\" stroke=\"{stroke}\" stroke-width=\"1.5\"/>");
        name_text(&mut o, &bx.name, bx.rect.x + bx.rect.w / 2.0, bx.name_at.y, &ink, &id);
        if let Some(d) = &bx.data {
            data_text(&mut o, d, bx.data_at.x, bx.data_at.y, &ink, &id);
        }
        o.push_str("</g>");
    }
    for r in &lay.relations {
        let mut id = String::new();
        esc(&r.id, &mut id);
        let _ = write!(o, "<path class=\"em-relation\" data-id=\"{id}\" d=\"");
        for (i, pt) in r.points.iter().enumerate() {
            o.push(if i == 0 { 'M' } else { 'L' });
            num(&mut o, pt.x);
            o.push(',');
            num(&mut o, pt.y);
        }
        let _ = write!(o, "\" fill=\"none\" stroke=\"{}\" stroke-width=\"1.5\"", p.look.line);
        if r.route == Route::SelfLoop {
            o.push_str(" stroke-linejoin=\"round\"");
        }
        let _ = write!(o, "/><polygon data-id=\"{id}\" points=\"");
        for (i, pt) in r.head.iter().enumerate() {
            if i > 0 {
                o.push(' ');
            }
            num(&mut o, pt.x);
            o.push(',');
            num(&mut o, pt.y);
        }
        let _ = write!(o, "\" fill=\"{}\"/>", p.look.line);
    }
    let _ = st;
    o.push_str("</svg>");
    o
}
