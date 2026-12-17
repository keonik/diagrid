//! Packet diagrams end to end: Mermaid text -> model -> SVG.
//!
//! Follows what Mermaid 13 draws: one rectangle per piece of a field, `bitsPerRow` bits wide rows
//! with the first and last bit number of each piece above it, a label shrunk to fit its piece and
//! the title below the rows. Each field takes the next colour of the theme's categorical series
//! (a tint of it for the fill, the colour itself for the outline).

use std::collections::HashSet;
use std::fmt::Write;

use serde_json::Value;

use super::model::Document;
use super::{Limits, parse_with};
use crate::look::{Look, mix};
use crate::sankey::util::{Tm, config_section, esc, js_number, n2, plain};
use crate::text::Metrics;

const MARGIN: f64 = 1.0;
const BITS_PADDING: f64 = 10.0;
const BIT_NUMBER_GAP: f64 = 2.0;
const BIT_NUMBER_SPACE: f64 = 2.0;
const LABEL_SIZE: f64 = 12.0;
const BYTE_SIZE: f64 = 10.0;
const TITLE_SIZE: f64 = 14.0;
const STROKE: f64 = 1.5;
/// the share of a font's size that a text's baseline lies below its centre
const BASE: f64 = 0.33;
const FIT_STEPS: usize = 4;
/// the drawing's largest side: past it the diagram is not drawn
const MAX_SIDE: f64 = 2.0e7;
const PAD: f64 = 10.0;

/// What [`render`] gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out or changes
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

struct Config {
    row_height: f64,
    bit_width: f64,
    padding_x: f64,
    padding_y: f64,
    show_bits: bool,
    descending: bool,
}

fn read_config(src: &str, notes: &mut Vec<String>) -> Config {
    let mut c = Config { row_height: 32.0, bit_width: 32.0, padding_x: 5.0, padding_y: 5.0, show_bits: true, descending: false };
    let s = config_section(src, "packet");
    if s.is_empty() {
        return c;
    }
    let mut len = |key: &str, min: f64, into: &mut f64, wants: &str| {
        if let Some(v) = s.get(key) {
            let n = match v {
                Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
                Value::String(t) if !t.trim().is_empty() => js_number(t),
                _ => f64::NAN,
            };
            if n.is_finite() && n >= min {
                *into = n.min(100_000.0);
            } else {
                notes.push(format!("packet.{key} is {v}, not {wants}; using the default {into}"));
            }
        }
    };
    len("rowHeight", 1.0, &mut c.row_height, "a number of 1 or more");
    len("bitWidth", 1.0, &mut c.bit_width, "a number of 1 or more");
    len("paddingX", 0.0, &mut c.padding_x, "a number of 0 or more");
    len("paddingY", 0.0, &mut c.padding_y, "a number of 0 or more");
    if let Some(v) = s.get("showBits") {
        c.show_bits = match v {
            Value::Bool(b) => *b,
            Value::Null => false,
            Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0 && !x.is_nan()),
            Value::String(t) => !t.is_empty(),
            _ => true,
        };
    }
    c.descending = s.get("bitOrder").and_then(Value::as_str) == Some("descending");
    c
}

/// a label's lines at the size they are drawn in
struct Label {
    lines: Vec<String>,
    size: f64,
    /// the untruncated text when a line was cut, for the piece's `<title>`
    full: Option<String>,
}

fn ellipsize(line: &str, max: f64, tm: &Tm, scale: f64) -> Option<String> {
    let dots = tm.w("…") as f64 * scale;
    if dots > max {
        return None;
    }
    let mut width = 0.0;
    let mut end = 0;
    for (i, ch) in line.char_indices() {
        let mut b = [0u8; 4];
        let w = tm.w(ch.encode_utf8(&mut b)) as f64 * scale;
        if width + w + dots > max {
            break;
        }
        width += w;
        end = i + ch.len_utf8();
    }
    Some(format!("{}…", line[..end].trim_end()))
}

