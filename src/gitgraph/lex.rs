//! The gitGraph lexer: the token rules of Mermaid's Chevrotain lexer for `gitGraph.langium` (with
//! `common.langium` and `reference.langium`), in its order:
//!
//!   cherry-pick, gitGraph:, HIGHLIGHT, gitGraph, checkout, REVERSE, parent:, commit, NORMAL,
//!   branch, order:, switch, type:, merge, msg:, tag:, id:, LR, TB, BT, `:`, ACC_DESCR,
//!   ACC_TITLE, TITLE, INT, STRING, NEWLINE, WHITESPACE (skipped), YAML, DIRECTIVE,
//!   SINGLE_LINE_COMMENT (hidden), REFERENCE.
//!
//! Chevrotain facts it reproduces: the first rule in order wins, except that a word keyword (not
//! the `…:` ones) yields to REFERENCE, its longer alternative, where REFERENCE matches more
//! (`commits`, `cherry-pick03`); TITLE has none, so `titled` is TITLE `title` and REFERENCE `d`;
//! `gitGraph` needs a blank, `%%` or the end after it; a regex backtracks inside a rule (`10.5`
//! is INT `1`, INT `0`, then an error); `\s` is JavaScript's and `\w` is ASCII; `[^\n\r]` stops
//! at LF and CR only. Where no rule matches Chevrotain writes a lexical error, and the diagram is
//! rejected: the lexer fails at the first one.
//!
//! Comments, directives, `---` blocks and blanks are not tokens here (the parser never sees
//! them). Every scan is linear in the text: a digit run is scanned once, and a string, `accDescr
//! {…}`, YAML or directive scan that failed is not repeated for a start it covered.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum K {
    CherryPick,
    GitGraphColon,
    Highlight,
    GitGraph,
    Checkout,
    Reverse,
    Parent,
    Commit,
    Normal,
    Branch,
    Order,
    Switch,
    Type,
    Merge,
    Msg,
    Tag,
    Id,
    Lr,
    Tb,
    Bt,
    Colon,
    AccDescr,
    AccTitle,
    Title,
    Int,
    Str,
    Newline,
    Reference,
    Eof,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: u32,
    pub e: u32,
}

/// the keyword rules in Chevrotain's order: word, kind, and whether REFERENCE is its longer
/// alternative (every word keyword; not the `…:` ones)
const KEYWORDS: [(&str, K, bool); 20] = [
    ("cherry-pick", K::CherryPick, true),
    ("gitGraph:", K::GitGraphColon, false),
    ("HIGHLIGHT", K::Highlight, true),
    ("gitGraph", K::GitGraph, true),
    ("checkout", K::Checkout, true),
    ("REVERSE", K::Reverse, true),
    ("parent:", K::Parent, false),
    ("commit", K::Commit, true),
    ("NORMAL", K::Normal, true),
    ("branch", K::Branch, true),
    ("order:", K::Order, false),
    ("switch", K::Switch, true),
    ("type:", K::Type, false),
    ("merge", K::Merge, true),
    ("msg:", K::Msg, false),
    ("tag:", K::Tag, false),
    ("id:", K::Id, false),
    ("LR", K::Lr, true),
    ("TB", K::Tb, true),
    ("BT", K::Bt, true),
];

/// the first byte of each keyword, to skip the table for most words
fn keyword_start(c: u8) -> bool {
    matches!(c, b'c' | b'g' | b'H' | b'R' | b'p' | b'N' | b'b' | b'o' | b's' | b't' | b'm' | b'i' | b'L' | b'T' | b'B')
}

const SKIP: Option<K> = None;

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

/// the length of the JS `\s` character at `i`, or 0
fn space_len(text: &str, i: usize) -> usize {
    let b = text.as_bytes();
    match b.get(i) {
        None => 0,
        Some(&c) if c < 0x80 => usize::from(c == b' ' || (9..=13).contains(&c)),
        Some(_) => match text.get(i..).and_then(|r| r.chars().next()) {
            Some(c) if is_js_space_wide(c) => c.len_utf8(),
            _ => 0,
        },
    }
}

fn is_js_space_wide(c: char) -> bool {
    matches!(c, '\u{a0}' | '\u{1680}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}') || ('\u{2000}'..='\u{200a}').contains(&c)
}

/// whether the line terminator (what `.` does not match) starts at `i`
fn line_end_at(text: &str, i: usize) -> bool {
    let b = text.as_bytes();
    match b.get(i) {
        Some(b'\n' | b'\r') => true,
        Some(0xE2) => b.get(i + 1) == Some(&0x80) && matches!(b.get(i + 2), Some(0xA8 | 0xA9)),
        _ => false,
    }
}

struct Lexer<'a> {
    text: &'a str,
    b: &'a [u8],
    n: usize,
    kind: Option<K>,
    digits_from: usize,
    digits_to: usize,
    string_fails: [usize; 2],
    brace_from: usize,
    brace_at: Option<Option<usize>>,
    yaml_fails: usize,
    directive_fails: usize,
}

