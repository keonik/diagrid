//! The treeView parser: `treeView-beta`, then `title` / `accTitle` / `accDescr` statements, then
//! nodes (an indent, a name, annotations in any order), as Mermaid 12's `treeView.langium` has
//! it. Line breaks and `%%` comments are skipped, so nothing ends a node but the next one. It
//! stops at the first problem: Mermaid rejects the same texts.

use std::borrow::Cow;

use super::lex::{K, Tok};
use super::model::{Document, Node};
use super::Limits;
use crate::shared::entities::decode_placeholders;
use crate::shared::yaml::is_js_space;

type R<T> = Result<T, String>;

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `#name;` -> `&name;` where Mermaid decodes the name, else kept as written (Mermaid's `cook`)
pub(crate) fn cook(s: &str) -> Cow<'_, str> {
    if !s.contains('#') {
        return Cow::Borrowed(s);
    }
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 8);
    let (mut done, mut i, mut any) = (0, 0, false);
    while let Some(p) = b[i..].iter().position(|&c| c == b'#') {
        let at = i + p;
        let mut j = at + 1;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
            j += 1;
        }
        if j > at + 1 && b.get(j) == Some(&b';') {
            out.push_str(&s[done..at]);
            out.push_str(if b[at + 1..j].iter().all(|c| c.is_ascii_digit()) { "ﬂ°°" } else { "ﬂ°" });
            out.push_str(&s[at + 1..j]);
            out.push_str("¶ß");
            done = j + 1;
            i = j + 1;
            any = true;
        } else {
            i = at + 1;
        }
    }
    if !any {
        return Cow::Borrowed(s);
    }
    out.push_str(&s[done..]);
    Cow::Owned(decode_placeholders(&out).into_owned())
}

/// the one-line value: trimmed, blank runs as one space
fn one_line(s: &str) -> String {
    let t = js_trim(s);
    if !t.contains("  ") && !t.contains("\t\t") && !t.contains(" \t") && !t.contains("\t ") {
        return t.to_string();
    }
    let mut out = String::with_capacity(t.len());
    let mut run = 0;
    let mut first = ' ';
    for c in t.chars() {
        if c == ' ' || c == '\t' {
            if run == 0 {
                first = c;
            }
            run += 1;
        } else {
            if run == 1 {
                out.push(first);
            } else if run > 1 {
                out.push(' ');
            }
            run = 0;
            out.push(c);
        }
    }
    if run == 1 {
        out.push(first);
    } else if run > 1 {
        out.push(' ');
    }
    out
}

fn title_value(image: &str) -> String {
    let at = image.find("title").unwrap_or(0) + 5;
    one_line(&image[at..])
}