/// the label in a piece `width` wide: shrunk to fit down to the bit-number size, then each line
/// that still does not fit cut with an ellipsis
fn fit(text: &str, width: f64, tm: &Tm) -> Label {
    let lines: Vec<String> = text.split('\n').map(str::to_string).collect();
    let widest = lines.iter().map(|l| tm.w(l) as f64).fold(0.0, f64::max) / LABEL_SIZE * LABEL_SIZE;
    let min = LABEL_SIZE.min(BYTE_SIZE);
    let mut size = LABEL_SIZE;
    let mut w = widest;
    let mut i = 1;
    while w > width && size > min {
        let scaled = size * (width.max(0.0) / w);
        size = if i < FIT_STEPS { scaled.max(min) } else { min };
        w = widest * size / LABEL_SIZE;
        i += 1;
    }
    if w <= width {
        return Label { lines, size, full: None };
    }
    let scale = size / LABEL_SIZE;
    let mut cut = Vec::with_capacity(lines.len());
    for l in &lines {
        if tm.w(l) as f64 * scale <= width {
            cut.push(l.clone());
        } else if let Some(c) = ellipsize(l, width, tm, scale) {
            cut.push(c);
        }
    }
    Label { lines: cut, size, full: Some(text.to_string()) }
}

struct BitNumber {
    text: String,
    start_role: bool,
    /// 0 start, 1 middle, 2 end
    anchor: u8,
    x: f64,
    y: f64,
    left: f64,
    width: f64,
}

struct Piece {
    field: usize,
    x: f64,
    width: f64,
    label: Label,
    numbers: Vec<BitNumber>,
}

struct Row {
    y: f64,
    height: f64,
    pieces: Vec<Piece>,
}

fn loser(l: &BitNumber, r: &BitNumber) -> bool {
    // true: the left one goes
    if !l.start_role {
        return true;
    }
    if !r.start_role {
        return false;
    }
    l.anchor == 1 && r.anchor != 1
}

/// of two bit numbers that meet, one is left out; a run of one-bit fields keeps every other number
fn drop_crowded(pieces: &mut [Piece]) {
    let mut all: Vec<(usize, usize)> = Vec::new();
    for (pi, p) in pieces.iter().enumerate() {
        for ni in 0..p.numbers.len() {
            all.push((pi, ni));
        }
    }
    if all.len() < 2 {
        return;
    }
    all.sort_by(|a, b| pieces[a.0].numbers[a.1].left.partial_cmp(&pieces[b.0].numbers[b.1].left).unwrap_or(std::cmp::Ordering::Equal));
    let mut dropped: HashSet<(usize, usize)> = HashSet::new();
    for i in 0..all.len() {
        let a = &pieces[all[i].0].numbers[all[i].1];
        let reach = a.left + a.width + BIT_NUMBER_SPACE;
        let mut j = i + 1;
        while j < all.len() && pieces[all[j].0].numbers[all[j].1].left < reach {
            if dropped.contains(&all[i]) {
                break;
            }
            if !dropped.contains(&all[j]) {
                let b = &pieces[all[j].0].numbers[all[j].1];
                dropped.insert(if loser(a, b) { all[i] } else { all[j] });
            }
            j += 1;
        }
    }
    if dropped.is_empty() {
        return;
    }
    for (pi, p) in pieces.iter_mut().enumerate() {
        let mut k = 0;
        p.numbers.retain(|_| {
            let keep = !dropped.contains(&(pi, k));
            k += 1;
            keep
        });
    }
}

pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_with(src, &Limits::NONE)?;
    let mut notes = Vec::new();
    let cfg = read_config(src, &mut notes);
    let metrics = Metrics::new(include_bytes!("../../assets/Arimo.ttf"));
    let tm = Tm::new(&metrics, LABEL_SIZE as f32);
    let tm_byte = Tm::new(&metrics, BYTE_SIZE as f32);
    let t1 = crate::clock::Instant::now();
    let bpr = doc.bits_per_row as f64;
    let width = cfg.bit_width * bpr + 2.0 * MARGIN;
    if width > MAX_SIDE {
        return Err(format!("The diagram is {width:.0} px wide ({} bits a row at {} px a bit): too wide to draw.", doc.bits_per_row, cfg.bit_width));
    }
    let py = cfg.padding_y + if cfg.show_bits { BITS_PADDING } else { 0.0 };
    let pitch = cfg.row_height + py;
    // labels, read once per field
    let labels: Vec<String> = doc.fields.iter().map(|f| plain(if f.markdown && f.label.len() >= 2 { &f.label[1..f.label.len() - 1] } else { &f.label }).into_owned()).collect();
    let mut rows: Vec<Row> = Vec::with_capacity(doc.rows.len());
    let mut grown = 0.0;
    for (r, pieces) in doc.rows.iter().enumerate() {
        let y = r as f64 * pitch + py + grown;
        let mut ps: Vec<(Piece, f64)> = Vec::with_capacity(pieces.len());
        let mut tallest = cfg.row_height;
        for p in pieces {
            let bits = p.end - p.start + 1.0;
            let first = p.start % bpr;
            let column = if cfg.descending { bpr - first - bits } else { first };
            let x = column * cfg.bit_width + MARGIN;
            let w = (bits * cfg.bit_width - cfg.padding_x).max(0.0);
            let label = fit(&labels[p.field], w, &tm);
            let lh = label.lines.len() as f64 * label.size * 1.15;
            tallest = tallest.max(lh);
            let mut numbers = Vec::new();
            if cfg.show_bits {
                let ny = y - BIT_NUMBER_GAP;
                let (lead, trail) = if cfg.descending { (p.end, p.start) } else { (p.start, p.end) };
                let mut push = |bit: f64, role: bool, ax: f64, anchor: u8| {
                    let text = crate::sankey::util::js_num(bit);
                    let tw = tm_byte.w(&text) as f64;
                    let left = ax - tw * [0.0, 0.5, 1.0][anchor as usize];
                    numbers.push(BitNumber { text, start_role: role, anchor, x: ax, y: ny, left, width: tw });
                };
                if bits == 1.0 {
                    push(lead, true, x + w / 2.0, 1);
                } else {
                    push(lead, true, x, 0);
                    push(trail, false, x + w, 2);
                }
            }
            ps.push((Piece { field: p.field, x, width: w, label, numbers }, lh));
        }
        grown += tallest - cfg.row_height;
        let mut pieces: Vec<Piece> = ps.into_iter().map(|(p, _)| p).collect();
        drop_crowded(&mut pieces);
        rows.push(Row { y, height: tallest, pieces });
    }
    let height = pitch * (rows.len() as f64 + 1.0) - if doc.title.is_some() { 0.0 } else { cfg.row_height } + grown;
    if height > MAX_SIDE {
        return Err(format!("The diagram is {height:.0} px tall: too tall to draw."));
    }
    let title_lines: Vec<String> = doc.title.as_deref().map(|t| plain(t).split('\n').map(str::to_string).collect()).unwrap_or_default();
    let title_h = title_lines.len() as f64 * TITLE_SIZE * 1.15;
    let title_w = title_lines.iter().map(|l| tm.w(l) as f64 * TITLE_SIZE / LABEL_SIZE).fold(0.0, f64::max);
    // the title is centred on the row pitch below the last row; a taller one sits under the rows
    let (title_top, last_bottom) = match rows.last() {
        Some(r) => (height - pitch / 2.0 - TITLE_SIZE * 1.15 / 2.0, r.y + r.height),
        None => (height - pitch / 2.0 - TITLE_SIZE * 1.15 / 2.0, f64::NEG_INFINITY),
    };
    let title_top = title_top.max(last_bottom);

    // what is drawn: the canvas, plus whatever sticks out of it
    let (mut x0, mut y0, mut x1, mut y1) = (0.0f64, 0.0f64, width, height);
    let half = STROKE / 2.0;
    for r in &rows {
        for p in &r.pieces {
            x0 = x0.min(p.x - half);
            y0 = y0.min(r.y - half);
            x1 = x1.max(p.x + p.width + half);
            y1 = y1.max(r.y + r.height + half);
            for n in &p.numbers {
                x0 = x0.min(n.left);
                x1 = x1.max(n.left + n.width);
                y0 = y0.min(n.y - 10.0);
            }
        }
    }
    if !title_lines.is_empty() {
        x0 = x0.min(width / 2.0 - title_w / 2.0);
        x1 = x1.max(width / 2.0 + title_w / 2.0);
        y1 = y1.max(title_top + title_h);
    }
    let (vx, vy, vw, vh) = (x0 - PAD, y0 - PAD, x1 - x0 + 2.0 * PAD, y1 - y0 + 2.0 * PAD);

    let mut o = String::with_capacity(512 + doc.rows.iter().map(Vec::len).sum::<usize>() * 330);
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
    let _ = write!(o, "\" font-family=\"{}\" font-size=\"{BYTE_SIZE}\" role=\"img\" aria-roledescription=\"packet\"", look.font);
    let _ = write!(o, " stroke-width=\"{STROKE}\">");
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
    let _ = write!(o, "<rect x=\"");
    n2(&mut o, vx);
    o.push_str("\" y=\"");
    n2(&mut o, vy);
    o.push_str("\" width=\"");
    n2(&mut o, vw);
    o.push_str("\" height=\"");
    n2(&mut o, vh);
    let _ = write!(o, "\" fill=\"{}\" stroke=\"none\"/>", look.bg);
    let series: Vec<(String, String)> = (0..doc.fields.len().min(12)).map(|i| {
        let s = look.series(i);
        (mix(&s, &look.bg, if look.dark { 0.22 } else { 0.14 }), s)
    }).collect();
    let n_series = series.len().max(1);
    for r in &rows {
        for p in &r.pieces {
            let (fill, stroke) = &series[p.field % n_series];
            o.push_str("<rect class=\"packetBlock\" x=\"");
            n2(&mut o, p.x);
            o.push_str("\" y=\"");
            n2(&mut o, r.y);
            o.push_str("\" width=\"");
            n2(&mut o, p.width);
            o.push_str("\" height=\"");
            n2(&mut o, r.height);
            let _ = write!(o, "\" fill=\"{fill}\" stroke=\"{stroke}\"");
            if let Some(full) = &p.label.full {
                o.push_str("><title>");
                esc(full, &mut o);
                o.push_str("</title></rect>");
            } else {
                o.push_str("/>");
            }
            let l = &p.label;
            let lh = l.size * 1.15;
            let top = r.y + r.height / 2.0 - l.lines.len() as f64 * lh / 2.0;
            for (k, line) in l.lines.iter().enumerate() {
                o.push_str("<text class=\"packetLabel\" x=\"");
                n2(&mut o, p.x + p.width / 2.0);
                o.push_str("\" y=\"");
                n2(&mut o, top + (k as f64 + 0.5) * lh + BASE * l.size);
                let _ = write!(o, "\" text-anchor=\"middle\" font-size=\"{}\" fill=\"{}\" pointer-events=\"none\">", crate::sankey::util::js_num((l.size * 100.0).round() / 100.0), look.text);
                esc(line, &mut o);
                o.push_str("</text>");
            }
            for n in &p.numbers {
                o.push_str("<text class=\"packetByte\" x=\"");
                n2(&mut o, n.x);
                o.push_str("\" y=\"");
                n2(&mut o, n.y);
                let _ = write!(o, "\" text-anchor=\"{}\" fill=\"{}\" fill-opacity=\"0.8\">{}</text>", ["start", "middle", "end"][n.anchor as usize], look.text, n.text);
            }
        }
    }
    if !title_lines.is_empty() {
        let centre = title_top + TITLE_SIZE * 1.15 / 2.0;
        for (k, line) in title_lines.iter().enumerate() {
            o.push_str("<text class=\"packetTitle\" x=\"");
            n2(&mut o, width / 2.0);
            o.push_str("\" y=\"");
            n2(&mut o, centre + k as f64 * TITLE_SIZE * 1.15 + BASE * TITLE_SIZE);
            let _ = write!(o, "\" text-anchor=\"middle\" font-size=\"{TITLE_SIZE}\" fill=\"{}\">", look.text);
            esc(line, &mut o);
            o.push_str("</text>");
        }
    }
    o.push_str("</svg>");
    let t2 = crate::clock::Instant::now();
    let ms = |a: crate::clock::Instant, b: crate::clock::Instant| b.duration_since(a).as_secs_f64() * 1000.0;
    let _: &Document = &doc;
    Ok(Rendered { svg: o, notes, phases: (ms(t0, t1), 0.0, ms(t1, t2)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_a_valid_svg() {
        let r = render("packet-beta\ntitle T\n0-15: \"Source Port\"\n16-31: \"Dest\"\n32: \"a\"\n33: \"b\"", "default", false).unwrap();
        assert!(r.svg.starts_with("<svg") && r.svg.ends_with("</svg>"));
        assert!(r.svg.contains("Source Port"));
        assert!(!r.svg.contains("NaN"));
    }
}
