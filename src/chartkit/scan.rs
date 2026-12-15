//! The scanning primitives of Mermaid 13's langium-family lexers (`rule-lexer.ts`): the
//! first-rule-wins loop with its error runs, and the scans for the terminals every one of
//! them shares (`title`, `accTitle`, `accDescr`, quoted strings, YAML blocks, directives and
//! comments). Positions are byte offsets in the prepared text, which ends in the line break
//! that Mermaid appends.

use crate::shared::yaml::is_js_space;

pub(crate) const NEWLINE: u16 = 0;
pub(crate) const ERROR: u16 = 1;
pub(crate) const TITLE: u16 = 2;
pub(crate) const ACC_TITLE: u16 = 3;
pub(crate) const ACC_DESCR: u16 = 4;
pub(crate) const STRING: u16 = 5;
pub(crate) const YAML: u16 = 6;
pub(crate) const DIRECTIVE: u16 = 7;
pub(crate) const COMMENT: u16 = 8;
pub(crate) const EOF: u16 = 9;
/// the first kind a diagram defines for itself
pub(crate) const OWN: u16 = 16;
/// a match that writes no token (WHITESPACE)
pub(crate) const SKIP: u16 = u16::MAX;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub kind: u16,
    pub s: usize,
    pub e: usize,
}

/// `[A-Za-z0-9_]`
pub(crate) fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

pub(crate) struct Lx<'a> {
    pub t: &'a str,
    pub b: &'a [u8],
    /// the length of the text, its appended line break included
    pub n: usize,
    string_fails: [usize; 2],
    yaml_fails: usize,
    directive_fails: usize,
    digits: (usize, usize),
    brace: (usize, isize),
}

const UNSET: isize = -2;

impl<'a> Lx<'a> {
    pub fn new(t: &'a str) -> Self {
        Lx { t, b: t.as_bytes(), n: t.len(), string_fails: [0, 0], yaml_fails: usize::MAX, directive_fails: usize::MAX, digits: (usize::MAX, 0), brace: (0, UNSET) }
    }

    /// the byte at `p`, or 0 past the end
    #[inline]
    pub fn at(&self, p: usize) -> u8 {
        self.b.get(p).copied().unwrap_or(0)
    }

    /// the length of the JS whitespace at `p`, or 0
    pub fn space_len(&self, p: usize) -> usize {
        match self.b.get(p) {
            None => 0,
            Some(&c) if c < 0x80 => usize::from(c == b' ' || (9..=13).contains(&c)),
            Some(_) => match self.t.get(p..).and_then(|s| s.chars().next()) {
                Some(c) if is_js_space(c) => c.len_utf8(),
                _ => 0,
            },
        }
    }

    pub fn starts(&self, p: usize, w: &str) -> bool {
        self.b.get(p..).is_some_and(|r| r.starts_with(w.as_bytes()))
    }

    /// the end of the run of `[\t ]` from `q`
    pub fn blanks(&self, mut q: usize) -> usize {
        while q < self.n && (self.b[q] == b' ' || self.b[q] == b'\t') {
            q += 1;
        }
        q
    }

    /// the end of the run of `\s` from `q`
    pub fn spaces(&self, mut q: usize) -> usize {
        loop {
            let l = self.space_len(q);
            if l == 0 {
                return q;
            }
            q += l;
        }
    }

    /// the end of the run of `[0-9]` from `q`, a run scanned once
    pub fn digits(&mut self, q: usize) -> usize {
        if q >= self.digits.0 && q < self.digits.1 {
            return self.digits.1;
        }
        let mut j = q;
        while j < self.n && self.b[j].is_ascii_digit() {
            j += 1;
        }
        self.digits = (q, j);
        j
    }

    /// the end of the run of `[^\n\r]` from `q`
    pub fn line_end(&self, mut q: usize) -> usize {
        while q < self.n && self.b[q] != b'\n' && self.b[q] != b'\r' {
            q += 1;
        }
        q
    }

    /// `[^\n\r]*?(?=%%)|[^\n\r]*`
    pub fn line_tail(&self, mut q: usize) -> usize {
        while q < self.n {
            let c = self.b[q];
            if c == b'\n' || c == b'\r' || (c == b'%' && self.at(q + 1) == b'%') {
                break;
            }
            q += 1;
        }
        q
    }

    /// `word(?:(?=%%)|(?!\S))` after a word that ends at `q`
    pub fn boundary(&self, q: usize) -> bool {
        q >= self.n || self.space_len(q) > 0 || (self.at(q) == b'%' && self.at(q + 1) == b'%')
    }

    pub fn keyword(&self, w: &str, p: usize) -> Option<usize> {
        if !self.starts(p, w) {
            return None;
        }
        let q = p + w.len();
        self.boundary(q).then_some(q)
    }