fn acc_title_value(image: &str) -> String {
    let from = image.find("accTitle").unwrap_or(0);
    let colon = image[from..].find(':').map_or(0, |c| from + c);
    one_line(&image[colon + 1..])
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn acc_descr_value(image: &str) -> String {
    let mut j = image.find("accDescr").unwrap_or(0) + 8;
    while matches!(image.as_bytes().get(j), Some(b' ' | b'\t')) {
        j += 1;
    }
    if image.as_bytes().get(j) == Some(&b':') {
        return one_line(&image[j + 1..]);
    }
    let open = image[j..].find('{').map_or(j, |o| j + o) + 1;
    let close = image.rfind('}').unwrap_or(image.len());
    let body = if close >= open { &image[open..close] } else { "" };
    // `.replace(/^\s*/gm, '')`
    let chars: Vec<char> = body.chars().collect();
    let n = chars.len();
    let mut a = String::new();
    let mut i = 0;
    loop {
        while i < n && is_js_space(chars[i]) {
            i += 1;
        }
        let from = i;
        while i < n && !is_line_end(chars[i]) {
            i += 1;
        }
        if i >= n {
            a.extend(&chars[from..]);
            break;
        }
        i += 1;
        a.extend(&chars[from..i]);
    }
    // `.replace(/\s+$/gm, '')`
    let chars: Vec<char> = a.chars().collect();
    let n = chars.len();
    let mut b = String::new();
    let mut i = 0;
    while i < n {
        let from = i;
        while i < n && !is_js_space(chars[i]) {
            i += 1;
        }
        b.extend(&chars[from..i]);
        let a0 = i;
        while i < n && is_js_space(chars[i]) {
            i += 1;
        }
        if i == n {
            break;
        }
        let mut le = a0;
        let mut k = i;
        while k > a0 + 1 {
            k -= 1;
            if is_line_end(chars[k]) {
                le = k;
                break;
            }
        }
        b.extend(&chars[le..i]);
    }
    // `.replace(/[\t ]{2,}/g, ' ')` then `.replace(/[\n\r]{2,}/g, '\n')`
    let mut c = String::with_capacity(b.len());
    let mut run = 0;
    let mut first = ' ';
    for ch in b.chars() {
        if ch == ' ' || ch == '\t' {
            if run == 0 {
                first = ch;
            }
            run += 1;
            continue;
        }
        if run == 1 {
            c.push(first);
        } else if run > 1 {
            c.push(' ');
        }
        run = 0;
        c.push(ch);
    }
    if run == 1 {
        c.push(first);
    } else if run > 1 {
        c.push(' ');
    }
    let mut d = String::with_capacity(c.len());
    let mut nl = 0;
    for ch in c.chars() {
        if ch == '\n' || ch == '\r' {
            nl += 1;
            if nl == 1 {
                d.push(ch);
            }
            continue;
        }
        if nl > 1 {
            // the run collapses to one `\n`
            d.pop();
            d.push('\n');
        }
        nl = 0;
        d.push(ch);
    }
    if nl > 1 {
        d.pop();
        d.push('\n');
    }
    d
}

fn node_name(converted: &str) -> (String, bool) {
    match converted.strip_suffix('/') {
        Some(n) => (n.to_string(), true),
        None => (converted.to_string(), false),
    }
}

/// wholly in backticks with none inside
fn markdown_name(name: &str) -> bool {
    name.len() >= 2 && name.starts_with('`') && name.ends_with('`') && !name[1..name.len() - 1].contains('`')
}

struct Flat {
    node: Node,
}

pub(crate) fn parse_tokens(text: &str, toks: &[Tok], limits: &Limits, front_title: Option<String>) -> R<Document> {
    let mut sig = toks.iter().filter(|t| !matches!(t.kind, K::Newline | K::Comment)).peekable();
    let t = |tok: &Tok| &text[tok.start..tok.end];
    match sig.next() {
        Some(tok) if tok.kind == K::Header => {}
        Some(tok) => return Err(format!("Expected `treeView-beta`, got `{}`.", excerpt(t(tok)))),
        None => return Err("empty".into()),
    }
    let (mut title, mut acc_title, mut acc_descr) = (String::new(), String::new(), String::new());
    let mut started = false;
    let mut flat: Vec<(usize, Flat)> = Vec::new();
    while let Some(tok) = sig.next() {
        match tok.kind {
            K::Eof => break,
            K::Title | K::AccTitle | K::AccDescr => {
                if started {
                    return Err(format!("`title`, `accTitle` and `accDescr` go before the first node (found `{}`).", excerpt(t(tok))));
                }
                let image = cook(t(tok));
                match tok.kind {
                    K::Title => title = title_value(&image),
                    K::AccTitle => acc_title = acc_title_value(&image),
                    _ => acc_descr = acc_descr_value(&image),
                }
            }
            K::Indent | K::Quoted | K::Bare => {
                started = true;
                let (level, head) = if tok.kind == K::Indent {
                    let Some(h) = sig.next() else { return Err("Unexpected blank at the end.".into()) };
                    (tok.end - tok.start, h)
                } else {
                    (0, tok)
                };
                let quoted = match head.kind {
                    K::Quoted => true,
                    K::Bare => false,
                    _ => return Err(format!("Expected a name, got `{}`.", excerpt(t(head)))),
                };
                let image = cook(t(head));
                let converted: &str = if quoted { &image[1..image.len() - 1] } else { image.trim_end_matches([' ', '\t']) };
                let (name, directory) = node_name(converted);
                let mut node = Node {
                    markdown: quoted && markdown_name(&name),
                    name,
                    directory,
                    depth: 0,
                    level,
                    icon: None,
                    css_class: None,
                    description: None,
                    children: Vec::new(),
                };
                while let Some(a) = sig.peek() {
                    let a = **a;
                    match a.kind {
                        K::Class => {
                            let im = cook(t(&a));
                            node.css_class = Some(js_trim(&js_trim(&im)[3..]).to_string()).filter(|s| !s.is_empty());
                        }
                        K::Icon => {
                            let im = cook(t(&a));
                            let tr = js_trim(&im);
                            let v = &tr[5..tr.len() - 1];
                            node.icon = Some(if v.is_empty() { "none".to_string() } else { v.to_string() });
                        }
                        K::Desc => {
                            let im = cook(t(&a));
                            node.description = Some(js_trim(&js_trim(&im)[2..]).to_string()).filter(|s| !s.is_empty());
                        }
                        _ => break,
                    }
                    sig.next();
                }
                flat.push((level, Flat { node }));
                if flat.len() > limits.max_nodes {
                    return Err(format!("The diagram has more than {} nodes, the limit.", limits.max_nodes));
                }
            }
            _ => return Err(format!("Unexpected `{}`.", excerpt(t(tok)))),
        }
    }
    // the tree: a node goes under the nearest earlier node with a smaller level
    let mut roots: Vec<Node> = Vec::new();
    let mut stack: Vec<(usize, Node)> = Vec::new();
    fn close(stack: &mut Vec<(usize, Node)>, roots: &mut Vec<Node>) {
        let (_, n) = stack.pop().unwrap();
        match stack.last_mut() {
            Some((_, p)) => p.children.push(n),
            None => roots.push(n),
        }
    }
    for (level, mut f) in flat {
        while stack.last().is_some_and(|(l, _)| level <= *l) {
            close(&mut stack, &mut roots);
        }
        f.node.depth = stack.len();
        if f.node.depth > limits.max_depth {
            return Err(format!("Nodes are nested {} deep here, over the limit of {}.", f.node.depth, limits.max_depth));
        }
        stack.push((level, f.node));
    }
    while !stack.is_empty() {
        close(&mut stack, &mut roots);
    }
    let title = if !title.is_empty() { Some(title) } else { front_title.filter(|s| !s.is_empty()) };
    Ok(Document { roots, title, acc_title, acc_descr })
}

fn excerpt(s: &str) -> String {
    let s = js_trim(s);
    if s.chars().count() > 40 { format!("{}…", s.chars().take(40).collect::<String>()) } else { s.to_string() }
}
