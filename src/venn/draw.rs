//! Venn diagrams end to end: Mermaid text -> model -> circle solver and layout -> SVG.
//!
//! The picture follows Mermaid 13's: one circle per set (filled at 10 % opacity, stroked in the
//! set's colour), overlaps outlined by the arcs of their circles and drawn transparent unless a
//! `style` fills them, set and overlap labels centred on the point of widest margin, text nodes
//! in a grid inside their area, the title on top.

use std::fmt::Write;

use super::layout::{self, AreaL, Cfg, Layout, Placed, prop};
use super::model::Document;
use super::{Limits, parse_with};
use crate::look::{Look, parse_color, readable};
use crate::text::Metrics;

/// What [`render`] gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

/// a number with at most two decimals and no trailing zeros
fn num(o: &mut String, v: f64) {
    if !v.is_finite() {
        o.push('0');
        return;
    }
    let r = (v * 100.0).round() / 100.0;
    if r == 0.0 {
        o.push('0');
        return;
    }
    let start = o.len();
    let _ = write!(o, "{r:.2}");
    if o[start..].contains('.') {
        while o.ends_with('0') {
            o.pop();
        }
        if o.ends_with('.') {
            o.pop();
        }
    }
}

fn esc(s: &str, out: &mut String) {
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if (c as u32) < 32 && !matches!(c, '\t' | '\n' | '\r') => {}
            c if matches!(c as u32, 0xfffe | 0xffff) => {}
            c => out.push(c),
        }
    }
}

/// a colour value from a `style` statement that is safe to write into an attribute
fn safe_paint(v: &str) -> Option<String> {
    let t = v.trim();
    if t.is_empty() || !t.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '#' | '(' | ')' | ',' | '.' | '%' | ' ' | '-' | '/')) {
        return None;
    }
    let lower = t.to_ascii_lowercase();
    if matches!(lower.as_str(), "none" | "transparent" | "currentcolor") || lower.starts_with("rgba(") || lower.starts_with("hsla(") || parse_color(t).is_some() {
        Some(t.to_string())
    } else {
        None
    }
}

