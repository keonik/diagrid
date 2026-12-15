//! The c4-beta lexer: one pass over the body, no start conditions, the tokens of Mermaid 13's
//! `grammar/c4beta.ebnf` (its hand-written `lexer.ts`). Comments, directives and blanks are
//! dropped; text no rule matches is an `Error` token of one character, or, for an unclosed
//! string or `accDescr {`, of the rest of the line.

use std::collections::HashMap;

/// JavaScript `\s`
pub(crate) fn is_js_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}') || ('\u{2000}'..='\u{200a}').contains(&c)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum K {
    Header,
    Context,
    Container,
    Component,
    Dynamic,
    Deployment,
    Person,
    SoftwareSystem,
    Group,
    DeploymentNode,
    InfrastructureNode,
    Instances,
    On,
    Off,
    Tb,
    Bt,
    Lr,
    Rl,
    Direction,
    Legend,
    Style,
    Title,
    AccTitle,
    AccDescr,
    ArrowRight,
    ArrowLeft,
    ArrowBoth,
    ArrowUndirected,
    Tag,
    Colon,
    Comma,
    Lbrace,
    Rbrace,
    Step,
    Hex,
    Str,
    Id,
    ColorFunction,
    Newline,
    Error,
    Eof,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: usize,
    pub e: usize,
}

fn keyword(w: &str) -> Option<K> {
    Some(match w {
        "c4-beta" => K::Header,
        "context" => K::Context,
        "container" => K::Container,
        "component" => K::Component,
        "dynamic" => K::Dynamic,
        "deployment" => K::Deployment,
        "person" => K::Person,
        "softwareSystem" => K::SoftwareSystem,
        "group" => K::Group,
        "deploymentNode" => K::DeploymentNode,
        "infrastructureNode" => K::InfrastructureNode,
        "instances" => K::Instances,
        "on" => K::On,
        "off" => K::Off,
        "TB" => K::Tb,
        "BT" => K::Bt,
        "LR" => K::Lr,
        "RL" => K::Rl,
        "direction" => K::Direction,
        "legend" => K::Legend,
        "style" => K::Style,
        _ => return None,
    })
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

struct Lexer<'a> {
    src: &'a str,
    b: &'a [u8],
    out: Vec<Tok>,
    p: usize,
    line_start: bool,
    leading: bool,
    directives: &'a HashMap<usize, usize>,
}

/// Lex the c4-beta body `src[from..]`; `directives` maps the start of each `%%{...}%%` to its end.
pub(crate) fn lex(src: &str, from: usize, directives: &HashMap<usize, usize>) -> Vec<Tok> {
    let mut l = Lexer { src, b: src.as_bytes(), out: Vec::with_capacity(src.len() / 4 + 4), p: from, line_start: true, leading: true, directives };
    l.run();
    let n = src.len();
    l.out.push(Tok { k: K::Eof, s: n, e: n });
    l.out
}

