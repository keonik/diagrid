//! Mermaid's sankey lexer (the rules and start conditions of its jison lexer) and grammar
//! (`SANKEY NEWLINE record { NEWLINE record } [EOF]`, a record being `field COMMA field COMMA
//! field`), followed by the checks Mermaid 13 adds: a cycle is an error, and a value that is not a
//! finite number of 0 or more counts as 0.

use std::collections::HashMap;

use super::model::{Document, Link, Node, parse_float};
use crate::shared::yaml::is_js_space;
use super::Limits;

#[derive(Clone, Copy, PartialEq, Debug)]
enum T {
    Sankey,
    Comma,
    Open,
    Close,
    Text,
    Escaped,
    Newline,
    Eof,
}

struct Tok {
    kind: T,
    a: usize,
    b: usize,
}

fn is_text(c: u8) -> bool {
    (0x20..=0x7e).contains(&c) && c != b'"' && c != b','
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// `word` (lower case) at `p`, matched without regard to case, then `\b`
fn keyword(s: &[u8], p: usize, word: &str) -> bool {
    let w = word.as_bytes();
    s.len() >= p + w.len() && s[p..p + w.len()].eq_ignore_ascii_case(w) && !s.get(p + w.len()).is_some_and(|&c| is_word(c))
}

fn lex(s: &[u8]) -> Result<Vec<Tok>, String> {
    let mut out: Vec<Tok> = Vec::with_capacity(s.len() / 4 + 4);
    let mut p = 0;
    // 0 initial, 1 csv, 2 quoted text
    let mut state = 0;
    let fail = |at: usize, what: &str| Err(format!("{what} at offset {at}"));
    while p < s.len() {
        let c = s[p];
        if state == 2 {
            if c == b'"' && s.get(p + 1) != Some(&b'"') {
                out.push(Tok { kind: T::Close, a: p, b: p + 1 });
                p += 1;
                state = 1;
                continue;
            }
            let mut e = p;
            while e < s.len() {
                let c = s[e];
                if c == b'"' {
                    if s.get(e + 1) == Some(&b'"') {
                        e += 2;
                    } else {
                        break;
                    }
                } else if is_text(c) || c == b',' || c == b'\n' {
                    e += 1;
                } else {
                    break;
                }
            }
            if e == p {
                return fail(p, "Only printable ASCII characters may be used");
            }
            out.push(Tok { kind: T::Escaped, a: p, b: e });
            p = e;
            continue;
        }
        if state == 0 {
            let w = if keyword(s, p, "sankey-beta") {
                11
            } else if keyword(s, p, "sankey") {
                6
            } else {
                0
            };
            if w > 0 {
                out.push(Tok { kind: T::Sankey, a: p, b: p + w });
                p += w;
                state = 1;
                continue;
            }
        }
        match c {
            b'\n' => {
                out.push(Tok { kind: T::Newline, a: p, b: p + 1 });
                p += 1;
            }
            b',' => {
                out.push(Tok { kind: T::Comma, a: p, b: p + 1 });
                p += 1;
            }
            b'"' => {
                out.push(Tok { kind: T::Open, a: p, b: p + 1 });
                p += 1;
                state = 2;
            }
            _ if is_text(c) => {
                let mut e = p + 1;
                while e < s.len() && is_text(s[e]) {
                    e += 1;
                }
                out.push(Tok { kind: T::Text, a: p, b: e });
                p = e;
            }
            _ => return fail(p, "Only printable ASCII characters may be used"),
        }
    }
    if state == 2 {
        return Err("Unclosed quote: a quoted field has no closing `\"`.".into());
    }
    out.push(Tok { kind: T::Eof, a: s.len(), b: s.len() });
    Ok(out)
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// a node's name: the field trimmed, `""` read as `"`
fn field_name(raw: &str) -> String {
    let t = js_trim(raw);
    if t.contains("\"\"") { t.replace("\"\"", "\"") } else { t.to_string() }
}

struct Field<'a> {
    raw: &'a str,
    quoted: bool,
}

/// the text v12's lexer received: blanks and line breaks trimmed off both ends of the whole text
/// and each run of line breaks read as one
fn lexer_text(text: &str) -> String {
    let t = js_trim(text);
    let mut out = String::with_capacity(t.len());
    let mut last_lf = false;
    for ch in t.chars() {
        let lf = ch == '\n';
        if lf && last_lf {
            continue;
        }
        out.push(ch);
        last_lf = lf;
    }
    out
}

pub(crate) fn parse_text(text: &str, title: Option<String>, limits: &Limits) -> Result<Document, String> {
    let s = lexer_text(text);
    let bytes = s.as_bytes();
    let toks = lex(bytes)?;
    let mut i = 0;
    let raw = |t: &Tok| &s[t.a..t.b];
    if toks[0].kind != T::Sankey {
        return Err("Expected `sankey`: a sankey diagram starts with `sankey` on a line of its own.".into());
    }
    i += 1;
    if toks[i].kind != T::Newline {
        return Err("Expected a line break after `sankey`.".into());
    }
    i += 1;
    let mut doc = Document { title, ..Default::default() };
    let mut by_name: HashMap<String, usize> = HashMap::new();
    let mut nodes_over = false;
    let field = |i: &mut usize| -> Result<Field, String> {
        let t = &toks[*i];
        match t.kind {
            T::Text => {
                *i += 1;
                Ok(Field { raw: raw(t), quoted: false })
            }
            T::Open => {
                let e = &toks[*i + 1];
                if e.kind != T::Escaped {
                    return Err("A quoted field may not be empty.".into());
                }
                if toks[*i + 2].kind != T::Close {
                    return Err("Unclosed quote.".into());
                }
                *i += 3;
                Ok(Field { raw: raw(e), quoted: true })
            }
            _ => Err("Expected a field: a row has three fields: source, target and value.".into()),
        }
    };
    loop {
        let a = field(&mut i)?;
        if toks[i].kind != T::Comma {
            return Err("Expected a comma: a row has three fields.".into());
        }
        i += 1;
        let b = field(&mut i)?;
        if toks[i].kind != T::Comma {
            return Err("Expected a comma: a row has three fields.".into());
        }
        i += 1;
        let c = field(&mut i)?;
        let mut node = |f: &Field, doc: &mut Document| -> String {
            let name = field_name(f.raw);
            if !by_name.contains_key(&name) {
                by_name.insert(name.clone(), doc.nodes.len());
                let markdown = f.quoted && name.len() >= 2 && name.starts_with('`') && name.ends_with('`') && !name[1..name.len() - 1].contains('`');
                doc.nodes.push(Node { id: name.clone(), markdown });
                if doc.nodes.len() > limits.max_nodes {
                    nodes_over = true;
                }
            }
            name
        };
        let source = node(&a, &mut doc);
        let target = node(&b, &mut doc);
        let value = parse_float(js_trim(c.raw));
        let flow = if value >= 0.0 && value != f64::INFINITY { value } else { 0.0 };
        doc.links.push(Link { source, target, value, flow });
        match toks[i].kind {
            T::Newline => i += 1,
            T::Eof => break,
            _ => return Err("Expected a line break after a row.".into()),
        }
    }
    if nodes_over {
        return Err(format!("The diagram has more than {} nodes, the limit.", limits.max_nodes));
    }
    if doc.links.len() > limits.max_edges {
        return Err(format!("The diagram has more than {} links, the limit.", limits.max_edges));
    }
    // a cycle, a self-link included, cannot be laid out
    if has_cycle(&doc, &by_name) {
        return Err("Sankey diagrams cannot have circular links.".into());
    }
    Ok(doc)
}

fn has_cycle(doc: &Document, by_name: &HashMap<String, usize>) -> bool {
    let n = doc.nodes.len();
    let mut indeg = vec![0u32; n];
    let mut head = vec![0usize; n + 1];
    let edges: Vec<(usize, usize)> = doc.links.iter().map(|l| (by_name[&l.source], by_name[&l.target])).collect();
    for &(a, b) in &edges {
        head[a + 1] += 1;
        indeg[b] += 1;
    }
    for v in 0..n {
        head[v + 1] += head[v];
    }
    let mut fill = head.clone();
    let mut out = vec![0usize; edges.len()];
    for &(a, b) in &edges {
        out[fill[a]] = b;
        fill[a] += 1;
    }
    let mut queue: Vec<usize> = (0..n).filter(|&v| indeg[v] == 0).collect();
    let mut seen = 0;
    while let Some(v) = queue.pop() {
        seen += 1;
        for &w in &out[head[v]..head[v + 1]] {
            indeg[w] -= 1;
            if indeg[w] == 0 {
                queue.push(w);
            }
        }
    }
    seen < n
}
