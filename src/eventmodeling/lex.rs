//! The event model lexer: the token rules of Mermaid 12's Chevrotain lexer for
//! `event-modeling.langium`, in its order (first rule wins; every word keyword gives way to a
//! longer name). Whitespace, comments, `---` blocks and `%%{}%%` directives are skipped. Text no
//! rule matches is an error (the first one rejects the diagram).

use crate::shared::yaml::is_js_space;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum K {
    Eof,
    Header,
    Tf,
    Timeframe,
    Rf,
    Resetframe,
    Entity,
    Data,
    Note,
    Gwt,
    Given,
    When,
    Then,
    Ui,
    Pcr,
    Processor,
    Cmd,
    Command,
    Rmo,
    Readmodel,
    Evt,
    Event,
    Json,
    Jsobj,
    Figma,
    Salt,
    Uri,
    Md,
    Html,
    Text,
    Arrow,
    OpenRef,
    CloseRef,
    Backtick,
    Dot,
    Id,
    FrameId,
    DataInline,
    DataBlock,
    AccDescr,
    AccTitle,
    Title,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: usize,
    pub e: usize,
}

fn keyword(w: &str) -> Option<K> {
    Some(match w {
        "resetframe" => K::Resetframe,
        "readmodel" => K::Readmodel,
        "processor" => K::Processor,
        "timeframe" => K::Timeframe,
        "command" => K::Command,
        "entity" => K::Entity,
        "event" => K::Event,
        "jsobj" => K::Jsobj,
        "figma" => K::Figma,
        "given" => K::Given,
        "json" => K::Json,
        "salt" => K::Salt,
        "html" => K::Html,
        "text" => K::Text,
        "data" => K::Data,
        "note" => K::Note,
        "when" => K::When,
        "then" => K::Then,
        "rmo" => K::Rmo,
        "cmd" => K::Cmd,
        "evt" => K::Evt,
        "pcr" => K::Pcr,
        "uri" => K::Uri,
        "gwt" => K::Gwt,
        "ui" => K::Ui,
        "md" => K::Md,
        "tf" => K::Tf,
        "rf" => K::Rf,
        _ => return None,
    })
}

const UNSET: isize = -2;

/// a first-match search memo: the search from `from` found `at` (-1: none)
#[derive(Clone, Copy)]
struct Found {
    from: usize,
    at: isize,
}

#[derive(Clone, Copy)]
struct LastOnLine {
    end: usize,
    from: usize,
    last: isize,
}

struct Lexer<'a> {
    text: &'a str,
    b: &'a [u8],
    n: usize,
    kind: Option<K>, // None = skipped
    line_ends: Found,
    last_on_line: [LastOnLine; 3],
    block_closers: Found,
    comment_ends: Found,
    yaml_fails: usize,
    directive_fails: usize,
    brace_from: usize,
    brace_at: isize,
    string_fails: [usize; 2],
}

fn is_break(c: u8) -> bool {
    c == b'\n' || c == b'\r'
}

fn is_blank(c: u8) -> bool {
    c == b' ' || c == b'\t'
}

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

impl<'a> Lexer<'a> {
    fn ch(&self, p: usize) -> Option<char> {
        self.text.get(p..).and_then(|r| r.chars().next())
    }

    /// the character at `p` is JS `\s`
    fn space_at(&self, p: usize) -> Option<usize> {
        let c = self.ch(p)?;
        if is_js_space(c) { Some(c.len_utf8()) } else { None }
    }

    fn spaces(&self, mut q: usize) -> usize {
        while q < self.n {
            let c = self.b[q];
            if c < 0x80 {
                if matches!(c, b' ' | 9..=13) {
                    q += 1;
                } else {
                    break;
                }
            } else {
                match self.space_at(q) {
                    Some(l) => q += l,
                    None => break,
                }
            }
        }
        q
    }

    fn blanks(&self, mut q: usize) -> usize {
        while q < self.n && is_blank(self.b[q]) {
            q += 1;
        }
        q
    }

    fn line_end(&self, mut q: usize) -> usize {
        while q < self.n && !is_break(self.b[q]) {
            q += 1;
        }
        q
    }

    /// `[^\n\r]*?(?=%%)|[^\n\r]*`
    fn line_tail(&self, mut q: usize) -> usize {
        while q < self.n {
            let c = self.b[q];
            if is_break(c) || (c == b'%' && self.b.get(q + 1) == Some(&b'%')) {
                break;
            }
            q += 1;
        }
        q
    }

