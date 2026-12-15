//! The token rules of Mermaid's packet lexer (a Chevrotain lexer built from `packet.langium` and
//! `common.langium`), in its order: `packet-beta`, `packet`, `-` (its longer alternative being a
//! `---` block), `+`, `:`, `accDescr`, `accTitle`, `title`, integers, strings, line breaks, blanks
//! (skipped), `---` blocks, directives and comments (skipped). The first rule that matches wins; a
//! character no rule matches is an error, and Mermaid rejects the text.

use crate::shared::yaml::is_js_space;

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum T {
    PacketBeta,
    Packet,
    Dash,
    Plus,
    Colon,
    AccDescr,
    AccTitle,
    Title,
    Int,
    Str,
    Newline,
    Eof,
}

pub(crate) struct Tok {
    pub kind: T,
    pub a: usize,
    pub b: usize,
}

fn is_blank(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

fn is_break(c: u8) -> bool {
    c == b'\n' || c == b'\r'
}

/// `\s` at byte `p` of `text` (a JavaScript space, which may be a multi-byte character)
fn space_at(text: &str, p: usize) -> Option<usize> {
    let c = text[p..].chars().next()?;
    is_js_space(c).then_some(c.len_utf8())
}

struct Lexer<'a> {
    text: &'a str,
    b: &'a [u8],
    /// a `"` or `'` string starting before this fails (see [`Lexer::string`])
    fail: [usize; 2],
    yaml_fails: usize,
    directive_fails: usize,
    brace_from: usize,
    brace_at: Option<usize>,
}

impl Lexer<'_> {
    fn blanks(&self, mut q: usize) -> usize {
        while q < self.b.len() && is_blank(self.b[q]) {
            q += 1;
        }
        q
    }

    fn spaces(&self, mut q: usize) -> usize {
        while q < self.b.len() {
            if self.b[q] < 0x80 {
                if self.b[q] == b' ' || (9..=13).contains(&self.b[q]) {
                    q += 1;
                    continue;
                }
                break;
            }
            match space_at(self.text, q) {
                Some(n) => q += n,
                None => break,
            }
        }
        q
    }

    /// the length of the line break at `q` (`\r?\n`, or a lone CR), or 0
    fn newline(&self, q: usize) -> usize {
        match self.b.get(q) {
            Some(b'\n') => 1,
            Some(b'\r') => 1 + usize::from(self.b.get(q + 1) == Some(&b'\n')),
            _ => 0,
        }
    }

    /// `[^\n\r]*?(?=%%)|[^\n\r]*` from `q`: up to the first `%%` on the line, else the line end
    fn line_tail(&self, mut q: usize) -> usize {
        while q < self.b.len() {
            let c = self.b[q];
            if is_break(c) || (c == b'%' && self.b.get(q + 1) == Some(&b'%')) {
                break;
            }
            q += 1;
        }
        q
    }

    fn line_end(&self, mut q: usize) -> usize {
        while q < self.b.len() && !is_break(self.b[q]) {
            q += 1;
        }
        q
    }

    /// `word(?:(?=%%)|(?!\S))`: the end of `packet` at `p`, or None
    fn keyword(&self, word: &str, p: usize) -> Option<usize> {
        if !self.text[p..].starts_with(word) {
            return None;
        }
        let q = p + word.len();
        let ok = q >= self.b.len() || self.space_at_or_percent(q);
        ok.then_some(q)
    }

    fn space_at_or_percent(&self, q: usize) -> bool {
        (self.b[q] == b'%' && self.b.get(q + 1) == Some(&b'%')) || self.b[q] == b' ' || (9..=13).contains(&self.b[q]) || (self.b[q] >= 0x80 && space_at(self.text, q).is_some())
    }

    /// `(?:\r?\n|(?!\S))` at `q`: its end, or None
    fn closer(&self, q: usize) -> Option<usize> {
        let nl = self.newline(q);
        if nl > 0 {
            return Some(q + nl);
        }
        (q >= self.b.len() || self.spaces(q) > q).then_some(q)
    }

    /// `---[\t ]*\r?\n(?:[\S\s]*?\r?\n)?---(?:\r?\n|(?!\S))`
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
        let n = self.b.len();
        let mut k = body + 1;
        while k < n {
            if is_break(self.b[k - 1]) && self.text[k..].starts_with("---") {
                if let Some(e) = self.closer(k + 3) {
                    return Some(e);
                }
            }
            k += 1;
        }
        if self.text[body..].starts_with("---") {
            if let Some(e) = self.closer(body + 3) {
                return Some(e);
            }
        }
        self.yaml_fails = body;
        None
    }

    /// `%%{[\S\s]*?}%%(?:\r?\n|(?!\S))`
    fn directive(&mut self, p: usize) -> Option<usize> {
        if self.b.get(p + 2) != Some(&b'{') {
            return None;
        }
        let body = p + 3;
        if body >= self.directive_fails {
            return None;
        }
        let mut from = body;
        while let Some(k) = self.text[from..].find("}%%") {
            let k = from + k;
            if let Some(e) = self.closer(k + 3) {
                return Some(e);
            }
            from = k + 1;
        }
        self.directive_fails = body;
        None
    }

    /// the first `}` at or after `q`; one search serves every start up to what it found
    fn brace(&mut self, q: usize) -> Option<usize> {
        if q >= self.brace_from {
            match self.brace_at {
                Some(at) if q <= at => return Some(at),
                None if self.brace_from != usize::MAX => return None,
                _ => {}
            }
        }
        self.brace_from = q;
        self.brace_at = self.text[q..].find('}').map(|x| q + x);
        self.brace_at
    }

    /// `"([^"\\]|\\.)*"` or the same with `'`; None where there is no closing quote
    fn string(&mut self, p: usize, quote: u8) -> Option<usize> {
        let slot = usize::from(quote == b'\'');
        if p < self.fail[slot] {
            return None;
        }
        let n = self.b.len();
        let mut j = p + 1;
        while j < n {
            let c = self.b[j];
            if c == quote {
                return Some(j + 1);
            }
            if c == b'\\' {
                // `\.`: any character but a line terminator
                match self.text[j + 1..].chars().next() {
                    Some(ch) if !matches!(ch, '\n' | '\r' | '\u{2028}' | '\u{2029}') => j += 1 + ch.len_utf8(),
                    _ => break,
                }
            } else {
                j += 1;
            }
        }
        self.fail[slot] = j;
        None
    }

    /// `accDescr` after its keyword: `[\t ]*:` and a line tail, or `\s*{[^}]*}`
    fn acc_descr(&mut self, r: usize) -> Option<usize> {
        let colon = self.blanks(r);
        if self.b.get(colon) == Some(&b':') {
            return Some(self.line_tail(colon + 1));
        }
        let b = self.spaces(r);
        if self.b.get(b) != Some(&b'{') {
            return None;
        }
        self.brace(b + 1).map(|c| c + 1)
    }

    /// ACC_DESCR, ACC_TITLE and TITLE from the keyword at `q`
    fn accessibility_at(&mut self, q: usize) -> Option<(T, usize)> {
        let rest = &self.text[q..];
        if rest.starts_with("accDescr") {
            if let Some(e) = self.acc_descr(q + 8) {
                return Some((T::AccDescr, e));
            }
        }
        if rest.starts_with("accTitle") {
            let r = self.blanks(q + 8);
            if self.b.get(r) == Some(&b':') {
                return Some((T::AccTitle, self.line_tail(r + 1)));
            }
        }
        if rest.starts_with("title") {
            let r = q + 5;
            let e = if self.b.get(r).is_some_and(|&c| is_blank(c)) { self.line_tail(r + 1) } else { r };
            return Some((T::Title, e));
        }
        None
    }

    /// INT: `0|[1-9][0-9]*(?!\.)`
    fn int(&self, p: usize) -> Option<usize> {
        if self.b[p] == b'0' {
            return Some(p + 1);
        }
        let mut d = p + 1;
        while d < self.b.len() && self.b[d].is_ascii_digit() {
            d += 1;
        }
        if self.b.get(d) != Some(&b'.') {
            return Some(d);
        }
        (d - p >= 2).then_some(d - 1)
    }
}