/// `#rrggbb` with its HSL lightness moved by `dl` (clamped)
fn shift_lightness(c: &str, dl: f64) -> String {
    let h = c.trim_start_matches('#');
    let ch = |i: usize| f64::from(u8::from_str_radix(h.get(i * 2..i * 2 + 2).unwrap_or("00"), 16).unwrap_or(0)) / 255.0;
    let (r, g, b) = (ch(0), ch(1), ch(2));
    let (mx, mn) = (r.max(g).max(b), r.min(g).min(b));
    let l = (mx + mn) / 2.0;
    let d = mx - mn;
    let (hue, s) = if d < 1e-9 {
        (0.0, 0.0)
    } else {
        let s = if l > 0.5 { d / (2.0 - mx - mn) } else { d / (mx + mn) };
        let hue = if mx == r { (g - b) / d + if g < b { 6.0 } else { 0.0 } } else if mx == g { (b - r) / d + 2.0 } else { (r - g) / d + 4.0 };
        (hue * 60.0, s)
    };
    let l2 = (l + dl).clamp(0.0, 1.0);
    let cc = (1.0 - (2.0 * l2 - 1.0).abs()) * s;
    let hp = hue.rem_euclid(360.0) / 60.0;
    let x = cc * (1.0 - (hp % 2.0 - 1.0).abs());
    let (r1, g1, b1) = match hp as u32 {
        0 => (cc, x, 0.0),
        1 => (x, cc, 0.0),
        2 => (0.0, cc, x),
        3 => (0.0, x, cc),
        4 => (x, 0.0, cc),
        _ => (cc, 0.0, x),
    };
    let m = l2 - cc / 2.0;
    let to = |v: f64| ((v + m) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{:02x}{:02x}{:02x}", to(r1), to(g1), to(b1))
}

fn safe_opacity(v: &str) -> Option<f64> {
    layout::parse_float(v).filter(|n| n.is_finite() && *n >= 0.0).map(|n| n.min(1.0))
}

fn text_attrs(o: &mut String, class: &str, id: &str, fill: &str, font: Option<f64>) {
    let _ = write!(o, "<text class=\"{class}\" data-id=\"");
    esc(id, o);
    o.push('"');
    if let Some(f) = font {
        o.push_str(" font-size=\"");
        num(o, f);
        o.push('"');
    }
    let _ = write!(o, " fill=\"{fill}\" text-anchor=\"middle\">");
}

/// a placed label: one `<tspan>` per line, centred in its box
fn label(o: &mut String, p: &Placed, class: &str, id: &str, fill: &str, font: Option<f64>) {
    if p.text.lines.is_empty() {
        return;
    }
    text_attrs(o, class, id, fill, font);
    let cx = p.r.x + p.r.w / 2.0;
    for (i, line) in p.text.lines.iter().enumerate() {
        let y = p.r.y + p.text.baseline + i as f64 * p.text.line_height;
        if line.is_empty() {
            continue;
        }
        o.push_str("<tspan x=\"");
        num(o, cx);
        o.push_str("\" y=\"");
        num(o, y);
        o.push_str("\">");
        esc(line, o);
        o.push_str("</tspan>");
    }
    o.push_str("</text>");
}

fn path_data(o: &mut String, a: &AreaL) {
    let Some(p) = &a.path else { return };
    o.push('M');
    num(o, p.start.x);
    o.push(',');
    num(o, p.start.y);
    for s in &p.arcs {
        o.push('A');
        num(o, s.radius);
        o.push(',');
        num(o, s.radius);
        let _ = write!(o, " 0 {},{} ", u8::from(s.large), u8::from(s.sweep));
        num(o, s.to.x);
        o.push(',');
        num(o, s.to.y);
    }
}

fn write_svg(lay: &Layout, look: &Look) -> String {
    let mut o = String::with_capacity(2048 + lay.areas.len() * 600);
    let mut b = lay.bounds;
    b.w = b.w.ceil();
    b.h = b.h.ceil();
    o.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"");
    for (i, v) in [b.x, b.y, b.w, b.h].iter().enumerate() {
        if i > 0 {
            o.push(' ');
        }
        num(&mut o, *v);
    }
    o.push_str("\" width=\"");
    num(&mut o, b.w);
    o.push_str("\" height=\"");
    num(&mut o, b.h);
    let _ = write!(o, "\" font-family=\"{}\" role=\"img\" aria-roledescription=\"venn\">", look.font);
    if let Some(t) = &lay.title {
        o.push_str("<title>");
        esc(&t.text.lines.join(" "), &mut o);
        o.push_str("</title>");
    }
    o.push_str("<rect x=\"");
    num(&mut o, b.x);
    o.push_str("\" y=\"");
    num(&mut o, b.y);
    o.push_str("\" width=\"");
    num(&mut o, b.w);
    o.push_str("\" height=\"");
    num(&mut o, b.h);
    let _ = write!(o, "\" fill=\"{}\"/>", look.bg);
    if let Some(t) = &lay.title {
        label(&mut o, t, "venn-title", "title", &look.text, Some(lay.title_font));
    }
    o.push_str("<g transform=\"translate(0,");
    num(&mut o, lay.offset_y);
    o.push_str(")\">");
    for a in &lay.areas {
        let Some(_) = &a.path else { continue };
        let id = a.sets.join("_");
        match a.set_index {
            Some(i) => {
                let _ = write!(o, "<g class=\"venn-area venn-circle venn-set-{}\" data-venn-sets=\"", i % 8);
            }
            None => o.push_str("<g class=\"venn-area venn-intersection\" data-venn-sets=\""),
        }
        esc(&id, &mut o);
        o.push_str("\">");
        let ink;
        if let Some(i) = a.set_index {
            let base = prop(&a.style, "fill").and_then(safe_paint).unwrap_or_else(|| look.series(i));
            let opacity = prop(&a.style, "fill-opacity").and_then(safe_opacity).unwrap_or(0.1);
            let stroke = prop(&a.style, "stroke").and_then(safe_paint).unwrap_or_else(|| base.clone());
            o.push_str("<path d=\"");
            path_data(&mut o, a);
            let _ = write!(o, "\" fill=\"{base}\" fill-opacity=\"");
            num(&mut o, opacity);
            let _ = write!(o, "\" stroke=\"{stroke}\" stroke-width=\"");
            num(&mut o, a.stroke_width);
            o.push_str("\" stroke-opacity=\"0.95\"/>");
            let styled = prop(&a.style, "color").and_then(safe_paint);
            ink = styled.unwrap_or_else(|| match parse_color(&base) {
                // Mermaid's ink: the circle's colour 30 HSL points darker (lighter on a dark
                // canvas), here also pushed to a contrast the text can be read at
                Some(c) => readable(&shift_lightness(&c, if look.dark { 0.3 } else { -0.3 }), &look.bg, 4.5),
                None => look.text.clone(),
            });
        } else {
            o.push_str("<path d=\"");
            path_data(&mut o, a);
            match prop(&a.style, "fill").and_then(safe_paint) {
                Some(f) => {
                    let _ = write!(o, "\" fill=\"{f}\" fill-opacity=\"1\"/>");
                }
                None => o.push_str("\" fill=\"transparent\" fill-opacity=\"0\"/>"),
            }
            ink = prop(&a.style, "color").and_then(safe_paint).unwrap_or_else(|| look.text.clone());
        }
        if let Some(l) = &a.label {
            label(&mut o, l, "label", &id, &ink, Some(lay.label_font));
        }
        o.push_str("</g>");
    }
    if lay.text_areas.iter().any(|t| !t.nodes.is_empty()) {
        o.push_str("<g class=\"venn-text-nodes\">");
        for t in &lay.text_areas {
            o.push_str("<g class=\"venn-text-area\" font-size=\"");
            num(&mut o, lay.text_font);
            o.push_str("\">");
            if lay.debug {
                o.push_str("<circle class=\"venn-text-debug-circle\" cx=\"");
                num(&mut o, t.inner.x);
                o.push_str("\" cy=\"");
                num(&mut o, t.inner.y);
                o.push_str("\" r=\"");
                num(&mut o, t.inner.radius);
                let _ = write!(o, "\" fill=\"none\" stroke=\"purple\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"/>", 1.5 * lay.scale, 6.0 * lay.scale, 4.0 * lay.scale);
            }
            for n in &t.nodes {
                if lay.debug {
                    o.push_str("<rect class=\"venn-text-debug-cell\" x=\"");
                    num(&mut o, n.cell.x);
                    o.push_str("\" y=\"");
                    num(&mut o, n.cell.y);
                    o.push_str("\" width=\"");
                    num(&mut o, n.cell.w);
                    o.push_str("\" height=\"");
                    num(&mut o, n.cell.h);
                    let _ = write!(o, "\" fill=\"none\" stroke=\"teal\" stroke-width=\"{}\" stroke-dasharray=\"{} {}\"/>", lay.scale, 4.0 * lay.scale, 3.0 * lay.scale);
                }
                let ink = prop(&n.style, "color").and_then(safe_paint).unwrap_or_else(|| look.text.clone());
                label(&mut o, &n.label, "venn-text-node", &n.id, &ink, None);
            }
            o.push_str("</g>");
        }
        o.push_str("</g>");
    }
    o.push_str("</g></svg>");
    o
}

/// parse, build, lay out and draw a venn diagram. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top; `fast` is accepted for the
/// shape the other diagram types share (the solver is the one Mermaid runs and has no cheaper mode).
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc: Document = parse_with(src, &Limits::NONE)?;
    let cfg = if src.contains("venn") && (src.contains("config") || src.contains("%%{")) { Cfg::from_configs(&crate::flowchart::configs(src)) } else { Cfg::DEFAULT };
    let t1 = crate::clock::Instant::now();
    let metrics = Metrics::new(include_bytes!("../../assets/Arimo.ttf"));
    let lay = layout::layout(&doc, &cfg, &metrics)?;
    let t2 = crate::clock::Instant::now();
    let svg = write_svg(&lay, &look);
    let t3 = crate::clock::Instant::now();
    let mut notes = lay.notes.clone();
    if doc.subsets.is_empty() {
        notes.push("no `set` or `union`: only the title is drawn".into());
    }
    let ms = |a: crate::clock::Instant, b: crate::clock::Instant| b.duration_since(a).as_secs_f64() * 1000.0;
    Ok(Rendered { svg, notes, phases: (ms(t0, t1), ms(t1, t2), ms(t2, t3)) })
}
