//! What the three board diagrams draw with: text measured in the real font, word wrap, number and
//! XML writing straight into one buffer, and the SVG root.

use std::borrow::Cow;
use std::fmt::Write;

use crate::flow::plain_label;
use crate::flowchart::LabelType;
use crate::look::{Look, mix};
use crate::text::Metrics;

/// What `render` gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

pub(crate) fn font_data() -> &'static [u8] {
    include_bytes!("../../assets/Arimo.ttf")
}

/// text widths from the real font at one size; ASCII is looked up in a table
pub(crate) struct Tm<'a> {
    asc: [f32; 128],
    m: &'a Metrics<'a>,
    size: f32,
}

/// bold text is this much wider than regular text of the same size
pub(crate) const BOLD: f32 = 1.05;

impl<'a> Tm<'a> {
    pub(crate) fn new(m: &'a Metrics<'a>, size: f32) -> Self {
        let mut asc = [0.0; 128];
        let mut b = [0u8; 4];
        for (i, a) in asc.iter_mut().enumerate().skip(32) {
            *a = m.width((i as u8 as char).encode_utf8(&mut b), size);
        }
        Tm { asc, m, size }
    }

    pub(crate) fn size(&self) -> f32 {
        self.size
    }

    /// the line height Arimo gives at this size
    pub(crate) fn line(&self) -> f32 {
        self.size * 1.15
    }

    pub(crate) fn w(&self, s: &str) -> f32 {
        let mut t = 0.0;
        for c in s.chars() {
            if (c as u32) < 128 {
                t += self.asc[c as usize];
            } else {
                let mut b = [0u8; 4];
                t += self.m.width(c.encode_utf8(&mut b), self.size);
            }
        }
        t
    }

    /// the widest line of `lines`
    pub(crate) fn widest(&self, lines: &[String], bold: bool) -> f32 {
        let w = lines.iter().map(|l| self.w(l)).fold(0.0, f32::max);
        if bold { w * BOLD } else { w }
    }
}

/// a label as drawn: entities decoded, `<br>` a line break, a written `\n` a line break too
pub(crate) fn plain(s: &str) -> Cow<'_, str> {
    if s.contains(['<', '&', '\\']) {
        Cow::Owned(plain_label(&s.replace("\\n", "\n"), LabelType::Text))
    } else {
        Cow::Borrowed(s)
    }
}

/// Word wrap `text` to `max` px, keeping every word whole (a long word overflows): the line
/// breaks the text has stay. Bold text is measured `BOLD` wider.
pub(crate) fn wrap(tm: &Tm, bold: bool, text: &str, max: f32) -> Vec<String> {
    wrap_with(tm, bold, text, max, false)
}

/// [`wrap`] that breaks a word wider than `max` into pieces that fit
pub(crate) fn wrap_broken(tm: &Tm, bold: bool, text: &str, max: f32) -> Vec<String> {
    wrap_with(tm, bold, text, max, true)
}

fn wrap_with(tm: &Tm, bold: bool, text: &str, max: f32, break_words: bool) -> Vec<String> {
    let k = if bold { BOLD } else { 1.0 };
    let mut lines = Vec::new();
    let space = tm.w(" ") * k;
    for hard in text.split('\n') {
        let mut cur = String::new();
        let mut cur_w = 0.0f32;
        for word in hard.split(' ').filter(|w| !w.is_empty()) {
            let mut ww = tm.w(word) * k;
            let mut word = word;
            if break_words && ww > max && max > 0.0 {
                // flush the line, then cut the word into pieces that fit
                if !cur.is_empty() {
                    lines.push(std::mem::take(&mut cur));
                }
                loop {
                    let (mut end, mut acc) = (0, 0.0f32);
                    for (i, c) in word.char_indices() {
                        let mut b = [0u8; 4];
                        let cw = tm.w(c.encode_utf8(&mut b)) * k;
                        if acc + cw > max && end > 0 {
                            break;
                        }
                        acc += cw;
                        end = i + c.len_utf8();
                    }
                    if end >= word.len() {
                        ww = acc;
                        break;
                    }
                    lines.push(word[..end].to_string());
                    word = &word[end..];
                }
            }
            if cur.is_empty() {
                cur.push_str(word);
                cur_w = ww;
            } else if cur_w + space + ww <= max {
                cur.push(' ');
                cur.push_str(word);
                cur_w += space + ww;
            } else {
                lines.push(std::mem::take(&mut cur));
                cur.push_str(word);
                cur_w = ww;
            }
        }
        lines.push(cur);
    }
    // a label with only blanks draws nothing
    if lines.iter().all(|l| l.is_empty()) {
        lines.clear();
    }
    lines
}

/// XML text and attribute escaping
pub(crate) fn esc(s: &str, out: &mut String) {
    let b = s.as_bytes();
    let mut done = 0;
    for (i, &c) in b.iter().enumerate() {
        let rep = match c {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            0..=8 | 11..=31 => "",
            _ => continue,
        };
        out.push_str(&s[done..i]);
        out.push_str(rep);
        done = i + 1;
    }
    out.push_str(&s[done..]);
}

