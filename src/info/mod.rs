//! Mermaid `info` diagrams: a port of Mermaid 13's `diagram-info` front end (the lexer rules of
//! its Chevrotain grammar, `info.langium` with `common.langium`, and the rule parser), tested
//! against Mermaid's own parser on its test corpus (`tests/conformance_info.rs`).
//!
//! [`parse`] gives the same accept/reject decision and the same model as Mermaid's `prepare()`.
//! [`render`] draws what `info` draws: one line, `v<version>`, 32 px, in a 400 x 100 canvas. The
//! version is the Mermaid release this renderer matches ([`MERMAID_VERSION`]), not diagrid's own.
//!
//! ```
//! let r = diagrid::info::render("info showInfo", "default", false).unwrap();
//! assert!(r.svg.contains("v13.0.0"));
//! ```
//!
//! The text preparation, YAML reader and entity decoder this and the other front ends read their
//! text through live in `crate::shared`.


use serde::Serialize;

use crate::look::Look;
use crate::text::Metrics;
use crate::shared::prep::{self, Opts};

/// the Mermaid release this renderer is checked against, drawn by `info`
pub const MERMAID_VERSION: &str = "13.0.0-beta.6";

/// What Mermaid's info parser builds (`prepare(src).parse.model`, minus its warnings).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Document {
    #[serde(rename = "showInfo")]
    pub show_info: bool,
    /// the in-text `title` if non-empty, else the front matter's; absent when neither
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum K {
    ShowInfo,
    Info,
    AccDescr,
    AccTitle,
    Title,
    Newline,
    Error,
}

