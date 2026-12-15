//! Reading a label as Mermaid's label handler does: `\n` and `<br>` break lines, blank lines and
//! the breaks at the end go, entities decode, other tags are dropped.

use crate::flow::plain_label;
use crate::flowchart::LabelType;

fn collapse(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut space = true;
    for c in line.chars() {
        if c == ' ' || c == '\t' || c == '\u{a0}' && false {
            if !space {
                out.push(' ');
            }
            space = true;
        } else {
            out.push(c);
            space = false;
        }
    }
    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// the end of the blanks-and-newlines run in `s` that holds exactly the `\n\s*\n` of Mermaid
fn drop_blank_lines(s: &str) -> String {
    // `\n\s*\n` -> `\n`
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\n' {
            // find the end of a whitespace run after this newline that contains another newline
            let mut j = i + 1;
            let mut last_nl = None;
            while j < b.len() && (b[j] == b' ' || b[j] == b'\t' || b[j] == b'\n' || b[j] == b'\r') {
                if b[j] == b'\n' {
                    last_nl = Some(j);
                }
                j += 1;
            }
            out.push('\n');
            i = last_nl.map_or(i + 1, |l| l + 1);
        } else {
            let c = s[i..].chars().next().unwrap();
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}

/// the tags Mermaid's labels draw (`<br>` breaks the line; the others set the style, which this
/// drawing does not show, so they are dropped); any other `<` is text, hidden from the entity
/// decoder behind U+E000
fn read_tags(s: &str) -> String {
    const KNOWN: [&str; 12] = ["b", "strong", "i", "em", "sub", "sup", "u", "ins", "s", "strike", "del", "br"];
    if !s.contains('<') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find('<') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let body = after.strip_prefix('/').unwrap_or(after);
        let name_len = body.bytes().take_while(u8::is_ascii_alphabetic).count();
        let name = body[..name_len].to_ascii_lowercase();
        let mut consumed = 0;
        if KNOWN.contains(&name.as_str()) && name_len > 0 {
            // `<name(\s[^<>]*)?/?>`
            let tail = &body[name_len..];
            let (attrs, t2) = match tail.find(['<', '>']) {
                Some(i) if tail.as_bytes()[i] == b'>' => (&tail[..i], i),
                _ => ("", usize::MAX),
            };
            let attrs_ok = attrs.is_empty() || attrs.starts_with(|c: char| c.is_whitespace()) || attrs.trim() == "/";
            if t2 != usize::MAX && attrs_ok {
                consumed = at + 1 + (after.len() - body.len()) + name_len + t2 + 1;
                if name == "br" {
                    out.push('\n');
                }
            }
        }
        if consumed > 0 {
            rest = &rest[consumed..];
        } else {
            out.push('\u{e000}');
            rest = &rest[at + 1..];
        }
    }
    out.push_str(rest);
    out
}

pub(crate) fn read_lines(text: &str, markdown: bool) -> Vec<String> {
    let src = if markdown && text.len() >= 2 && text.starts_with('`') && text.ends_with('`') { &text[1..text.len() - 1] } else { text };
    let mut s = String::with_capacity(src.len());
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && matches!(b.get(i + 1), Some(b'n' | b'N')) {
            s.push_str("<br>");
            i += 2;
        } else {
            let c = src[i..].chars().next().unwrap();
            s.push(c);
            i += c.len_utf8();
        }
    }
    let s = drop_blank_lines(&s);
    let plain = plain_label(&read_tags(&s), if markdown { LabelType::Markdown } else { LabelType::Text });
    let plain = plain.replace('\u{e000}', "<");
    let mut lines: Vec<String> = plain.split(['\n', '\r']).map(collapse).collect();
    while lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    while lines.first().is_some_and(|l| l.is_empty()) && lines.len() > 1 {
        // a label that starts with a break keeps it (an empty first line)
        break;
    }
    lines
}

