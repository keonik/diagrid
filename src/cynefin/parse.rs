//! The cynefin parser: the rules of `cynefin.langium` (with `common.langium`) as Mermaid 13's
//! `diagram-cynefin` ports them, and the model builder. It stops at the first problem: Mermaid
//! rejects the same texts (it reports every problem it recovers from).

use std::borrow::Cow;

use super::Limits;
use super::lex::{K, Tok};
use super::model::{DOMAIN_NAMES, Document, Domain, Item, Transition};
use super::yaml::is_js_space;

type R<T> = Result<T, String>;

const PH_OPEN: &str = "ﬂ°";
const PH_CLOSE: &str = "¶ß";

/// the character references Mermaid decodes; the first 20 are the legacy ones HTML reads even
/// without a `;`
const LEGACY: [&str; 20] = ["amp", "lt", "gt", "quot", "nbsp", "shy", "copy", "reg", "deg", "plusmn", "times", "divide", "middot", "sect", "para", "pound", "yen", "cent", "laquo", "raquo"];
const NAMED: &[&str] = &[
    "apos", "trade", "bull", "hellip", "ndash", "mdash", "lsquo", "rsquo", "ldquo", "rdquo", "euro", "larr", "rarr", "uarr", "darr", "harr", "rArr", "lArr", "hArr", "ne", "le", "ge", "infin", "check", "hearts", "colon", "semi", "vert", "verbar", "lpar", "rpar", "lsqb", "rsqb", "lcub", "rcub", "num", "excl", "quest", "commat", "equals", "plus", "comma", "period", "sol", "bsol", "grave", "lowbar", "percnt", "dollar", "ast",
];

fn known_entity(name: &str) -> bool {
    if LEGACY.contains(&name) || NAMED.contains(&name) {
        return true;
    }
    (2..=name.len()).rev().any(|n| name.is_char_boundary(n) && LEGACY.contains(&&name[..n]))
}

/// `ﬂ°name¶ß` back to `&name;` (`#name;` where Mermaid cannot decode the name)
pub(crate) fn decode_placeholders(text: &str) -> Cow<'_, str> {
    if !text.contains('ﬂ') && !text.contains(PH_CLOSE) {
        return Cow::Borrowed(text);
    }
    let mut mid = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(PH_OPEN) {
        mid.push_str(&rest[..at]);
        let after = &rest[at + PH_OPEN.len()..];
        let ab = after.as_bytes();
        let mut j = 0;
        while j < ab.len() && (ab[j].is_ascii_alphanumeric() || ab[j] == b'_') {
            j += 1;
        }
        if !after.starts_with('°') && j > 0 && after[j..].starts_with(PH_CLOSE) && !known_entity(&after[..j]) {
            mid.push('#');
            mid.push_str(&after[..j]);
            mid.push(';');
            rest = &after[j + PH_CLOSE.len()..];
        } else {
            mid.push_str(PH_OPEN);
            rest = after;
        }
    }
    mid.push_str(rest);
    Cow::Owned(mid.replace("ﬂ°°", "&#").replace(PH_OPEN, "&").replace(PH_CLOSE, ";"))
}


fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `[\t ]{2,}` -> one space (a single blank stays as it is)
fn collapse_blanks(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut run_start: Option<usize> = None;
    for (i, c) in s.char_indices() {
        if c == ' ' || c == '\t' {
            run_start.get_or_insert(i);
            continue;
        }
        if let Some(a) = run_start.take() {
            if i - a >= 2 { out.push(' ') } else { out.push_str(&s[a..i]) }
        }
        out.push(c);
    }
    if let Some(a) = run_start {
        if s.len() - a >= 2 { out.push(' ') } else { out.push_str(&s[a..]) }
    }
    out
}

/// `text.trim()` with blank runs as one space
fn one_line(text: &str) -> String {
    collapse_blanks(js_trim(text))
}

/// langium's `convertEscapeCharacter`: the control escapes, and any other `\x` as `x`
fn unquote(image: &str) -> String {
    let body = &image[1..image.len() - 1];
    if !body.contains('\\') {
        return body.to_string();
    }
    let mut out = String::with_capacity(body.len());
    let mut it = body.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('v') => out.push('\u{b}'),
            Some('0') => out.push('\0'),
            Some(e) => out.push(e),
            None => {}
        }
    }
    out
}

