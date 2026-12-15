//! The architecture lexer: the token rules of Mermaid's own (a port of `diagram-architecture`'s
//! `lexer.ts`, which keeps the rule order of the Chevrotain lexer Langium built for Mermaid 12).
//! The first rule in order wins; the word keywords give way to an id that matches longer
//! (`services`, `rows`, `inx` are ids), `L`, `R`, `T` and `B` do not (`Backend` is the side `B`
//! and the id `ackend`), and `accDescr`, `accTitle` and `title` take the blanks before them.
//! It reads the prepared text (see `prep.rs`) and writes `(kind, start, end)` tokens, leaving out
//! blanks, comments, directives and `---` blocks. Where no rule matches Mermaid's lexer writes an
//! error token, which the parser always rejects, so this stops there with an error.

use crate::shared::yaml::is_js_space;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum K {
    ArchitectureBeta,
    Architecture,
    Junction,
    Service,
    Column,
    Group,
    Align,
    Row,
    DashDash,
    In,
    Colon,
    Dash,
    Direction,
    ArrowGroup,
    ArrowInto,
    AccDescr,
    AccTitle,
    Title,
    Str,
    Id,
    Newline,
    Icon,
    Label,
    Eof,
    /// a rule that matched and writes nothing (blanks, comments, directives, `---` blocks)
    Skip,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub kind: K,
    pub s: usize,
    pub e: usize,
}

const KEYWORDS: [(&str, K); 9] = [
    ("architecture-beta", K::ArchitectureBeta),
    ("architecture", K::Architecture),
    ("junction", K::Junction),
    ("service", K::Service),
    ("column", K::Column),
    ("group", K::Group),
    ("align", K::Align),
    ("row", K::Row),
    ("in", K::In),
];

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_brk(b: u8) -> bool {
    b == b'\n' || b == b'\r'
}

struct Lexer<'a> {
    text: &'a str,
    b: &'a [u8],
    n: usize,
    kind: K,
    started: bool,
    string_fails: [usize; 2],
    yaml_fails: usize,
    directive_fails: usize,
    brace_memo: Option<(usize, Option<usize>)>,
}

pub(crate) fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let mut lx = Lexer { text, b: text.as_bytes(), n: text.len(), kind: K::Skip, started: false, string_fails: [0, 0], yaml_fails: usize::MAX, directive_fails: usize::MAX, brace_memo: None };
    let mut out = Vec::with_capacity(text.len() / 4 + 8);
    let mut p = 0;
    // v12 trimmed the leading blanks (the prepared text has none left)
    while p < lx.n {
        let Some(end) = lx.scan(p) else {
            let c = text[p..].chars().next().unwrap_or(' ');
            return Err(format!("Unexpected character `{c}`."));
        };
        if lx.kind != K::Skip {
            out.push(Tok { kind: lx.kind, s: p, e: end });
        }
        p = end;
    }
    out.push(Tok { kind: K::Eof, s: lx.n, e: lx.n });
    Ok(out)
}

