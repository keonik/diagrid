//! Small pieces the sankey, packet and block drawings share: text widths from the real font,
//! XML escaping, number writing without the formatting machinery, labels as plain text and the
//! merged `config` a diagram carries.

use std::borrow::Cow;

use serde_json::{Map, Value};

use crate::flow::plain_label;
use crate::flowchart::LabelType;
use crate::text::Metrics;

/// text widths from the real font at one size; ASCII is looked up in a table
pub(crate) struct Tm<'a> {
    asc: [f32; 128],
    m: &'a Metrics<'a>,
    size: f32,
}

impl<'a> Tm<'a> {
    pub(crate) fn new(m: &'a Metrics<'a>, size: f32) -> Self {
        let mut asc = [0.0; 128];
        let mut b = [0u8; 4];
        for (i, a) in asc.iter_mut().enumerate().skip(32) {
            *a = m.width((i as u8 as char).encode_utf8(&mut b), size);
        }
        Tm { asc, m, size }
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

    /// the widest line of `s`
    pub(crate) fn wide(&self, s: &str) -> f32 {
        s.split('\n').map(|l| self.w(l)).fold(0.0, f32::max)
    }
}

/// `s` escaped for XML text and attribute values; control characters go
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

/// `v` with at most two decimals, trailing zeros dropped; a value that is not finite is 0
pub(crate) fn n2(o: &mut String, v: f64) {
    let v = if v.is_finite() { v.clamp(-1.0e12, 1.0e12) } else { 0.0 };
    let t = (v * 100.0).round() as i64;
    if t < 0 {
        o.push('-');
    }
    let a = t.unsigned_abs();
    let (int, frac) = (a / 100, a % 100);
    let mut buf = [0u8; 24];
    let mut i = buf.len();
    let mut x = int;
    loop {
        i -= 1;
        buf[i] = b'0' + (x % 10) as u8;
        x /= 10;
        if x == 0 {
            break;
        }
    }
    o.push_str(std::str::from_utf8(&buf[i..]).unwrap_or("0"));
    if frac != 0 {
        o.push('.');
        o.push((b'0' + (frac / 10) as u8) as char);
        if frac % 10 != 0 {
            o.push((b'0' + (frac % 10) as u8) as char);
        }
    }
}

/// a label as drawn: entities decoded, `<br>` a line break, other tags gone
pub(crate) fn plain(s: &str) -> Cow<'_, str> {
    if s.contains(['<', '&', '\\']) {
        // a written `\n` is a line break too
        Cow::Owned(plain_label(&s.replace("\\n", "\n"), LabelType::Text))
    } else {
        Cow::Borrowed(s)
    }
}

/// JavaScript's `String(n)` for a finite number
pub(crate) fn js_num(v: f64) -> String {
    if v == 0.0 {
        return "0".into();
    }
    if v.abs() >= 1e21 || v.abs() < 1e-6 {
        let s = format!("{v:e}");
        return match s.split_once('e') {
            Some((m, e)) if !e.starts_with('-') => format!("{m}e+{e}"),
            _ => s,
        };
    }
    format!("{v}")
}

/// `into` with `from` merged in, key by key and deeply, as Mermaid merges its configs
pub(crate) fn merge(into: &mut Map<String, Value>, from: &Map<String, Value>) {
    for (k, v) in from {
        match (into.get_mut(k), v) {
            (Some(Value::Object(a)), Value::Object(b)) => merge(a, b),
            _ => {
                into.insert(k.clone(), v.clone());
            }
        }
    }
}

/// the section `name` of the diagram's merged config (front matter `config`, then each `init`
/// directive), empty when it sets none
pub(crate) fn config_section(src: &str, name: &str) -> Map<String, Value> {
    let mut out = Map::new();
    if !src.contains(name) {
        return out;
    }
    for c in crate::flowchart::configs(src) {
        if let Some(Value::Object(s)) = c.get(name) {
            merge(&mut out, s);
        }
    }
    out
}

/// a config length: a number, or a numeric string as its number; finite and at least `min`
pub(crate) fn length(v: &Value, min: f64) -> Option<f64> {
    let n = match v {
        Value::Number(n) => n.as_f64()?,
        Value::String(s) if !s.trim().is_empty() => s.trim().parse::<f64>().ok()?,
        _ => return None,
    };
    (n.is_finite() && n >= min).then_some(n)
}

/// the largest length a config may ask for: a drawing past it could not be shown anyway
pub(crate) const MAX_LEN: f64 = 100_000.0;
