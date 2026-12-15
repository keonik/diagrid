//! The sankey model: what Mermaid 13's parser builds (nodes in first-appearance order, links in
//! row order, the front matter's title), minus AST ids, warnings and source ranges.

use serde::{Serialize, Serializer};

/// a number as JSON: whole numbers without a fraction, and a value that is not finite as the text
/// JavaScript gives it (`NaN`, `Infinity`, `-Infinity`), since JSON has no such number
pub(crate) fn num<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.is_nan() {
        s.serialize_str("NaN")
    } else if v.is_infinite() {
        s.serialize_str(if *v > 0.0 { "Infinity" } else { "-Infinity" })
    } else if v.fract() == 0.0 && v.abs() < 9.0e15 {
        s.serialize_i64(*v as i64)
    } else {
        s.serialize_f64(*v)
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Node {
    /// the node's name: its field trimmed, `""` read as `"`
    pub id: String,
    /// a quoted field whose name is one pair of backticks around text without a backtick
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Link {
    pub source: String,
    pub target: String,
    /// `parseFloat` of the trimmed value field (`NaN` when it reads no number)
    #[serde(serialize_with = "num")]
    pub value: f64,
    /// the value the layout draws: `value`, or 0 when that is NaN, negative or infinite
    #[serde(serialize_with = "num")]
    pub flow: f64,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
pub struct Document {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

/// the length of the number at the start of `s` that JavaScript's `parseFloat` reads (its
/// `StrDecimalLiteral`); 0 when it reads none
pub(crate) fn number_end(s: &str) -> usize {
    let b = s.as_bytes();
    let sign = usize::from(matches!(b.first(), Some(b'+' | b'-')));
    if s[sign..].starts_with("Infinity") {
        return sign + 8;
    }
    let digits_end = |mut i: usize| {
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        i
    };
    let mut i = digits_end(sign);
    let mut digits = i - sign;
    if b.get(i) == Some(&b'.') {
        let j = digits_end(i + 1);
        digits += j - i - 1;
        if digits > 0 {
            i = j;
        }
    }
    if digits == 0 {
        return 0;
    }
    if !matches!(b.get(i), Some(b'e' | b'E')) {
        return i;
    }
    let at = if matches!(b.get(i + 1), Some(b'+' | b'-')) { i + 2 } else { i + 1 };
    let end = digits_end(at);
    if end > at { end } else { i }
}

/// JavaScript's `parseFloat` of a string with no leading blanks
pub(crate) fn parse_float(s: &str) -> f64 {
    let end = number_end(s);
    if end == 0 {
        return f64::NAN;
    }
    let t = &s[..end];
    if t.ends_with("Infinity") {
        return if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}