impl Lexer<'_> {
    fn at(&self, i: usize) -> u8 {
        self.b.get(i).copied().unwrap_or(0)
    }

    fn m(&mut self, kind: K, end: usize) -> Option<usize> {
        self.kind = kind;
        Some(end)
    }

    /// whether the char at `i` is JS whitespace; its length
    fn space_len(&self, i: usize) -> usize {
        match self.b.get(i) {
            None => 0,
            Some(&c) if c < 0x80 => usize::from(c == b' ' || (9..=13).contains(&c)),
            Some(_) => match self.text[i..].chars().next() {
                Some(c) if is_js_space(c) => c.len_utf8(),
                _ => 0,
            },
        }
    }

    fn blanks(&self, mut q: usize) -> usize {
        while q < self.n && (self.b[q] == b' ' || self.b[q] == b'\t') {
            q += 1;
        }
        q
    }

    fn spaces(&self, mut q: usize) -> usize {
        loop {
            let l = self.space_len(q);
            if l == 0 {
                return q;
            }
            q += l;
        }
    }

    /// `[^\n\r]*?(?=%%)|[^\n\r]*`
    fn line_tail(&self, q: usize) -> usize {
        let mut j = q;
        while j < self.n {
            let c = self.b[j];
            if is_brk(c) || (c == b'%' && self.at(j + 1) == b'%') {
                break;
            }
            j += 1;
        }
        j
    }

    fn line_end(&self, mut q: usize) -> usize {
        while q < self.n && !is_brk(self.b[q]) {
            q += 1;
        }
        q
    }

    /// the end of the id that starts at `p` (a `\w`): `[-\w]*\w` greedily
    fn id_end(&self, p: usize) -> usize {
        let mut j = p + 1;
        let mut end = j;
        while j < self.n {
            let c = self.b[j];
            if is_word(c) {
                j += 1;
                end = j;
            } else if c == b'-' {
                j += 1;
            } else {
                break;
            }
        }
        end
    }

    /// length of the line break at `q`
    fn newline(&self, q: usize) -> usize {
        match self.at(q) {
            b'\n' => 1,
            b'\r' => {
                if self.at(q + 1) == b'\n' {
                    2
                } else {
                    1
                }
            }
            _ => 0,
        }
    }

    /// `(?:\r?\n|(?!\S))` at `q`
    fn closer(&self, q: usize) -> Option<usize> {
        let nl = self.newline(q);
        if nl > 0 {
            return Some(q + nl);
        }
        (q >= self.n || self.space_len(q) > 0).then_some(q)
    }

    fn scan(&mut self, p: usize) -> Option<usize> {
        let c = self.b[p];
        let mut e = self.keywords(p, c);
        if e.is_none() && matches!(c, b'L' | b'R' | b'T' | b'B') {
            e = self.m(K::Direction, p + 1);
        }
        if e.is_none() && c == b'{' && self.text[p..].starts_with("{group}") {
            e = self.m(K::ArrowGroup, p + 7);
        }
        if e.is_none() && (c == b'<' || c == b'>') {
            e = self.m(K::ArrowInto, p + 1);
        }
        if e.is_none() {
            e = self.accessibility(p);
        }
        if e.is_none() {
            e = self.common(p, c);
        }
        if e.is_none() && c == b'(' {
            e = self.icon(p);
        }
        if e.is_none() && c == b'[' {
            e = self.label(p);
        }
        if e.is_none() || !matches!(self.kind, K::Skip | K::Newline) {
            self.started = true;
        }
        e
    }

    fn common(&mut self, p: usize, c: u8) -> Option<usize> {
        let mut e = None;
        if c == b'"' || c == b'\'' {
            e = self.string(p, c);
        }
        if e.is_none() && is_word(c) {
            e = self.m(K::Id, self.id_end(p));
        }
        if e.is_none() && is_brk(c) {
            e = self.m(K::Newline, p + self.newline(p));
        }
        if e.is_none() && (c == b' ' || c == b'\t') {
            e = self.m(K::Skip, self.blanks(p));
        }
        if e.is_none() && c == b'%' && self.at(p + 1) == b'%' {
            e = self.directive_or_comment(p);
        }
        e
    }

    fn keywords(&mut self, p: usize, c: u8) -> Option<usize> {
        if c == b'-' {
            if let Some(e) = self.yaml(p) {
                return Some(e);
            }
            return if self.at(p + 1) == b'-' { self.m(K::DashDash, p + 2) } else { self.m(K::Dash, p + 1) };
        }
        if c == b':' {
            return self.m(K::Colon, p + 1);
        }
        if !c.is_ascii_alphabetic() {
            return None;
        }
        for (word, kind) in KEYWORDS {
            if !self.text[p..].starts_with(word) {
                continue;
            }
            let q = p + word.len();
            let end = self.id_end(p);
            if end > q {
                return self.m(K::Id, end);
            }
            // `architecture` is the header only as the first token (D902)
            if kind == K::Architecture && self.started {
                return self.m(K::Id, q);
            }
            return self.m(kind, q);
        }
        None
    }

    fn icon(&mut self, p: usize) -> Option<usize> {
        let mut j = p + 1;
        while j < self.n && (is_word(self.b[j]) || self.b[j] == b'-' || self.b[j] == b':') {
            j += 1;
        }
        if j > p + 1 && self.at(j) == b')' { self.m(K::Icon, j + 1) } else { None }
    }

    /// `\[(?:"…"|'…'|[^\[\]\r\n]+)\]`
    fn label(&mut self, p: usize) -> Option<usize> {
        let q = p + 1;
        let c = self.at(q);
        if c == b'"' || c == b'\'' {
            if let Some(e) = self.string(q, c) {
                if self.at(e) == b']' {
                    return self.m(K::Label, e + 1);
                }
            }
        }
        let mut j = q;
        while j < self.n {
            let d = self.b[j];
            if d == b'[' || d == b']' || is_brk(d) {
                break;
            }
            j += 1;
        }
        if j > q && self.at(j) == b']' { self.m(K::Label, j + 1) } else { None }
    }

    /// STRING: `"([^"\\]|\\.)*"`, the same with `'`
    fn string(&mut self, p: usize, quote: u8) -> Option<usize> {
        let slot = usize::from(quote == b'\'');
        if p < self.string_fails[slot] {
            return None;
        }
        let mut j = p + 1;
        while j < self.n {
            let c = self.b[j];
            if c == quote {
                return self.m(K::Str, j + 1);
            }
            if c == b'\\' {
                if j + 1 >= self.n {
                    break;
                }
                let d = self.b[j + 1];
                if d == b'\n' || d == b'\r' || (d == 0xe2 && self.text[j + 1..].starts_with(['\u{2028}', '\u{2029}'])) {
                    break;
                }
                // skip the whole escaped character
                j += 1 + self.text[j + 1..].chars().next().map_or(1, char::len_utf8);
            } else {
                j += 1;
            }
        }
        self.string_fails[slot] = j.max(self.string_fails[slot]);
        None
    }

    /// YAML: `---[\t ]*\r?\n(?:[\S\s]*?\r?\n)?---(?:\r?\n|(?!\S))`
    fn yaml(&mut self, p: usize) -> Option<usize> {
        if !self.text[p..].starts_with("---") {
            return None;
        }
        let b = self.blanks(p + 3);
        let nl = self.newline(b);
        if nl == 0 {
            return None;
        }
        let body = b + nl;
        if body >= self.yaml_fails {
            return None;
        }
        let mut k = body + 1;
        while k < self.n {
            if is_brk(self.b[k - 1]) && self.text[k..].starts_with("---") {
                if let Some(e) = self.closer(k + 3) {
                    return self.m(K::Skip, e);
                }
            }
            k += 1;
        }
        if self.text[body..].starts_with("---") {
            if let Some(e) = self.closer(body + 3) {
                return self.m(K::Skip, e);
            }
        }
        self.yaml_fails = body;
        None
    }

    /// DIRECTIVE: `%%{[\S\s]*?}%%(?:\r?\n|(?!\S))`
    fn directive(&mut self, p: usize) -> Option<usize> {
        if self.at(p + 2) != b'{' {
            return None;
        }
        let body = p + 3;
        if body >= self.directive_fails {
            return None;
        }
        let mut from = body;
        while let Some(off) = self.text[from..].find("}%%") {
            let k = from + off;
            if let Some(e) = self.closer(k + 3) {
                return self.m(K::Skip, e);
            }
            from = k + 1;
        }
        self.directive_fails = body;
        None
    }

    fn directive_or_comment(&mut self, p: usize) -> Option<usize> {
        if let Some(e) = self.directive(p) {
            return Some(e);
        }
        self.m(K::Skip, self.line_end(p + 2))
    }

    /// the first `}` at or after `q`; one search serves every start before what it found
    fn brace(&mut self, q: usize) -> Option<usize> {
        if let Some((from, at)) = self.brace_memo {
            if q >= from && at.is_none_or(|a| q <= a) {
                return at;
            }
        }
        let at = self.text[q..].find('}').map(|o| q + o);
        self.brace_memo = Some((q, at));
        at
    }

    fn accessibility(&mut self, p: usize) -> Option<usize> {
        let q = if matches!(self.at(p), b' ' | b'\t') { self.blanks(p) } else { p };
        let rest = &self.text[q..];
        if rest.starts_with("accDescr") {
            let r = q + 8;
            let colon = self.blanks(r);
            if self.at(colon) == b':' {
                let e = self.line_tail(colon + 1);
                return self.m(K::AccDescr, e);
            }
            let bb = self.spaces(r);
            if self.at(bb) == b'{' {
                if let Some(close) = self.brace(bb + 1) {
                    return self.m(K::AccDescr, close + 1);
                }
            }
        }
        if rest.starts_with("accTitle") {
            let r = self.blanks(q + 8);
            if self.at(r) == b':' {
                let e = self.line_tail(r + 1);
                return self.m(K::AccTitle, e);
            }
        }
        if rest.starts_with("title") {
            let r = q + 5;
            let e = if matches!(self.at(r), b' ' | b'\t') { self.line_tail(r + 1) } else { r };
            return self.m(K::Title, e);
        }
        None
    }
}
