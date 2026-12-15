//! Labels: text read as Mermaid reads it (entities decoded, `<br>` and a written `\n` line
//! breaks, runs of blanks collapsed), wrapped at a width when asked, and measured with the real
//! font (Arimo) so the layout needs no browser.

use std::borrow::Cow;

use crate::text::Metrics;

/// line height and baseline as ratios of the text size (Arimo)
const LINE: f64 = 1.15;
const ASCENT: f64 = 0.905;

#[derive(Clone, Debug)]
pub struct Label {
    pub lines: Vec<String>,
    pub width: f64,
    pub height: f64,
    pub line_height: f64,
    /// from the top of a line to its baseline
    pub baseline: f64,
    pub size: f64,
}

pub struct Measure<'a> {
    m: &'a Metrics<'a>,
    asc: [f32; 128],
    size: f64,
    /// `markdownAlwaysOn`: every label is markdown
    markdown: bool,
}

impl<'a> Measure<'a> {
    pub fn new(m: &'a Metrics<'a>, size: f64, markdown: bool) -> Self {
        let mut asc = [0.0; 128];
        let mut b = [0u8; 4];
        // Mermaid's tables hold advances in thousandths of an em
        for (i, a) in asc.iter_mut().enumerate().skip(32) {
            *a = m.width((i as u8 as char).encode_utf8(&mut b), 1000.0).round() * size as f32 / 1000.0;
        }
        Measure { m, asc, size, markdown }
    }

    pub fn w(&self, s: &str) -> f64 {
        let mut t = 0.0f32;
        for c in s.chars() {
            if (c as u32) < 128 {
                t += self.asc[c as usize];
            } else {
                let mut b = [0u8; 4];
                t += self.m.width(c.encode_utf8(&mut b), 1000.0).round() * self.size as f32 / 1000.0;
            }
        }
        t as f64
    }

    /// `text` as read by Mermaid's label handler: a quoted markdown string (`"` + backtick ... backtick +
    /// `"`) is markdown, a written `\n` is a line break as `<br>` is, breaks at the end go, the formatting
    /// tags (`<b>`, `<i>`, ...) are not drawn and other tags stay as written, character references decode
    fn read<'t>(&self, text: &'t str) -> Cow<'t, str> {
        let mut text = text;
        let mut md = self.markdown;
        if !text.contains(['<', '&', '\\', '`', '*', '_', '[']) && !text.ends_with(|c: char| c <= ' ' || c == '>') {
            return Cow::Borrowed(text);
        }
        if let Some(inner) = text.trim().strip_prefix("\"`").and_then(|t| t.strip_suffix("`\"")).filter(|t| !t.contains('`')) {
            text = inner;
            md = true;
        }
        let b = text.as_bytes();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        let mut math = false;
        while i < b.len() {
            match b[i] {
                b'$' if b.get(i + 1) == Some(&b'$') => {
                    math = !math;
                    out.push_str("$$");
                    i += 2;
                }
                b'\\' if !math && matches!(b.get(i + 1), Some(b'n' | b'N')) => {
                    out.push('\n');
                    i += 2;
                }
                b'\\' if md && b.get(i + 1).is_some_and(|c| c.is_ascii_punctuation()) => {
                    out.push(b[i + 1] as char);
                    i += 2;
                }
                b'<' => {
                    if let Some(len) = tag_at(text, i, &mut out) {
                        i += len;
                    } else {
                        out.push('<');
                        i += 1;
                    }
                }
                b'&' => match entity_at(&text[i..]) {
                    Some((s, len)) => {
                        out.push_str(s.as_ref());
                        i += len;
                    }
                    None => {
                        out.push('&');
                        i += 1;
                    }
                },
                b'*' | b'_' | b'`' | b'[' if md => {
                    i += markdown_at(text, i, &mut out);
                }
                _ => {
                    let c = text[i..].chars().next().unwrap();
                    out.push(c);
                    i += c.len_utf8();
                }
            }
        }
        // breaks and blanks at the end go
        while out.ends_with(|c: char| c <= ' ') {
            out.pop();
        }
        Cow::Owned(out)
    }

    /// a label laid out in `max` px (wrapped at spaces; a word wider than that is split between
    /// characters, or kept whole with `keep_words`); `frame` adds text around it once read
    pub fn label(&self, text: &str, max: f64, keep_words: bool, frame: Option<&dyn Fn(&str) -> String>) -> Label {
        let read = self.read(text);
        let read: Cow<str> = match frame {
            Some(f) => Cow::Owned(f(&read)),
            None => read,
        };
        let mut lines: Vec<String> = Vec::new();
        if !read.is_empty() {
            let max = if max.is_finite() { Some(if max > 0.0 { max } else { 1.0 }) } else { None };
            for para in read.split('\n') {
                self.wrap(para, max, keep_words, &mut lines);
            }
        }
        // line breaks at the end of the text make no empty lines
        while lines.last().is_some_and(|l| l.is_empty()) && lines.len() > 1 {
            lines.pop();
        }
        if lines.len() == 1 && lines[0].is_empty() {
            lines.clear();
        }
        let width = lines.iter().map(|l| self.w(l)).fold(0.0, f64::max);
        let line_height = self.size * LINE;
        Label { height: lines.len() as f64 * line_height, lines, width, line_height, baseline: self.size * ASCENT, size: self.size }
    }

    fn wrap(&self, para: &str, max: Option<f64>, keep: bool, out: &mut Vec<String>) {
        // runs of blanks are one space
        let mut p = String::with_capacity(para.len());
        let mut blank = false;
        for c in para.chars() {
            if c == ' ' || c == '\t' {
                if !blank {
                    p.push(' ');
                }
                blank = true;
            } else {
                p.push(c);
                blank = false;
            }
        }
        let p = p.trim_matches(' ');
        let Some(max) = max else {
            out.push(p.to_string());
            return;
        };
        if self.w(p) <= max {
            out.push(p.to_string());
            return;
        }
        let mut line = String::new();
        let mut line_w = 0.0;
        let space = self.w(" ");
        for word in p.split(' ') {
            let ww = self.w(word);
            if !line.is_empty() && line_w + space + ww > max {
                out.push(std::mem::take(&mut line));
                line_w = 0.0;
            }
            if ww > max && !keep {
                // split between characters
                for c in word.chars() {
                    let mut b = [0u8; 4];
                    let cw = self.w(c.encode_utf8(&mut b));
                    if !line.is_empty() && line_w + cw > max {
                        out.push(std::mem::take(&mut line));
                        line_w = 0.0;
                    }
                    line.push(c);
                    line_w += cw;
                }
                continue;
            }
            if !line.is_empty() {
                line.push(' ');
                line_w += space;
            }
            line.push_str(word);
            line_w += ww;
        }
        if !line.is_empty() {
            out.push(line);
        }
    }
}