    fn newline(&self, q: usize) -> usize {
        match self.b.get(q) {
            Some(b'\n') => 1,
            Some(b'\r') => {
                if self.b.get(q + 1) == Some(&b'\n') {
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
        if q >= self.n || self.space_at(q).is_some() { Some(q) } else { None }
    }

    fn brace(&mut self, q: usize) -> isize {
        let at = self.brace_at;
        if at != UNSET && q >= self.brace_from && (at == -1 || q as isize <= at) {
            return at;
        }
        self.brace_from = q;
        self.brace_at = self.text.get(q..).and_then(|r| r.find('}')).map_or(-1, |p| (q + p) as isize);
        self.brace_at
    }

    fn acc_descr(&mut self, r: usize) -> Option<usize> {
        let colon = self.blanks(r);
        if self.b.get(colon) == Some(&b':') {
            return Some(self.line_tail(colon + 1));
        }
        let b = self.spaces(r);
        if self.b.get(b) != Some(&b'{') {
            return None;
        }
        let close = self.brace(b + 1);
        if close < 0 { None } else { Some(close as usize + 1) }
    }

    /// ACC_DESCR, ACC_TITLE and TITLE from their keyword at `q`
    fn accessibility_at(&mut self, q: usize) -> Option<usize> {
        let t = self.text;
        if t[q..].starts_with("accDescr") {
            if let Some(e) = self.acc_descr(q + 8) {
                self.kind = Some(K::AccDescr);
                return Some(e);
            }
        }
        if t[q..].starts_with("accTitle") {
            let r = self.blanks(q + 8);
            if self.b.get(r) == Some(&b':') {
                self.kind = Some(K::AccTitle);
                return Some(self.line_tail(r + 1));
            }
        }
        if t[q..].starts_with("title") {
            let r = q + 5;
            self.kind = Some(K::Title);
            return Some(if self.b.get(r).is_some_and(|&c| is_blank(c)) { self.line_tail(r + 1) } else { r });
        }
        None
    }

    fn search(memo: &mut Found, q: usize, find: impl FnOnce(usize) -> isize) -> isize {
        if memo.at != UNSET && q >= memo.from && (memo.at == -1 || q as isize <= memo.at) {
            return memo.at;
        }
        memo.from = q;
        memo.at = find(q);
        memo.at
    }

    /// first LF, CR, U+2028 or U+2029 at or after `q`
    fn line_end_of(&mut self, q: usize) -> usize {
        let (text, n) = (self.text, self.n);
        Self::search(&mut self.line_ends, q, |from| text[from..].find(['\n', '\r', '\u{2028}', '\u{2029}']).map_or(n, |p| from + p) as isize) as usize
    }

    fn inline(&mut self, p: usize, which: usize) -> Option<usize> {
        let end = self.line_end_of(p + 1);
        let closer = [b'}', b'"', b'\''][which];
        let memo = &mut self.last_on_line[which];
        if memo.end != end || p < memo.from {
            let mut last = -1isize;
            let mut j = end;
            while j > p + 1 {
                j -= 1;
                if self.b[j] == closer {
                    last = j as isize;
                    break;
                }
            }
            *memo = LastOnLine { end, from: p, last };
        }
        if memo.last > p as isize { Some(memo.last as usize + 1) } else { None }
    }

    fn block_closer(&mut self, q: usize) -> isize {
        let (text, b) = (self.text, self.b);
        let this = &*self;
        let mut memo = self.block_closers;
        let r = Self::search(&mut memo, q, |from| {
            let _ = text;
            let mut kk = from;
            while let Some(r) = b.get(kk..).and_then(|r| r.iter().position(|&c| c == b'}')) {
                kk += r;
                if kk >= 1 && is_break(b[kk - 1]) && this.closer(kk + 1).is_some() {
                    return kk as isize;
                }
                kk += 1;
            }
            -1
        });
        self.block_closers = memo;
        r
    }

    /// EM_DATA_BLOCK
    fn block(&mut self, p: usize) -> Option<usize> {
        let b = self.blanks(p + 1);
        let nl = self.newline(b);
        if nl == 0 {
            return None;
        }
        let body = b + nl;
        let q = self.block_closer(body + 1);
        if q >= 0 {
            return self.closer(q as usize + 1);
        }
        if self.b.get(body) != Some(&b'}') {
            return None;
        }
        self.closer(body + 1)
    }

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
            if is_break(self.b[k - 1]) && self.b[k..].starts_with(b"---") {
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

    fn directive(&mut self, p: usize) -> Option<usize> {
        if self.b.get(p + 2) != Some(&b'{') {
            return None;
        }
        let body = p + 3;
        if body >= self.directive_fails {
            return None;
        }
        let mut from = body;
        while let Some(r) = self.text.get(from..).and_then(|r| r.find("}%%")) {
            let k = from + r;
            if let Some(e) = self.closer(k + 3) {
                return Some(e);
            }
            from = k + 1;
        }
        self.directive_fails = body;
        None
    }

    fn word(&mut self, p: usize) -> usize {
        let mut j = p + 1;
        while j < self.n && is_word(self.b[j]) {
            j += 1;
        }
        let w = &self.text[p..j];
        if w == "eventmodeling" {
            let ok = j >= self.n || self.space_at(j).is_some() || (self.b[j] == b'%' && self.b.get(j + 1) == Some(&b'%'));
            self.kind = Some(if ok { K::Header } else { K::Id });
            return j;
        }
        self.kind = Some(keyword(w).unwrap_or(K::Id));
        j
    }

    /// the end of the rule that matches at `p` (its kind in `self.kind`)
    fn scan(&mut self, p: usize) -> Option<usize> {
        let c = self.b[p];
        if c.is_ascii_alphabetic() || c == b'_' {
            return Some(self.word(p));
        }
        // symbols
        match c {
            b'-' => {
                if self.text[p..].starts_with("->>") {
                    self.kind = Some(K::Arrow);
                    return Some(p + 3);
                }
                let e = self.yaml(p);
                self.kind = None;
                return e;
            }
            b'[' | b']' => {
                if self.b.get(p + 1) != Some(&c) {
                    return None;
                }
                self.kind = Some(if c == b'[' { K::OpenRef } else { K::CloseRef });
                return Some(p + 2);
            }
            b'`' => {
                self.kind = Some(K::Backtick);
                return Some(p + 1);
            }
            b'.' => {
                self.kind = Some(K::Dot);
                return Some(p + 1);
            }
            b'0'..=b'9' => {
                let mut j = p + 1;
                while j < p + 3 && self.b.get(j).is_some_and(|d| d.is_ascii_digit()) {
                    j += 1;
                }
                self.kind = Some(K::FrameId);
                return Some(j);
            }
            b'{' | b'"' | b'\'' => {
                let which = [b'{', b'"', b'\''].iter().position(|&o| o == c).unwrap();
                if let Some(e) = self.inline(p, which) {
                    self.kind = Some(K::DataInline);
                    return Some(e);
                }
                if c != b'{' {
                    return None;
                }
                let e = self.block(p)?;
                self.kind = Some(K::DataBlock);
                return Some(e);
            }
            _ => {}
        }
        if let Some(l) = self.space_at(p) {
            let _ = l;
            if is_blank(c) {
                let q = self.blanks(p);
                if let Some(e) = self.accessibility_at(q) {
                    return Some(e);
                }
            }
            self.kind = None;
            return Some(self.spaces(p));
        }
        // hidden rules
        let d = self.b.get(p + 1).copied();
        if c == b'%' && d == Some(b'%') {
            if let Some(e) = self.directive(p) {
                self.kind = None;
                return Some(e);
            }
            self.kind = None;
            return Some(self.line_end(p + 2));
        }
        if c != b'/' {
            return None;
        }
        if d == Some(b'*') {
            let (text, n) = (self.text, self.n);
            let _ = n;
            let close = Self::search(&mut self.comment_ends, p + 2, |from| text[from..].find("*/").map_or(-1, |x| (from + x) as isize));
            if close < 0 {
                return None;
            }
            self.kind = None;
            return Some(close as usize + 2);
        }
        if d == Some(b'/') {
            self.kind = None;
            return Some(self.line_end(p + 2));
        }
        None
    }
}

/// Lex the prepared text (which ends with a line break); the first unmatched text is an error.
pub(crate) fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let n = text.len();
    let f = Found { from: usize::MAX, at: UNSET };
    let l = LastOnLine { end: usize::MAX, from: usize::MAX, last: -1 };
    let mut lx = Lexer {
        text,
        b: text.as_bytes(),
        n,
        kind: None,
        line_ends: f,
        last_on_line: [l; 3],
        block_closers: f,
        comment_ends: f,
        yaml_fails: usize::MAX,
        directive_fails: usize::MAX,
        brace_from: usize::MAX,
        brace_at: UNSET,
        string_fails: [0; 2],
    };
    let _ = lx.string_fails;
    let mut toks = Vec::with_capacity(n / 4 + 8);
    let mut p = 0;
    while p < n {
        // `from` memos start "unset": usize::MAX makes `q >= from` false until set
        match lx.scan(p) {
            None => {
                let near: String = text[p..].chars().take(12).collect();
                return Err(format!("Unexpected text `{}` at offset {p}.", near.trim_end()));
            }
            Some(end) => {
                if let Some(k) = lx.kind {
                    toks.push(Tok { k, s: p, e: end });
                }
                p = end;
            }
        }
    }
    toks.push(Tok { k: K::Eof, s: n, e: n });
    Ok(toks)
}