/// Lex `text`, the diagram's text with the line break appended. None where a character matches no
/// rule.
pub(crate) fn lex(text: &str) -> Option<Vec<Tok>> {
    let b = text.as_bytes();
    let mut lx = Lexer { text, b, fail: [usize::MAX; 2], yaml_fails: usize::MAX, directive_fails: usize::MAX, brace_from: usize::MAX, brace_at: None };
    lx.fail = [0, 0];
    let mut out: Vec<Tok> = Vec::with_capacity(text.len() / 5 + 4);
    // v12 trimmed leading blanks (after removing comment lines)
    let mut p = lx.spaces(0);
    let n = b.len();
    while p < n {
        let c = b[p];
        let mut tok: Option<(T, usize)> = None;
        let mut skip: Option<usize> = None;
        if text[p..].starts_with("packet-beta") {
            tok = Some((T::PacketBeta, p + 11));
        } else if let Some(e) = lx.keyword("packet", p) {
            tok = Some((T::Packet, e));
        } else if c == b'-' {
            match lx.yaml(p) {
                Some(e) => skip = Some(e),
                None => tok = Some((T::Dash, p + 1)),
            }
        } else if c == b'+' {
            tok = Some((T::Plus, p + 1));
        } else if c == b':' {
            tok = Some((T::Colon, p + 1));
        } else if c.is_ascii_digit() {
            tok = Some((T::Int, lx.int(p)?));
        } else if c == b'"' || c == b'\'' {
            tok = Some((T::Str, lx.string(p, c)?));
        } else {
            // ACC_DESCR, ACC_TITLE and TITLE start with `[\t ]*`, which WHITESPACE would take
            let q = if is_blank(c) { lx.blanks(p) } else { p };
            if let Some((k, e)) = lx.accessibility_at(q) {
                tok = Some((k, e));
            } else if c == b'\n' || c == b'\r' {
                tok = Some((T::Newline, p + lx.newline(p)));
            } else if is_blank(c) {
                skip = Some(lx.blanks(p));
            } else if c == b'%' && b.get(p + 1) == Some(&b'%') {
                skip = Some(match lx.directive(p) {
                    Some(e) => e,
                    None => lx.line_end(p + 2),
                });
            } else {
                return None;
            }
        }
        if let Some(e) = skip {
            p = e;
        } else if let Some((k, e)) = tok {
            out.push(Tok { kind: k, a: p, b: e });
            p = e;
        }
    }
    out.push(Tok { kind: T::Eof, a: n, b: n });
    Some(out)
}
