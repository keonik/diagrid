//! Mermaid's packet grammar over its tokens (`packet.langium` and `common.langium`):
//!
//! ```text
//! Packet: NEWLINE* ("packet" | "packet-beta") (TitleAndAccessibilities | PacketBlock | NEWLINE)*
//! PacketBlock: (INT ("-" INT)? | "+" INT) ":" STRING EOL
//! TitleAndAccessibilities: ((ACC_DESCR | ACC_TITLE | TITLE) EOL)+
//! EOL: NEWLINE+ | EOF
//! ```
//!
//! then the checks Mermaid's `populate` makes on each field's bits (a range does not end below its
//! start, each field starts right after the one before it, `+0` is not a width) and the split of
//! fields into rows.

use serde_json::Value;

use super::lex::{T, Tok, lex};
use super::model::{Document, Field, RowSplitter};
use super::Limits;
use crate::sankey::util::{config_section, cook, js_number};
use crate::sankey::yaml::is_js_space;

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// `text.trim().replace(/[\t ]{2,}/g, ' ')`
fn one_line(text: &str) -> String {
    let t = js_trim(text);
    let mut out = String::with_capacity(t.len());
    let mut chars = t.chars().peekable();
    while let Some(c) = chars.next() {
        if is_blank(c) {
            let mut n = 1;
            while chars.peek().is_some_and(|&d| is_blank(d)) {
                chars.next();
                n += 1;
            }
            if n >= 2 { out.push(' ') } else { out.push(c) }
        } else {
            out.push(c);
        }
    }
    out
}

/// `.replace(/^\s*/gm, '')`: the whitespace at each line start goes, and a run of it takes the
/// empty lines after it along
fn drop_line_starts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(is_js_space);
        match rest.find(['\n', '\r', '\u{2028}', '\u{2029}']) {
            None => {
                out.push_str(rest);
                return out;
            }
            Some(i) => {
                let n = i + rest[i..].chars().next().map_or(1, char::len_utf8);
                out.push_str(&rest[..n]);
                rest = &rest[n..];
            }
        }
    }
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `.replace(/\s+$/gm, '')`: in each whitespace run, the part before its last line end goes (all of
/// it at the end of the text); a run with no line end after its first character stays
fn drop_line_ends(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let n = chars.len();
    let mut i = 0;
    while i < n {
        if !is_js_space(chars[i].1) {
            out.push(chars[i].1);
            i += 1;
            continue;
        }
        let a = i;
        while i < n && is_js_space(chars[i].1) {
            i += 1;
        }
        if i == n {
            break;
        }
        // the last line end of the run after its first character
        let last = (a + 1..i).rev().find(|&k| is_line_end(chars[k].1)).unwrap_or(a);
        for &(_, c) in &chars[last..i] {
            out.push(c);
        }
    }
    out
}

fn title_value(image: &str) -> String {
    let at = image.find("title").map_or(0, |i| i + 5);
    one_line(&image[at..])
}

fn acc_title_value(image: &str) -> String {
    let from = image.find("accTitle").unwrap_or(0);
    let at = image[from..].find(':').map_or(0, |i| from + i + 1);
    one_line(&image[at..])
}

fn acc_descr_value(image: &str) -> String {
    let mut j = image.find("accDescr").map_or(0, |i| i + 8);
    while image[j..].starts_with(is_blank) {
        j += 1;
    }
    if image[j..].starts_with(':') {
        return one_line(&image[j + 1..]);
    }
    let open = image[j..].find('{').map_or(j, |i| j + i + 1);
    let close = image.rfind('}').unwrap_or(image.len()).max(open);
    let body = &image[open..close];
    let s = drop_line_ends(&drop_line_starts(body));
    // .replace(/[\t ]{2,}/g, ' ').replace(/[\n\r]{2,}/g, '\n')
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if is_blank(c) {
            let mut n = 1;
            while chars.peek().is_some_and(|&d| is_blank(d)) {
                chars.next();
                n += 1;
            }
            if n >= 2 { out.push(' ') } else { out.push(c) }
        } else if c == '\n' || c == '\r' {
            let mut n = 1;
            while chars.peek().is_some_and(|&d| d == '\n' || d == '\r') {
                chars.next();
                n += 1;
            }
            if n >= 2 { out.push('\n') } else { out.push(c) }
        } else {
            out.push(c);
        }
    }
    out
}

/// the `\x` escapes Langium's string converter knows; any other `\x` is `x`
fn string_value(image: &str) -> String {
    let body = &image[1..image.len() - 1];
    if !body.contains('\\') {
        return body.to_string();
    }
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('v') => out.push('\u{b}'),
            Some('0') => out.push('\0'),
            Some(x) => out.push(x),
            None => {}
        }
    }
    out
}

/// whether a string as written, quotes included, is a markdown string: a backtick right inside
/// each quote and none between them
fn is_markdown(image: &str) -> bool {
    let b = image.as_bytes();
    b.len() >= 4 && b[1] == b'`' && b[b.len() - 2] == b'`' && !image[2..image.len() - 2].contains('`')
}