/// `v` with up to two decimals, trailing zeros dropped, written without the formatting machinery
pub(crate) fn num(o: &mut String, v: f32) {
    let v = if v.is_finite() { v } else { 0.0 };
    let t = (v * 100.0).round() as i64;
    if t < 0 {
        o.push('-');
    }
    let a = t.unsigned_abs();
    let int = a / 100;
    let frac = a % 100;
    let _ = write!(o, "{int}");
    if frac != 0 {
        o.push('.');
        o.push((b'0' + (frac / 10) as u8) as char);
        if frac % 10 != 0 {
            o.push((b'0' + (frac % 10) as u8) as char);
        }
    }
}

/// ` name="value"` for a number
pub(crate) fn attr(o: &mut String, name: &str, v: f32) {
    o.push(' ');
    o.push_str(name);
    o.push_str("=\"");
    num(o, v);
    o.push('"');
}

/// A running bounding box over what is drawn
pub(crate) struct Bounds {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Bounds {
    pub(crate) fn new() -> Self {
        Bounds { x0: f32::INFINITY, y0: f32::INFINITY, x1: f32::NEG_INFINITY, y1: f32::NEG_INFINITY }
    }
    pub(crate) fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        self.x0 = self.x0.min(x);
        self.y0 = self.y0.min(y);
        self.x1 = self.x1.max(x + w);
        self.y1 = self.y1.max(y + h);
    }
    /// the box, or a unit box at the origin when nothing was added
    pub(crate) fn fixed(&self) -> (f32, f32, f32, f32) {
        if self.x0.is_finite() { (self.x0, self.y0, (self.x1 - self.x0).max(1.0), (self.y1 - self.y0).max(1.0)) } else { (0.0, 0.0, 1.0, 1.0) }
    }
}

/// Open the SVG root and paint the canvas: `(x, y, w, h)` is the view box.
pub(crate) fn open_svg(o: &mut String, look: &Look, view: (f32, f32, f32, f32), font_size: f32, acc_title: &str, acc_descr: &str) {
    let (x, y, w, h) = view;
    o.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"");
    num(o, x);
    o.push(' ');
    num(o, y);
    o.push(' ');
    num(o, w);
    o.push(' ');
    num(o, h);
    o.push_str("\" width=\"");
    num(o, w.ceil());
    o.push_str("\" height=\"");
    num(o, h.ceil());
    o.push_str("\" font-family=\"");
    esc(&look.font, o);
    let _ = write!(o, "\" font-size=\"{font_size}\">");
    if !acc_title.is_empty() {
        o.push_str("<title>");
        esc(acc_title, o);
        o.push_str("</title>");
    }
    if !acc_descr.is_empty() {
        o.push_str("<desc>");
        esc(acc_descr, o);
        o.push_str("</desc>");
    }
    o.push_str("<rect");
    attr(o, "x", x);
    attr(o, "y", y);
    attr(o, "width", w);
    attr(o, "height", h);
    let _ = write!(o, " fill=\"{}\"/>", look.bg);
}

/// a pale fill from a series colour, laid over the canvas, that keeps `look.text` legible
pub(crate) fn tint(look: &Look, color: &str, amount: f32) -> String {
    let mut a = amount;
    loop {
        let fill = mix(color, &look.bg, a);
        if a <= 0.04 || crate::look::contrast(&look.text, &fill) >= 7.0 {
            return fill;
        }
        a *= 0.8;
    }
}

/// `<text>` lines centred on `cx`, the block centred on `cy`; `lh` the line height
pub(crate) fn text_block(o: &mut String, lines: &[String], cx: f32, cy: f32, size: f32, lh: f32, anchor: &str, fill: &str, bold: bool) {
    let n = lines.len() as f32;
    let top = cy - n * lh / 2.0;
    for (i, l) in lines.iter().enumerate() {
        if l.is_empty() {
            continue;
        }
        o.push_str("<text");
        attr(o, "x", cx);
        attr(o, "y", top + (i as f32 + 0.5) * lh + size * 0.35);
        let _ = write!(o, " text-anchor=\"{anchor}\" fill=\"{fill}\"");
        if bold {
            o.push_str(" font-weight=\"bold\"");
        }
        o.push('>');
        esc(l, o);
        o.push_str("</text>");
    }
}

pub(crate) fn ms(d: std::time::Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

/// the configs a diagram's front matter and `%%{init}%%` directives carry, merged in order
pub(crate) fn config_of(src: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut all = serde_json::Map::new();
    if src.contains("config") || src.contains("init") {
        for c in crate::flowchart::configs(src) {
            if let serde_json::Value::Object(m) = c {
                for (k, v) in m {
                    match (all.get_mut(&k), v) {
                        (Some(serde_json::Value::Object(a)), serde_json::Value::Object(b)) => a.extend(b),
                        (_, v) => {
                            all.insert(k, v);
                        }
                    }
                }
            }
        }
    }
    all
}