    /// the length of the line break at `q` (`\r?\n`, or a lone CR), or 0
    pub fn newline(&self, q: usize) -> usize {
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

    /// the first `}` at or after `q`
    pub fn brace(&mut self, q: usize) -> Option<usize> {
        let (from, at) = self.brace;
        if at != UNSET && q >= from && (at == -1 || q as isize <= at) {
            return (at >= 0).then_some(at as usize);
        }
        let r = self.b.get(q..).and_then(|s| s.iter().position(|&c| c == b'}')).map(|p| p + q);
        self.brace = (q, r.map_or(-1, |v| v as isize));
        r
    }

    /// `accDescr`, `accTitle` and `title` (with the blanks before them) from `p`
    pub fn accessibility(&mut self, p: usize) -> Option<(u16, usize)> {
        let q = if matches!(self.at(p), b' ' | b'\t') { self.blanks(p) } else { p };
        self.accessibility_at(q)
    }

    pub fn accessibility_at(&mut self, q: usize) -> Option<(u16, usize)> {
        if self.starts(q, "accDescr") {
            if let Some(e) = self.acc_descr(q + 8) {
                return Some((ACC_DESCR, e));
            }
        }
        if self.starts(q, "accTitle") {
            let r = self.blanks(q + 8);
            if self.at(r) == b':' {
                return Some((ACC_TITLE, self.line_tail(r + 1)));
            }
        }
        if self.starts(q, "title") {
            let r = q + 5;
            return Some((TITLE, if matches!(self.at(r), b' ' | b'\t') { self.line_tail(r + 1) } else { r }));
        }
        None
    }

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

    /// STRING: `"([^"\\]|\\.)*"` or the same with `'`
    pub fn string(&mut self, p: usize, quote: u8) -> Option<usize> {
        let k = usize::from(quote != b'"');
        if p < self.string_fails[k] {
            return None;
        }
        let mut j = p + 1;
        while j < self.n {
            let c = self.b[j];
            if c == quote {
                return Some(j + 1);
            }
            if c == b'\\' {
                if j + 1 >= self.n || self.is_line_end_at(j + 1) {
                    break;
                }
                // `\` and the character after it, which may be multi-byte
                j += 1 + self.t[j + 1..].chars().next().map_or(1, char::len_utf8);
            } else {
                j += 1;
            }
        }
        self.string_fails[k] = j;
        None
    }

    fn is_line_end_at(&self, p: usize) -> bool {
        match self.b[p] {
            b'\n' | b'\r' => true,
            0xe2 => self.starts(p, "\u{2028}") || self.starts(p, "\u{2029}"),
            _ => false,
        }
    }

    /// `(?:\r?\n|(?!\S))` at `q`
    pub fn closer(&self, q: usize) -> Option<usize> {
        let nl = self.newline(q);
        if nl > 0 {
            return Some(q + nl);
        }
        (q >= self.n || self.space_len(q) > 0).then_some(q)
    }

    /// YAML: `---[\t ]*\r?\n(?:[\S\s]*?\r?\n)?---(?:\r?\n|(?!\S))`
    pub fn yaml(&mut self, p: usize) -> Option<usize> {
        if !self.starts(p, "---") {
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
        for k in body + 1..self.n {
            if !matches!(self.b[k - 1], b'\n' | b'\r') || !self.starts(k, "---") {
                continue;
            }
            if let Some(e) = self.closer(k + 3) {
                return Some(e);
            }
        }
        if self.starts(body, "---") {
            if let Some(e) = self.closer(body + 3) {
                return Some(e);
            }
        }
        self.yaml_fails = body;
        None
    }

    /// DIRECTIVE: `%%{[\S\s]*?}%%(?:\r?\n|(?!\S))`
    pub fn directive(&mut self, p: usize) -> Option<usize> {
        if self.at(p + 2) != b'{' {
            return None;
        }
        let body = p + 3;
        if body >= self.directive_fails {
            return None;
        }
        let mut from = body;
        while let Some(off) = self.t.get(from..).and_then(|s| s.find("}%%")) {
            let k = from + off;
            if let Some(e) = self.closer(k + 3) {
                return Some(e);
            }
            from = k + 1;
        }
        self.directive_fails = body;
        None
    }

    /// the shared trivia: NEWLINE, WHITESPACE, YAML, DIRECTIVE and SINGLE_LINE_COMMENT
    pub fn common(&mut self, p: usize, with_yaml: bool) -> Option<(u16, usize)> {
        let c = self.at(p);
        if c == b'\n' || c == b'\r' {
            return Some((NEWLINE, p + self.newline(p)));
        }
        if c == b' ' || c == b'\t' {
            return Some((SKIP, self.blanks(p)));
        }
        if with_yaml && c == b'-' {
            return self.yaml(p).map(|e| (YAML, e));
        }
        if c == b'%' && self.at(p + 1) == b'%' {
            if let Some(e) = self.directive(p) {
                return Some((DIRECTIVE, e));
            }
            return Some((COMMENT, self.line_end(p + 2)));
        }
        None
    }
}

/// Run `scan` (the diagram's rules, in Mermaid's order) over the text with the first-rule-wins
/// loop. Tokens of kinds in `drop` are not kept. The last token is `EOF`.
pub(crate) fn run(text: &str, drop: &[u16], mut scan: impl FnMut(&mut Lx, usize) -> Option<(u16, usize)>) -> Vec<Tok> {
    let mut lx = Lx::new(text);
    let n = lx.n;
    let mut out = Vec::with_capacity(n / 6 + 8);
    // leading blanks were trimmed by the preparation; Mermaid trims again
    let mut p = lx.spaces(0).min(n.saturating_sub(1));
    let mut error: Option<usize> = None;
    while p < n {
        match scan(&mut lx, p) {
            None => {
                if error.is_none() {
                    error = Some(p);
                }
                p += text[p..].chars().next().map_or(1, char::len_utf8);
            }
            Some((kind, end)) => {
                if let Some(s) = error.take() {
                    out.push(Tok { kind: ERROR, s, e: p });
                }
                if kind != SKIP && !drop.contains(&kind) {
                    out.push(Tok { kind, s: p, e: end });
                }
                // a rule that matches nothing would not advance
                p = end.max(p + usize::from(end == p));
            }
        }
    }
    if let Some(s) = error {
        out.push(Tok { kind: ERROR, s, e: n });
    }
    out.push(Tok { kind: EOF, s: n, e: n });
    out
}
