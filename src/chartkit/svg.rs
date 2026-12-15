//! Small helpers for writing SVG straight into one String, and measuring text with Arimo.

use std::fmt::Write;

use crate::text::Metrics;

/// What every chart's `render` gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

pub(crate) fn metrics() -> Metrics<'static> {
    Metrics::new(include_bytes!("../../assets/Arimo.ttf"))
}

/// text widths at one size; ASCII is looked up in a table
pub(crate) struct Tm<'a> {
    asc: [f32; 128],
    m: &'a Metrics<'a>,
    size: f32,
}

impl<'a> Tm<'a> {
    pub fn new(m: &'a Metrics<'a>, size: f32) -> Self {
        let mut asc = [0.0; 128];
        let mut b = [0u8; 4];
        for (i, a) in asc.iter_mut().enumerate().skip(32) {
            *a = m.width((i as u8 as char).encode_utf8(&mut b), size);
        }
        Tm { asc, m, size }
    }

    pub fn size(&self) -> f32 {
        self.size
    }

    /// the width of one line
    pub fn w(&self, s: &str) -> f32 {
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

    /// the widest line of `s`
    pub fn wide(&self, s: &str) -> f32 {
        s.split('\n').map(|l| self.w(l)).fold(0.0, f32::max)
    }
}

/// XML-escape `s` onto `out`; characters XML 1.0 cannot hold are dropped
pub(crate) fn esc(s: &str, out: &mut String) {
    let b = s.as_bytes();
    let mut done = 0;
    for (i, &c) in b.iter().enumerate() {
        let rep = match c {
            b'&' => "&amp;",
            b'<' => "&lt;",
            b'>' => "&gt;",
            b'"' => "&quot;",
            0..=8 | 11..=31 | 127 => "",
            _ => continue,
        };
        out.push_str(&s[done..i]);
        out.push_str(rep);
        done = i + 1;
    }
    out.push_str(&s[done..]);
    if s.contains(['\u{fffe}', '\u{ffff}']) {
        let t = out.replace(['\u{fffe}', '\u{ffff}'], "");
        *out = t;
    }
}

/// `v` with up to two decimals and no trailing zeros; a value that is not finite is 0
pub(crate) fn num(o: &mut String, v: f32) {
    let v = if v.is_finite() { v.clamp(-1.0e9, 1.0e9) } else { 0.0 };
    let t = (v * 100.0).round() as i64;
    if t < 0 {
        o.push('-');
    }
    let a = t.unsigned_abs();
    let (int, frac) = (a / 100, a % 100);
    let _ = write!(o, "{int}");
    if frac != 0 {
        o.push('.');
        if frac % 10 == 0 {
            let _ = write!(o, "{}", frac / 10);
        } else {
            let _ = write!(o, "{frac:02}");
        }
    }
}

pub(crate) fn numf(v: f32) -> String {
    let mut s = String::new();
    num(&mut s, v);
    s
}

/// A text label with its `<br>`s and entities read, as plain lines.
pub(crate) fn plain(s: &str) -> std::borrow::Cow<'_, str> {
    if s.contains(['<', '&', '\\']) {
        std::borrow::Cow::Owned(crate::flow::plain_label(&s.replace("\\n", "\n"), crate::flowchart::LabelType::Text))
    } else {
        std::borrow::Cow::Borrowed(s)
    }
}

/// `<svg …>` with its viewBox, `<title>`, `<desc>` and a background rectangle
pub(crate) fn open(o: &mut String, x: f32, y: f32, w: f32, h: f32, font: &str, size: f32, bg: &str, acc_title: &str, acc_descr: &str, name: &str) {
    o.push_str("<svg xmlns=\"http://www.w3.org/2000/svg\" role=\"img\" aria-roledescription=\"");
    o.push_str(name);
    o.push_str("\" viewBox=\"");
    for (i, v) in [x, y, w, h].into_iter().enumerate() {
        if i > 0 {
            o.push(' ');
        }
        num(o, v);
    }
    o.push_str("\" width=\"");
    num(o, w);
    o.push_str("\" height=\"");
    num(o, h);
    o.push_str("\" font-family=\"");
    esc(font, o);
    o.push_str("\" font-size=\"");
    num(o, size);
    o.push_str("\">");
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
    o.push_str("<rect x=\"");
    num(o, x);
    o.push_str("\" y=\"");
    num(o, y);
    o.push_str("\" width=\"");
    num(o, w);
    o.push_str("\" height=\"");
    num(o, h);
    o.push_str("\" fill=\"");
    o.push_str(bg);
    o.push_str("\"/>");
}

/// `<text x y fill [anchor] [size] [weight]>…</text>`, one `<tspan>`-free line per call
pub(crate) fn text(o: &mut String, x: f32, y: f32, fill: &str, anchor: &str, extra: &str, s: &str) {
    o.push_str("<text x=\"");
    num(o, x);
    o.push_str("\" y=\"");
    num(o, y);
    o.push_str("\" fill=\"");
    o.push_str(fill);
    o.push('"');
    if anchor != "start" {
        o.push_str(" text-anchor=\"");
        o.push_str(anchor);
        o.push('"');
    }
    if !extra.is_empty() {
        o.push(' ');
        o.push_str(extra);
    }
    o.push('>');
    esc(s, o);
    o.push_str("</text>");
}

pub(crate) fn font_attr(look: &crate::look::Look) -> &str {
    &look.font
}