/// the four text sizes of a sequence diagram: participants, messages (and frames, boxes), notes
/// and the title
pub struct Tms<'a> {
    pub actor: Measure<'a>,
    pub message: Measure<'a>,
    pub note: Measure<'a>,
    pub title: Measure<'a>,
}

impl<'a> Tms<'a> {
    pub fn new(m: &'a Metrics<'a>, sizes: [f64; 4], markdown: bool) -> Self {
        Tms { actor: Measure::new(m, sizes[0], markdown), message: Measure::new(m, sizes[1], markdown), note: Measure::new(m, sizes[2], markdown), title: Measure::new(m, sizes[3], markdown) }
    }
}

/// the tags drawn as styling, which text here carries as plain text
const FORMAT_TAGS: &[&str] = &["b", "strong", "i", "em", "u", "s", "del", "strike", "sub", "sup", "a"];

/// A tag at `at` (`<`): a line break pushes `\n`, a formatting tag pushes nothing; returns the
/// length it takes, or None when the `<` is text (including a tag that is not drawn).
fn tag_at(text: &str, at: usize, out: &mut String) -> Option<usize> {
    let rest = &text[at + 1..];
    let close = rest.starts_with('/');
    let name_start = usize::from(close);
    let name_len = rest[name_start..].bytes().take_while(|c| c.is_ascii_alphanumeric()).count();
    if name_len == 0 {
        return None;
    }
    let name = rest[name_start..name_start + name_len].to_ascii_lowercase();
    let end = rest.find('>')?;
    if end < name_start + name_len {
        return None;
    }
    // what follows the name must be blanks, attributes or `/`
    let after = rest.as_bytes().get(name_start + name_len).copied()?;
    if !(after == b'>' || after == b'/' || after.is_ascii_whitespace()) {
        return None;
    }
    if name == "br" && !close {
        out.push('\n');
        return Some(end + 2);
    }
    FORMAT_TAGS.contains(&name.as_str()).then_some(end + 2)
}