pub(crate) fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let mut lx = Lexer {
        text,
        b: text.as_bytes(),
        n: text.len(),
        kind: SKIP,
        digits_from: usize::MAX,
        digits_to: 0,
        string_fails: [0, 0],
        brace_from: usize::MAX,
        brace_at: None,
        yaml_fails: usize::MAX,
        directive_fails: usize::MAX,
    };
    let mut out = Vec::with_capacity(text.len() / 6 + 8);
    let mut p = 0;
    while p < lx.n {
        let Some(end) = lx.scan(p) else {
            let c = text[p..].chars().next().unwrap_or(' ');
            return Err(format!("Unexpected character `{c}`."));
        };
        if let Some(k) = lx.kind {
            out.push(Tok { k, s: p as u32, e: end as u32 });
        }
        p = end;
    }
    out.push(Tok { k: K::Eof, s: lx.n as u32, e: lx.n as u32 });
    Ok(out)
}

impl Lexer<'_> {
    fn at(&self, i: usize) -> u8 {
        self.b.get(i).copied().unwrap_or(0)
    }

    fn m(&mut self, k: K, end: usize) -> Option<usize> {
        self.kind = Some(k);
        Some(end)
    }

    fn skip(&mut self, end: usize) -> Option<usize> {
        self.kind = None;
        Some(end)
    }

    /// the end of the rule that matches at `p` (its kind in `self.kind`)
    fn scan(&mut self, p: usize) -> Option<usize> {
        let c = self.b[p];
        let mut e = None;
        if keyword_start(c) {
            e = self.keywords(p, c);
        }
        if e.is_none() && c == b':' {
            e = self.m(K::Colon, p + 1);
        }
        if e.is_none() {
            e = self.accessibility(p);
        }
        if e.is_none() && c.is_ascii_digit() {
            e = self.int(p);
        }
        if e.is_none() && (c == b'"' || c == b'\'') {
            e = self.string(p, c);
        }
        if e.is_none() {
            e = self.tail(p, c);
        }
        if e.is_none() && is_word(c) {
            let r = self.reference(p);
            e = self.m(K::Reference, r);
        }
        e
    }

    /// `word(?:(?=%%)|(?!\S))` after a word that ends at `q`
    fn boundary(&self, q: usize) -> bool {
        q >= self.n || space_len(self.text, q) > 0 || (self.at(q) == b'%' && self.at(q + 1) == b'%')
    }

    fn keywords(&mut self, p: usize, c: u8) -> Option<usize> {
        for (word, kind, longer) in KEYWORDS {
            if word.as_bytes()[0] != c || !self.b[p..].starts_with(word.as_bytes()) {
                continue;
            }
            let q = p + word.len();
            if kind == K::GitGraph && !self.boundary(q) {
                continue;
            }
            if longer {
                let r = self.reference(p);
                if r > q {
                    return self.m(K::Reference, r);
                }
            }
            return self.m(kind, q);
        }
        None
    }

    /// INT: `0|[1-9][0-9]*(?!\.)`, with the regex's backtracking
    fn int(&mut self, p: usize) -> Option<usize> {
        if self.b[p] == b'0' {
            return self.m(K::Int, p + 1);
        }
        let d = self.digits(p);
        if self.at(d) != b'.' {
            return self.m(K::Int, d);
        }
        if d - p >= 2 { self.m(K::Int, d - 1) } else { None }
    }

    /// REFERENCE from a `\w` at `p`: `\w([-./\w]*[-\w])?`, the run to its last `[-\w]`
    fn reference(&self, p: usize) -> usize {
        let mut last = p + 1;
        let mut j = p + 1;
        while j < self.n {
            let c = self.b[j];
            if is_word(c) || c == b'-' {
                last = j + 1;
            } else if c != b'.' && c != b'/' {
                break;
            }
            j += 1;
        }
        last
    }

    /// the end of the run of `[0-9]` from `q`, a run scanned once
    fn digits(&mut self, q: usize) -> usize {
        if self.digits_from != usize::MAX && q >= self.digits_from && q < self.digits_to {
            return self.digits_to;
        }
        let mut j = q;
        while j < self.n && self.b[j].is_ascii_digit() {
            j += 1;
        }
        self.digits_from = q;
        self.digits_to = j;
        j
    }

    fn blanks(&self, mut q: usize) -> usize {
        while q < self.n && is_blank(self.b[q]) {
            q += 1;
        }
        q
    }

    fn spaces(&self, mut q: usize) -> usize {
        loop {
            let l = space_len(self.text, q);
            if l == 0 {
                return q;
            }
            q += l;
        }
    }

    /// `[^\n\r]*?(?=%%)|[^\n\r]*` from `q`: the first `%%` on the line, else the line end
    fn line_tail(&self, q: usize) -> usize {
        let mut j = q;
        while j < self.n {
            let c = self.b[j];
            if c == b'\n' || c == b'\r' || (c == b'%' && self.at(j + 1) == b'%') {
                break;
            }
            j += 1;
        }
        j
    }

    /// the end of the run of `[^\n\r]` from `q`
    fn line_end(&self, mut q: usize) -> usize {
        while q < self.n && self.b[q] != b'\n' && self.b[q] != b'\r' {
            q += 1;
        }
        q
    }

    /// the first `}` at or after `q`; one search serves every start before what it found
    fn brace(&mut self, q: usize) -> Option<usize> {
        if let Some(at) = self.brace_at {
            if self.brace_from != usize::MAX && q >= self.brace_from && at.is_none_or(|a| q <= a) {
                return at;
            }
        }
        self.brace_from = q;
        let at = self.b[q.min(self.n)..].iter().position(|&c| c == b'}').map(|x| x + q);
        self.brace_at = Some(at);
        at
    }

    /// ACC_DESCR, ACC_TITLE and TITLE, which all start `[\t ]*` and a keyword
    fn accessibility(&mut self, p: usize) -> Option<usize> {
        let q = if is_blank(self.b[p]) { self.blanks(p) } else { p };
        let rest = &self.b[q..];
        if rest.starts_with(b"accDescr") {
            if let Some(e) = self.acc_descr(q + 8) {
                return self.m(K::AccDescr, e);
            }
        }
        if rest.starts_with(b"accTitle") {
            let r = self.blanks(q + 8);
            if self.at(r) == b':' {
                let e = self.line_tail(r + 1);
                return self.m(K::AccTitle, e);
            }
        }
        if rest.starts_with(b"title") {
            let r = q + 5;
            let e = if is_blank(self.at(r)) { self.line_tail(r + 1) } else { r };
            return self.m(K::Title, e);
        }
        None
    }

    /// after `accDescr`: `[\t ]*:` and a line tail, or `\s*{[^}]*}`
    fn acc_descr(&mut self, r: usize) -> Option<usize> {
        let colon = self.blanks(r);
        if self.at(colon) == b':' {
            return Some(self.line_tail(colon + 1));
        }
        let b = self.spaces(r);
        if self.at(b) != b'{' {
            return None;
        }
        self.brace(b + 1).map(|c| c + 1)
    }

    /// STRING: `"([^"\\]|\\.)*"` or the same with `'`. A scan fails at the end of the text or at a
    /// `\` before a line end. Every quote of its kind it passed was escaped, so the scan from one
    /// of them reads the same characters from there on and fails at the same place.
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
                if j + 1 >= self.n || line_end_at(self.text, j + 1) {
                    break;
                }
                // skip the escaped character whole
                let next = self.text[j + 1..].chars().next().map_or(1, char::len_utf8);
                j += 1 + next;
            } else {
                j += 1;
            }
        }
        self.string_fails[slot] = j;
        None
    }

    /// `\r?\n` or a lone CR at `q`: its length, or 0
    fn newline(&self, q: usize) -> usize {
        match self.at(q) {
            b'\n' => 1,
            b'\r' => 1 + usize::from(self.at(q + 1) == b'\n'),
            _ => 0,
        }
    }

    /// `(?:\r?\n|(?!\S))` at `q`: its end, or None
    fn closer(&self, q: usize) -> Option<usize> {
        let nl = self.newline(q);
        if nl > 0 {
            return Some(q + nl);
        }
        if q >= self.n || space_len(self.text, q) > 0 { Some(q) } else { None }
    }

    /// YAML: `---[\t ]*\r?\n(?:[\S\s]*?\r?\n)?---(?:\r?\n|(?!\S))`
    fn yaml(&mut self, p: usize) -> Option<usize> {
        if !self.b[p..].starts_with(b"---") {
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
            if matches!(self.b[k - 1], b'\n' | b'\r') && self.b[k..].starts_with(b"---") {
                if let Some(e) = self.closer(k + 3) {
                    self.kind = None;
                    return Some(e);
                }
            }
            k += 1;
        }
        if self.b[body.min(self.n)..].starts_with(b"---") {
            if let Some(e) = self.closer(body + 3) {
                self.kind = None;
                return Some(e);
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
        while let Some(x) = find(self.b, from, b"}%%") {
            if let Some(e) = self.closer(x + 3) {
                self.kind = None;
                return Some(e);
            }
            from = x + 1;
        }
        self.directive_fails = body;
        None
    }

    /// NEWLINE, WHITESPACE, YAML, DIRECTIVE and SINGLE_LINE_COMMENT
    fn tail(&mut self, p: usize, c: u8) -> Option<usize> {
        if c == b'\n' || c == b'\r' {
            let l = self.newline(p);
            return self.m(K::Newline, p + l);
        }
        if is_blank(c) {
            let e = self.blanks(p);
            return self.skip(e);
        }
        if c == b'-' {
            return self.yaml(p);
        }
        if c == b'%' && self.at(p + 1) == b'%' {
            if let Some(e) = self.directive(p) {
                return Some(e);
            }
            let e = self.line_end(p + 2);
            return self.skip(e);
        }
        None
    }
}

fn find(hay: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    if from >= hay.len() {
        return None;
    }
    hay[from..].windows(needle.len()).position(|w| w == needle).map(|x| x + from)
}