/// `^(["'])`[^`]*`\1$`
fn is_markdown(image: &str) -> bool {
    let b = image.as_bytes();
    if b.len() < 4 || !matches!(b[0], b'"' | b'\'') || b[b.len() - 1] != b[0] || b[1] != b'`' || b[b.len() - 2] != b'`' {
        return false;
    }
    !image[2..image.len() - 2].contains('`')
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
        rest = rest.trim_start_matches(is_js_space);
        match rest.find(is_line_end) {
            None => {
                out.push_str(rest);
                return out;
            }
            Some(p) => {
                let l = p + rest[p..].chars().next().unwrap().len_utf8();
                out.push_str(&rest[..l]);
                rest = &rest[l..];
            }
        }
    }
}

/// `.replace(/\s+$/gm, '')`: in each whitespace run, the part before its last line end goes (all
/// of it at the end of the text); a run with no line end after its first character stays
fn drop_line_ends(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let chars: Vec<(usize, char)> = text.char_indices().collect();
    let mut i = 0;
    while i < chars.len() {
        if !is_js_space(chars[i].1) {
            out.push(chars[i].1);
            i += 1;
            continue;
        }
        let a = i;
        while i < chars.len() && is_js_space(chars[i].1) {
            i += 1;
        }
        if i == chars.len() {
            break;
        }
        // the last line end of the run after its first character
        let mut keep = a;
        let mut j = i;
        while j > a + 1 {
            j -= 1;
            if is_line_end(chars[j].1) {
                keep = j;
                break;
            }
        }
        for &(_, c) in &chars[keep..i] {
            out.push(c);
        }
    }
    out
}

fn acc_descr_value(image: &str) -> String {
    let mut j = image.find("accDescr").unwrap() + 8;
    while matches!(image.as_bytes().get(j), Some(b' ' | b'\t')) {
        j += 1;
    }
    if image.as_bytes().get(j) == Some(&b':') {
        return one_line(&image[j + 1..]);
    }
    let open = image[j..].find('{').map_or(j, |p| j + p) + 1;
    let close = image.rfind('}').unwrap_or(image.len());
    let body = &image[open..close.max(open)];
    let t = drop_line_ends(&drop_line_starts(body));
    let t = collapse_blanks(&t);
    // `[\n\r]{2,}` -> `\n`
    let mut out = String::with_capacity(t.len());
    let mut run_start: Option<usize> = None;
    for (i, c) in t.char_indices() {
        if c == '\n' || c == '\r' {
            run_start.get_or_insert(i);
            continue;
        }
        if let Some(a) = run_start.take() {
            if i - a >= 2 { out.push('\n') } else { out.push_str(&t[a..i]) }
        }
        out.push(c);
    }
    if let Some(a) = run_start {
        if t.len() - a >= 2 { out.push('\n') } else { out.push_str(&t[a..]) }
    }
    out
}

pub(crate) struct Parser<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    pos: usize,
    limits: &'a Limits,
    blocks: Vec<(&'static str, Vec<Item>)>,
    transitions: Vec<Transition>,
    items: usize,
    ntrans: usize,
    title: String,
    acc_title: String,
    acc_descr: String,
}

impl<'a> Parser<'a> {
    /// `toks` without anything the parser skips; a lexer error is a rejection
    pub(crate) fn new(text: &'a str, toks: Vec<Tok>, limits: &'a Limits) -> R<Self> {
        if toks.iter().any(|t| t.k == K::Error) {
            return Err("unexpected character".into());
        }
        Ok(Parser { text, toks, pos: 0, limits, blocks: vec![], transitions: vec![], items: 0, ntrans: 0, title: String::new(), acc_title: String::new(), acc_descr: String::new() })
    }

    fn kind(&self, at: usize) -> K {
        self.toks.get(at).map_or(K::Eof, |t| t.k)
    }