impl Lexer<'_> {
    fn run(&mut self) {
        while self.p < self.b.len() {
            let c = self.b[self.p];
            if let Some(n) = self.blank(c) {
                self.p += n;
            } else if let Some(&e) = self.directives.get(&self.p) {
                self.p = e;
            } else if c == b'\n' || c == b'\r' {
                let crlf = c == b'\r' && self.b.get(self.p + 1) == Some(&b'\n');
                let n = if crlf { 2 } else { 1 };
                self.out.push(Tok { k: K::Newline, s: self.p, e: self.p + n });
                self.p += n;
                self.line_start = true;
            } else {
                self.token(c);
            }
        }
    }

    /// the length of the blank at the cursor: a tab or space, and before the first token any `\s`
    /// but a line break
    fn blank(&self, c: u8) -> Option<usize> {
        if c == b' ' || c == b'\t' {
            return Some(1);
        }
        if !self.leading || c == b'\n' || c == b'\r' {
            return None;
        }
        if c < 0x80 {
            return matches!(c, 11 | 12).then_some(1);
        }
        let ch = self.src[self.p..].chars().next()?;
        is_js_space(ch).then(|| ch.len_utf8())
    }

    fn emit(&mut self, k: K, end: usize) {
        self.out.push(Tok { k, s: self.p, e: end });
        self.p = end;
        self.line_start = false;
        self.leading = false;
    }

    fn char_end(&self, i: usize) -> usize {
        i + self.src[i..].chars().next().map_or(1, char::len_utf8)
    }

    fn token(&mut self, c: u8) {
        match c {
            b'"' | b'\'' => self.string(c),
            b':' => {
                let tag = self.tag_at();
                if tag > 0 { self.emit(K::Tag, tag) } else { self.emit(K::Colon, self.p + 1) }
            }
            b'#' => self.hex(),
            b'-' | b'<' => self.arrow(),
            b'%' => {
                if self.b.get(self.p + 1) == Some(&b'%') {
                    let e = self.line_end(self.p);
                    self.p = e;
                } else {
                    self.emit(K::Error, self.p + 1);
                }
            }
            b',' => self.emit(K::Comma, self.p + 1),
            b'{' => self.emit(K::Lbrace, self.p + 1),
            b'}' => self.emit(K::Rbrace, self.p + 1),
            c if is_word(c) => self.word(),
            _ => {
                let e = self.char_end(self.p);
                self.emit(K::Error, e)
            }
        }
    }

    fn line_end(&self, at: usize) -> usize {
        self.b[at..].iter().position(|&c| c == b'\n' || c == b'\r').map_or(self.b.len(), |q| at + q)
    }

    /// the end of text that runs to the line end or to a `%%`
    fn text_end(&self, at: usize) -> usize {
        let mut i = at;
        while i < self.b.len() {
            let c = self.b[i];
            if c == b'\n' || c == b'\r' || (c == b'%' && self.b.get(i + 1) == Some(&b'%')) {
                break;
            }
            i += 1;
        }
        i
    }

    fn string(&mut self, quote: u8) {
        let mut i = self.p + 1;
        while i < self.b.len() {
            let c = self.b[i];
            if c == quote || c == b'\n' || c == b'\r' {
                break;
            }
            if c == b'\\' {
                // a backslash before a line end stops the text there
                match self.src[i + 1..].chars().next() {
                    Some('\n' | '\r' | '\u{2028}' | '\u{2029}') => break,
                    Some(ch) => i += ch.len_utf8(),
                    None => {}
                }
            }
            i += 1;
        }
        if i < self.b.len() && self.b[i] == quote {
            self.emit(K::Str, i + 1);
        } else {
            self.emit(K::Error, i.min(self.b.len()));
        }
    }

    fn word_end(&self, at: usize) -> usize {
        let mut i = at;
        loop {
            while i < self.b.len() && is_word(self.b[i]) {
                i += 1;
            }
            if self.b.get(i) == Some(&b'-') && self.b.get(i + 1).is_some_and(|&c| is_word(c)) {
                i += 1;
            } else {
                return i;
            }
        }
    }

    fn tag_at(&self) -> usize {
        let p = self.p;
        if self.b.get(p + 1) != Some(&b':') || self.b.get(p + 2) != Some(&b':') {
            return 0;
        }
        if self.b.get(p + 3).is_some_and(|&c| is_word(c)) { self.word_end(p + 3) } else { 0 }
    }

    fn hex(&mut self) {
        let p = self.p;
        let mut i = p + 1;
        while i < self.b.len() && self.b[i].is_ascii_hexdigit() {
            i += 1;
        }
        let ok = matches!(i - p - 1, 3 | 4 | 6 | 8) && !self.b.get(i).is_some_and(|&c| is_word(c));
        if ok { self.emit(K::Hex, i) } else { self.emit(K::Error, p + 1) }
    }

    fn arrow(&mut self) {
        let p = self.p;
        let rest = &self.b[p..];
        let after = rest.get(3).copied();
        let hit = if rest.starts_with(b"---") && after != Some(b'-') && after != Some(b'>') {
            Some((3, K::ArrowUndirected))
        } else if rest.starts_with(b"<-->") {
            Some((4, K::ArrowBoth))
        } else if rest.starts_with(b"-->") {
            Some((3, K::ArrowRight))
        } else if rest.starts_with(b"<--") {
            Some((3, K::ArrowLeft))
        } else {
            None
        };
        match hit {
            Some((n, k)) => self.emit(k, p + n),
            None => self.emit(K::Error, p + 1),
        }
    }

    fn color_function_end(&self, name_end: usize) -> usize {
        if self.b.get(name_end) != Some(&b'(') {
            return 0;
        }
        let mut i = name_end + 1;
        while i < self.b.len() {
            let c = self.b[i];
            if c == b')' {
                return i + 1;
            }
            if c == b'(' || c == b'\n' || c == b'\r' || (c == b'%' && self.b.get(i + 1) == Some(&b'%')) {
                return 0;
            }
            i += 1;
        }
        0
    }

    fn word(&mut self) {
        let p = self.p;
        if self.line_start && self.b[p].is_ascii_digit() && self.step() {
            return;
        }
        let end = self.word_end(p);
        let text = &self.src[p..end];
        if matches!(text, "rgb" | "rgba" | "hsl" | "hsla") {
            let call = self.color_function_end(end);
            if call > 0 {
                return self.emit(K::ColorFunction, call);
            }
        }
        match text {
            "title" => {
                let e = self.text_end(end);
                self.emit(K::Title, e)
            }
            "accTitle" => self.acc_title(end),
            "accDescr" => self.acc_descr(end),
            _ => self.emit(keyword(text).unwrap_or(K::Id), end),
        }
    }

    fn step(&mut self) -> bool {
        let mut i = self.p;
        while i < self.b.len() && self.b[i].is_ascii_digit() {
            i += 1;
        }
        let mut j = i;
        while j < self.b.len() && matches!(self.b[j], b' ' | b'\t') {
            j += 1;
        }
        if self.b.get(j) != Some(&b':') {
            return false;
        }
        self.emit(K::Step, i);
        true
    }

    fn skip(&self, at: usize, pred: impl Fn(char) -> bool) -> usize {
        let mut i = at;
        for ch in self.src[at..].chars() {
            if !pred(ch) {
                break;
            }
            i += ch.len_utf8();
        }
        i
    }

    fn acc_title(&mut self, word_end: usize) {
        let colon = self.skip(word_end, |c| c == ' ' || c == '\t');
        if self.b.get(colon) == Some(&b':') {
            let e = self.text_end(colon + 1);
            self.emit(K::AccTitle, e)
        } else {
            self.emit(K::Error, word_end)
        }
    }

    fn acc_descr(&mut self, word_end: usize) {
        let colon = self.skip(word_end, |c| c == ' ' || c == '\t');
        if self.b.get(colon) == Some(&b':') {
            let e = self.text_end(colon + 1);
            return self.emit(K::AccDescr, e);
        }
        let brace = self.skip(word_end, is_js_space);
        if self.b.get(brace) != Some(&b'{') {
            return self.emit(K::Error, word_end);
        }
        match self.b[brace..].iter().position(|&c| c == b'}') {
            Some(q) => self.emit(K::AccDescr, brace + q + 1),
            None => {
                let e = self.line_end(brace);
                self.emit(K::Error, e)
            }
        }
    }
}