/// the `packet.bitsPerRow` the diagram sets, when it is a whole number of 1 or more
fn bits_per_row(src: &str) -> usize {
    let section = config_section(src, "packet");
    let Some(v) = section.get("bitsPerRow") else { return 32 };
    let n = match v {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) if !s.trim().is_empty() => js_number(s),
        _ => f64::NAN,
    };
    if n.is_finite() && n >= 1.0 && n.fract() == 0.0 && n <= 1.0e15 { n as usize } else { 32 }
}

struct Parser<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    i: usize,
}

impl Parser<'_> {
    fn kind(&self) -> T {
        self.toks[self.i].kind
    }

    fn raw(&self, j: usize) -> &str {
        &self.text[self.toks[j].a..self.toks[j].b]
    }

    fn number(&self, j: usize) -> f64 {
        self.raw(j).parse::<f64>().unwrap_or(f64::NAN)
    }

    fn expect(&mut self, k: T, what: &str) -> Result<usize, String> {
        if self.kind() != k {
            return Err(format!("Expected {what}, got {:?} at offset {}.", self.kind(), self.toks[self.i].a));
        }
        self.i += 1;
        Ok(self.i - 1)
    }

    /// `EOL`: a line break, or the end of the text
    fn line_end(&mut self) -> Result<(), String> {
        match self.kind() {
            T::Eof => Ok(()),
            T::Newline => {
                self.i += 1;
                Ok(())
            }
            k => Err(format!("Expected a line break or the end of the text, got {k:?}: put each field and statement on a line of its own.")),
        }
    }
}

pub(crate) fn parse_text(src: &str, text: &str, title: Option<String>, limits: &Limits) -> Result<Document, String> {
    let toks = lex(text).ok_or("Unexpected character: no packet token matches the text.")?;
    let mut p = Parser { text, toks, i: 0 };
    let bpr = bits_per_row(src);
    let mut rows = RowSplitter::new(bpr);
    let (mut in_title, mut acc_title, mut acc_descr) = (String::new(), String::new(), String::new());
    // the header
    while p.kind() == T::Newline {
        p.i += 1;
    }
    if !matches!(p.kind(), T::Packet | T::PacketBeta) {
        return Err("Expected `packet`: a diagram starts with `packet` or `packet-beta`.".into());
    }
    p.i += 1;
    let mut last_bit: f64 = -1.0;
    let mut field_count = 0usize;
    loop {
        match p.kind() {
            T::Eof => break,
            T::Newline => p.i += 1,
            T::Title | T::AccTitle | T::AccDescr => {
                let k = p.kind();
                let image = cook(p.raw(p.i)).into_owned();
                p.i += 1;
                match k {
                    T::Title => in_title = title_value(&image),
                    T::AccTitle => acc_title = acc_title_value(&image),
                    _ => acc_descr = acc_descr_value(&image),
                }
                p.line_end()?;
            }
            T::Int | T::Plus => {
                // `INT ("-" INT)? | "+" INT`
                let (mut s, mut e, mut width): (Option<f64>, Option<f64>, Option<f64>) = (None, None, None);
                if p.kind() == T::Plus {
                    p.i += 1;
                    let n = p.expect(T::Int, "a number of bits after `+`")?;
                    width = Some(p.number(n));
                } else {
                    let first = p.i;
                    p.i += 1;
                    s = Some(p.number(first));
                    if p.kind() == T::Int {
                        return Err("A bit number has no leading zeros, and a range is written `0-15`.".into());
                    }
                    if p.kind() == T::Dash {
                        p.i += 1;
                        let n = p.expect(T::Int, "the last bit")?;
                        e = Some(p.number(n));
                    }
                }
                // v12's checks, in its order
                if let (Some(s), Some(e)) = (s, e) {
                    if e < s {
                        return Err(format!("Packet block {s} - {e} is invalid. End must be greater than start."));
                    }
                }
                let next = last_bit + 1.0;
                let start = s.unwrap_or(next);
                let end = e.unwrap_or(start + width.unwrap_or(1.0) - 1.0);
                if width == Some(0.0) {
                    return Err(format!("Packet block {start} is invalid. Cannot have a zero bit field."));
                }
                last_bit = end;
                if start != next {
                    return Err(format!("Packet block {start} - {} is not contiguous. It should start from {next}.", e.unwrap_or(start)));
                }
                p.expect(T::Colon, "`:` and a label")?;
                let j = p.expect(T::Str, "a label in quotes, such as `\"Source Port\"`")?;
                let image = cook(p.raw(j)).into_owned();
                field_count += 1;
                if field_count > limits.max_nodes {
                    return Err(format!("The diagram has more than {} fields, the limit.", limits.max_nodes));
                }
                rows.add(Field { start, end, bits: end - start + 1.0, label: string_value(&image), markdown: is_markdown(&image) });
                p.line_end()?;
            }
            k => return Err(format!("Expected a field such as `0-15: \"Source Port\"`, or `title`, `accTitle` or `accDescr`, got {k:?}.")),
        }
    }
    let (fields, rows) = rows.finish();
    let title = if in_title.is_empty() { title } else { Some(in_title) };
    Ok(Document { fields, rows, bits_per_row: bpr, title, acc_title, acc_descr })
}