    fn raw(&self, at: usize) -> Cow<'a, str> {
        let t = self.toks[at];
        decode_placeholders(&self.text[t.s as usize..t.e as usize])
    }

    fn domain(&self, at: usize) -> &'static str {
        let t = self.toks[at];
        let s = &self.text[t.s as usize..t.e as usize];
        DOMAIN_NAMES.iter().find(|n| **n == s).copied().unwrap()
    }

    fn header(&mut self) -> R<()> {
        while self.kind(self.pos) == K::Newline {
            self.pos += 1;
        }
        if !matches!(self.kind(self.pos), K::Header | K::HeaderColon) {
            return Err("a cynefin diagram starts with `cynefin-beta`".into());
        }
        self.pos += 1;
        Ok(())
    }

    pub(crate) fn document(&mut self) -> R<()> {
        self.header()?;
        loop {
            match self.kind(self.pos) {
                K::Eof => return Ok(()),
                K::Newline => self.pos += 1,
                K::DomainName => {
                    if self.kind(self.pos + 1) == K::Arrow { self.transition()? } else { self.block()? }
                }
                k @ (K::Title | K::AccTitle | K::AccDescr) => {
                    let image = self.raw(self.pos);
                    self.pos += 1;
                    match k {
                        K::Title => self.title = one_line(&image[image.find("title").unwrap() + 5..]),
                        K::AccTitle => self.acc_title = one_line(&image[image[image.find("accTitle").unwrap()..].find(':').map_or(0, |p| p + image.find("accTitle").unwrap()) + 1..]),
                        _ => self.acc_descr = acc_descr_value(&image),
                    }
                    self.eol()?;
                }
                _ => return Err("expected a domain, `title`, `accTitle:` or `accDescr`".into()),
            }
        }
    }

    fn eol(&mut self) -> R<()> {
        match self.kind(self.pos) {
            K::Eof => Ok(()),
            K::Newline => {
                self.pos += 1;
                Ok(())
            }
            _ => Err("expected a line break".into()),
        }
    }

    fn block(&mut self) -> R<()> {
        let name = self.domain(self.pos);
        self.pos += 1;
        let mut items = vec![];
        loop {
            let mut j = self.pos;
            while self.kind(j) == K::Newline {
                j += 1;
            }
            if self.kind(j) != K::String {
                break;
            }
            self.pos = j + 1;
            let raw = self.raw(j);
            self.items += 1;
            if self.items > self.limits.max_nodes {
                return Err(format!("The diagram has more than {} items, the limit.", self.limits.max_nodes));
            }
            items.push(Item { label: unquote(&raw), markdown: is_markdown(&raw) });
        }
        match self.blocks.iter_mut().find(|b| b.0 == name) {
            Some(b) => b.1 = items,
            None => self.blocks.push((name, items)),
        }
        Ok(())
    }

    fn transition(&mut self) -> R<()> {
        let from = self.domain(self.pos);
        self.pos += 2;
        if self.kind(self.pos) != K::DomainName {
            return Err("a transition goes to a domain".into());
        }
        let to = self.domain(self.pos);
        self.pos += 1;
        let (mut label, mut markdown) = (None, false);
        if self.kind(self.pos) == K::Colon {
            self.pos += 1;
            if self.kind(self.pos) != K::String {
                return Err("a transition label is quoted".into());
            }
            let raw = self.raw(self.pos);
            self.pos += 1;
            let l = unquote(&raw);
            if !l.is_empty() {
                markdown = is_markdown(&raw);
                label = Some(l);
            }
        }
        self.ntrans += 1;
        if self.ntrans > self.limits.max_edges {
            return Err(format!("The diagram has more than {} transitions, the limit.", self.limits.max_edges));
        }
        if from != to {
            self.transitions.push(Transition { from, to, label, markdown });
        }
        self.eol()
    }

    pub(crate) fn finish(self, front_title: Option<String>) -> Document {
        let title = if self.title.is_empty() { front_title } else { Some(self.title) };
        Document {
            domains: self.blocks.into_iter().map(|(name, items)| Domain { name, items }).collect(),
            transitions: self.transitions,
            title,
            acc_title: self.acc_title,
            acc_descr: self.acc_descr,
        }
    }
}