/// Markdown at `at` (one of `*`, `_`, `` ` `` or `[`): emphasis, code and links keep their text and
/// lose their marks; returns how much of the source it took (a mark with no partner is text).
fn markdown_at(text: &str, at: usize, out: &mut String) -> usize {
    let rest = &text[at..];
    let c = rest.as_bytes()[0];
    match c {
        b'`' => {
            if let Some(e) = rest[1..].find('`') {
                out.push_str(&rest[1..1 + e]);
                return e + 2;
            }
        }
        b'*' | b'_' => {
            let n = rest.bytes().take_while(|&x| x == c).count();
            // `_` inside a word is not emphasis
            let prev = text[..at].chars().next_back();
            if (c == b'_' && prev.is_some_and(|p| p.is_alphanumeric())) || n > 2 {
                out.push_str(&rest[..n]);
                return n;
            }
            let mark = &rest[..n];
            if let Some(e) = rest[n..].find(mark).filter(|e| *e > 0) {
                let inner = &rest[n..n + e];
                if !inner.starts_with(' ') && !inner.ends_with(' ') {
                    out.push_str(inner);
                    return n + e + n;
                }
            }
            out.push_str(mark);
            return n;
        }
        _ => {
            // `[text](url "title")`
            if let Some(close) = rest.find("](") {
                if let Some(end) = rest[close..].find(')') {
                    out.push_str(&rest[1..close]);
                    return close + end + 1;
                }
            }
        }
    }
    let n = rest.chars().next().map_or(1, |c| c.len_utf8());
    out.push_str(&rest[..n]);
    n
}

/// `&name;`, `&#N;` or `&#xH;` at the start of `s`: the text and the length it replaces
fn entity_at(s: &str) -> Option<(Cow<'static, str>, usize)> {
    let b = s.as_bytes();
    let end = s.find(';').filter(|e| *e <= 32)?;
    let body = &s[1..end];
    if let Some(num) = body.strip_prefix('#') {
        let code = if let Some(h) = num.strip_prefix(['x', 'X']) { u32::from_str_radix(h, 16).ok()? } else if num.bytes().all(|c| c.is_ascii_digit()) && !num.is_empty() { num.parse().ok()? } else { return None };
        let c = if code > 0 && code <= 0x10ffff { char::from_u32(code).unwrap_or('\u{fffd}') } else { '\u{fffd}' };
        return Some((Cow::Owned(c.to_string()), end + 1));
    }
    if b.get(1).is_some_and(|c| c.is_ascii_alphabetic()) && body.bytes().all(|c| c.is_ascii_alphanumeric()) {
        return NAMED.iter().find(|(k, _)| *k == body).map(|(_, v)| (Cow::Borrowed(*v), end + 1));
    }
    None
}

const NAMED: &[(&str, &str)] = &[
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("nbsp", "\u{00a0}"),
    ("shy", "\u{00ad}"),
    ("copy", "©"),
    ("reg", "®"),
    ("deg", "°"),
    ("plusmn", "±"),
    ("times", "×"),
    ("divide", "÷"),
    ("middot", "·"),
    ("sect", "§"),
    ("para", "¶"),
    ("pound", "£"),
    ("yen", "¥"),
    ("cent", "¢"),
    ("laquo", "«"),
    ("raquo", "»"),
    ("apos", "'"),
    ("trade", "™"),
    ("bull", "•"),
    ("hellip", "…"),
    ("ndash", "–"),
    ("mdash", "—"),
    ("lsquo", "‘"),
    ("rsquo", "’"),
    ("ldquo", "“"),
    ("rdquo", "”"),
    ("euro", "€"),
    ("larr", "←"),
    ("rarr", "→"),
    ("uarr", "↑"),
    ("darr", "↓"),
    ("harr", "↔"),
    ("rArr", "⇒"),
    ("lArr", "⇐"),
    ("hArr", "⇔"),
    ("ne", "≠"),
    ("le", "≤"),
    ("ge", "≥"),
    ("infin", "∞"),
    ("check", "✓"),
    ("hearts", "♥"),
    ("colon", ":"),
    ("semi", ";"),
    ("vert", "|"),
    ("verbar", "|"),
    ("lpar", "("),
    ("rpar", ")"),
    ("lsqb", "["),
    ("rsqb", "]"),
    ("lcub", "{"),
    ("rcub", "}"),
    ("num", "#"),
    ("excl", "!"),
    ("quest", "?"),
    ("commat", "@"),
    ("equals", "="),
    ("plus", "+"),
    ("comma", ","),
    ("period", "."),
    ("sol", "/"),
    ("bsol", "\\"),
    ("grave", "`"),
    ("lowbar", "_"),
    ("percnt", "%"),
    ("dollar", "$"),
    ("ast", "*"),
];