struct Tok {
    k: K,
    s: usize,
    e: usize,
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

fn is_space_at(t: &str, i: usize) -> bool {
    t[i..].chars().next().is_some_and(crate::shared::yaml::is_js_space)
}

fn boundary(t: &str, q: usize) -> bool {
    q >= t.len() || is_space_at(t, q) || t[q..].starts_with("%%")
}

fn blanks(t: &str, mut q: usize) -> usize {
    while t.as_bytes().get(q).copied().is_some_and(is_blank) {
        q += 1;
    }
    q
}

fn line_tail(t: &str, q: usize) -> usize {
    let b = t.as_bytes();
    let mut j = q;
    while j < b.len() {
        if b[j] == b'\n' || b[j] == b'\r' || (b[j] == b'%' && b.get(j + 1) == Some(&b'%')) {
            break;
        }
        j += 1;
    }
    j
}

/// the closer of a YAML block or directive: a line break, a blank or the end
fn closer(t: &str, q: usize) -> Option<usize> {
    match t.as_bytes().get(q) {
        Some(b'\n') => Some(q + 1),
        Some(b'\r') => Some(if t.as_bytes().get(q + 1) == Some(&b'\n') { q + 2 } else { q + 1 }),
        None => Some(q),
        _ => is_space_at(t, q).then_some(q),
    }
}

fn newline_len(t: &str, q: usize) -> usize {
    match t.as_bytes().get(q) {
        Some(b'\n') => 1,
        Some(b'\r') => 1 + usize::from(t.as_bytes().get(q + 1) == Some(&b'\n')),
        _ => 0,
    }
}

/// the end of an `accDescr` after the keyword: `[\t ]*:` and the rest of the line, or `\s*{[^}]*}`
fn acc_descr(t: &str, r: usize) -> Option<usize> {
    let c = blanks(t, r);
    if t.as_bytes().get(c) == Some(&b':') {
        return Some(line_tail(t, c + 1));
    }
    let mut b = r;
    while b < t.len() && is_space_at(t, b) {
        b += t[b..].chars().next().unwrap().len_utf8();
    }
    if t.as_bytes().get(b) != Some(&b'{') {
        return None;
    }
    t[b + 1..].find('}').map(|p| b + 1 + p + 1)
}

/// ACC_DESCR, ACC_TITLE and TITLE, which all start `[\t ]*` and a keyword
fn accessibility(t: &str, p: usize) -> Option<(K, usize)> {
    let q = blanks(t, p);
    let rest = &t[q..];
    if rest.starts_with("accDescr") {
        if let Some(e) = acc_descr(t, q + 8) {
            return Some((K::AccDescr, e));
        }
    }
    if rest.starts_with("accTitle") {
        let r = blanks(t, q + 8);
        if t.as_bytes().get(r) == Some(&b':') {
            return Some((K::AccTitle, line_tail(t, r + 1)));
        }
    }
    if rest.starts_with("title") {
        let r = q + 5;
        return Some((K::Title, if t.as_bytes().get(r).copied().is_some_and(is_blank) { line_tail(t, r + 1) } else { r }));
    }
    None
}

/// `---[\t ]*\r?\n(?:[\S\s]*?\r?\n)?---(?:\r?\n|(?!\S))`
fn yaml_block(t: &str, p: usize) -> Option<usize> {
    if !t[p..].starts_with("---") {
        return None;
    }
    let b = blanks(t, p + 3);
    let nl = newline_len(t, b);
    if nl == 0 {
        return None;
    }
    let body = b + nl;
    let by = t.as_bytes();
    let mut k = body + 1;
    while k < by.len() {
        if (by[k - 1] == b'\n' || by[k - 1] == b'\r') && t[k..].starts_with("---") {
            if let Some(e) = closer(t, k + 3) {
                return Some(e);
            }
        }
        k += 1;
    }
    if t[body..].starts_with("---") {
        return closer(t, body + 3);
    }
    None
}

/// `%%{[\S\s]*?}%%(?:\r?\n|(?!\S))`
fn directive(t: &str, p: usize) -> Option<usize> {
    if t.as_bytes().get(p + 2) != Some(&b'{') {
        return None;
    }
    let mut from = p + 3;
    while let Some(i) = t[from..].find("}%%") {
        let k = from + i;
        if let Some(e) = closer(t, k + 3) {
            return Some(e);
        }
        from = k + 1;
    }
    None
}

fn lex(t: &str) -> Vec<Tok> {
    let mut out = Vec::new();
    let b = t.as_bytes();
    let n = t.len();
    let mut p = 0;
    // leading blanks were trimmed by the preparation
    let mut error: Option<usize> = None;
    while p < n {
        let found: Option<(Option<K>, usize)> = (|| {
            if t[p..].starts_with("showInfo") && boundary(t, p + 8) {
                return Some((Some(K::ShowInfo), p + 8));
            }
            if t[p..].starts_with("info") && boundary(t, p + 4) {
                return Some((Some(K::Info), p + 4));
            }
            if let Some((k, e)) = accessibility(t, p) {
                return Some((Some(k), e));
            }
            let c = b[p];
            if c == b'\n' || c == b'\r' {
                return Some((Some(K::Newline), p + newline_len(t, p)));
            }
            if is_blank(c) {
                return Some((None, blanks(t, p)));
            }
            if c == b'-' {
                return yaml_block(t, p).map(|e| (None, e));
            }
            if c == b'%' && b.get(p + 1) == Some(&b'%') {
                if let Some(e) = directive(t, p) {
                    return Some((None, e));
                }
                let e = b[p + 2..].iter().position(|&x| x == b'\n' || x == b'\r').map_or(n, |i| p + 2 + i);
                return Some((None, e));
            }
            None
        })();
        match found {
            None => {
                error.get_or_insert(p);
                p += t[p..].chars().next().unwrap().len_utf8();
            }
            Some((k, e)) => {
                if let Some(s) = error.take() {
                    out.push(Tok { k: K::Error, s, e: p });
                }
                if let Some(k) = k {
                    out.push(Tok { k, s: p, e });
                }
                p = e.max(p + 1);
            }
        }
    }
    if let Some(s) = error {
        out.push(Tok { k: K::Error, s, e: n });
    }
    out
}

pub(crate) fn one_line(text: &str) -> String {
    let t = text.trim_matches(crate::shared::yaml::is_js_space);
    let b = t.as_bytes();
    if !b.windows(2).any(|w| is_blank(w[0]) && is_blank(w[1])) {
        return t.to_string();
    }
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    while i < b.len() {
        if is_blank(b[i]) && b.get(i + 1).copied().is_some_and(is_blank) {
            while b.get(i).copied().is_some_and(is_blank) {
                i += 1;
            }
            out.push(' ');
        } else {
            let c = t[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// `accDescr { ... }`: each line trimmed, blank lines dropped, blank runs as one space
pub(crate) fn acc_descr_value(image: &str) -> String {
    let j = image.find("accDescr").unwrap() + 8;
    let after = image[j..].trim_start_matches([' ', '\t']);
    if let Some(v) = after.strip_prefix(':') {
        return one_line(v);
    }
    let body = &image[image.find('{').unwrap() + 1..image.rfind('}').unwrap()];
    let joined = drop_line_ends(&drop_line_starts(body));
    let blanks_done = collapse_blanks(&joined);
    // `/[\n\r]{2,}/g` -> `\n`
    let mut out = String::with_capacity(blanks_done.len());
    let mut run = 0;
    for c in blanks_done.chars() {
        if c == '\n' || c == '\r' {
            run += 1;
            if run == 1 {
                out.push(c);
            } else if run == 2 {
                out.pop();
                out.push('\n');
            }
        } else {
            run = 0;
            out.push(c);
        }
    }
    out
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `.replace(/^\s*/gm, '')`: the whitespace at each line start goes, and a run of it takes the
/// empty lines after it along
fn drop_line_starts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    loop {
        rest = rest.trim_start_matches(crate::shared::yaml::is_js_space);
        match rest.find(is_line_end) {
            None => {
                out.push_str(rest);
                return out;
            }
            Some(p) => {
                let n = p + rest[p..].chars().next().unwrap().len_utf8();
                out.push_str(&rest[..n]);
                rest = &rest[n..];
            }
        }
    }
}

/// `.replace(/\s+$/gm, '')`: in each whitespace run, the part before its last line end goes (all
/// of it at the end of the text); a run with no line end after its first character stays
fn drop_line_ends(text: &str) -> String {
    let cs: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < cs.len() {
        if !crate::shared::yaml::is_js_space(cs[i]) {
            out.push(cs[i]);
            i += 1;
            continue;
        }
        let a = i;
        while i < cs.len() && crate::shared::yaml::is_js_space(cs[i]) {
            i += 1;
        }
        if i == cs.len() {
            break;
        }
        // last line end after the run's first character
        let keep_from = (a + 1..i).rev().find(|&j| is_line_end(cs[j])).unwrap_or(a);
        out.extend(&cs[keep_from..i]);
    }
    out
}

fn collapse_blanks(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if is_blank(b[i]) {
            let mut j = i;
            while j < b.len() && is_blank(b[j]) {
                j += 1;
            }
            out.push(if j - i >= 2 { ' ' } else { b[i] as char });
            i = j;
        } else {
            let c = s[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// Parse a Mermaid info diagram.
pub fn parse(src: &str) -> Result<Document, String> {
    if src.len() > 50_000 {
        let n = src.encode_utf16().count();
        if n > 50_000 {
            return Err(format!("The diagram text is {n} characters long, over the limit of 50000."));
        }
    }
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    let text = &prepared.text;
    // Mermaid's detector: the text, after front matter, directives and comments, starts with `info`
    if !crate::shared::prep::detect_start(text).starts_with("info") {
        return Err("No diagram type detected: an info diagram starts with `info`.".into());
    }
    let toks = lex(text);
    let raw = |t: &Tok| crate::shared::entities::decode_placeholders(&text[t.s..t.e]).into_owned();
    let mut i = 0;
    let k = |i: usize| toks.get(i).map(|t| t.k);
    let fail = |i: usize, what: &str| -> String {
        let found = toks.get(i).map_or("the end of the text".to_string(), |t| format!("`{}`", text[t.s..t.e].trim().chars().take(24).collect::<String>()));
        format!("Expected {what}, found {found}.")
    };
    while k(i) == Some(K::Newline) {
        i += 1;
    }
    if k(i) != Some(K::Info) {
        return Err(fail(i, "`info`"));
    }
    i += 1;
    while k(i) == Some(K::Newline) {
        i += 1;
    }
    let mut show_info = false;
    if k(i) == Some(K::ShowInfo) {
        show_info = true;
        i += 1;
    }
    let (mut title, mut acc_title, mut acc_descr) = (String::new(), String::new(), String::new());
    loop {
        match k(i) {
            None => break,
            Some(K::Newline) => i += 1,
            Some(kind @ (K::Title | K::AccTitle | K::AccDescr)) => {
                let r = raw(&toks[i]);
                let trimmed = r.trim_start_matches([' ', '\t']);
                match kind {
                    K::Title => title = one_line(&trimmed[5..]),
                    K::AccTitle => acc_title = one_line(&trimmed[trimmed.find(':').unwrap() + 1..]),
                    _ => acc_descr = acc_descr_value(trimmed),
                }
                i += 1;
                // EOL: a line break or the end
                match k(i) {
                    None | Some(K::Newline) => {}
                    _ => return Err(fail(i, "a line break")),
                }
            }
            _ => return Err(fail(i, "`title`, `accTitle:` or `accDescr`")),
        }
    }
    let title = Some(title).filter(|t| !t.is_empty()).or(prepared.title.filter(|t| !t.is_empty()));
    Ok(Document { show_info, title, acc_title, acc_descr })
}

/// What [`render`] gives back.
pub struct Rendered {
    pub svg: String,
    /// things the text says that the drawing leaves out
    pub notes: Vec<String>,
    /// milliseconds spent parsing and building, laying out, and writing the SVG
    pub phases: (f64, f64, f64),
}

fn esc(s: &str, o: &mut String) {
    for c in s.chars() {
        match c {
            '&' => o.push_str("&amp;"),
            '<' => o.push_str("&lt;"),
            '>' => o.push_str("&gt;"),
            '"' => o.push_str("&quot;"),
            c => o.push(c),
        }
    }
}

/// Draw an info diagram: Mermaid's own picture, the version in a 400 x 100 canvas. `theme` is a
/// preset name or theme file (see [`crate::look`]); `fast` changes nothing here.
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    use std::fmt::Write;
    let t0 = std::time::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse(src)?;
    let t1 = t0.elapsed();
    // Mermaid's canvas: 400 x 100, text at (100, 40), 32 px, grown where the text runs past it
    let metrics = Metrics::new(include_bytes!("../../assets/Arimo.ttf"));
    let text = format!("v{MERMAID_VERSION}");
    let half = metrics.width(&text, 32.0) / 2.0;
    let left = (100.0 - half).min(0.0).floor();
    let right = (100.0 + half).max(400.0).ceil();
    let (w, h) = (right - left, 100.0);
    let mut o = String::with_capacity(512);
    let _ = write!(o, "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"{left} 0 {w} {h}\" width=\"{w}\" height=\"{h}\" role=\"img\" aria-roledescription=\"info\" font-family=\"{}\">", look.font);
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
    let _ = write!(o, "<rect x=\"{left}\" y=\"0\" width=\"{w}\" height=\"{h}\" fill=\"{}\"/>", look.bg);
    let _ = write!(o, "<text class=\"version\" x=\"100\" y=\"40\" font-size=\"32\" text-anchor=\"middle\" fill=\"{}\">{text}</text></svg>", look.text);
    let mut notes = Vec::new();
    if doc.title.is_some() {
        notes.push("the title is not drawn (Mermaid draws it nowhere)".into());
    }
    let t2 = t0.elapsed();
    let ms = |d: std::time::Duration| d.as_secs_f64() * 1000.0;
    Ok(Rendered { svg: o, notes, phases: (ms(t1), 0.0, ms(t2 - t1)) })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn headers() {
        assert!(parse("info").unwrap().show_info == false);
        assert!(parse("info showInfo").unwrap().show_info);
        assert!(parse("info\n\nshowInfo\n").unwrap().show_info);
        assert!(parse("infox").is_err());
        assert!(parse("info showInfo showInfo").is_err());
        assert!(parse("Info").is_err());
    }

    #[test]
    fn texts() {
        let d = parse("info\n  title  A   B\naccTitle: x\naccDescr { l1\n\n  l2 }").unwrap();
        assert_eq!((d.title.as_deref(), d.acc_title.as_str(), d.acc_descr.as_str()), (Some("A B"), "x", "l1\nl2"));
    }

    #[test]
    fn draws_the_version() {
        let r = render("info", "default", false).unwrap();
        assert!(r.svg.contains(MERMAID_VERSION));
    }
}
