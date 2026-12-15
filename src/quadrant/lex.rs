//! The quadrant lexer: the rules of Mermaid 12's `quadrant.jison`, in jison's order and with its
//! start conditions (`packages/diagram-quadrant/src/parser/lexer.ts`): the first rule of the
//! current start condition that matches wins, and ASCII letters match without regard to case.

use crate::chartkit::scan::{Lx, Tok, EOF, ERROR, NEWLINE, OWN, is_word};

pub(super) const QUADRANT: u16 = OWN;
pub(super) const TITLE: u16 = OWN + 1;
pub(super) const TITLE_VALUE: u16 = OWN + 2;
pub(super) const ACC_TITLE: u16 = OWN + 3;
pub(super) const ACC_TITLE_VALUE: u16 = OWN + 4;
pub(super) const ACC_DESCR: u16 = OWN + 5;
pub(super) const ACC_DESCR_VALUE: u16 = OWN + 6;
pub(super) const ACC_DESCR_MULTILINE: u16 = OWN + 7;
pub(super) const ACC_DESCR_MULTILINE_VALUE: u16 = OWN + 8;
pub(super) const ACC_DESCR_MULTILINE_END: u16 = OWN + 9;
pub(super) const X_AXIS: u16 = OWN + 10;
pub(super) const Y_AXIS: u16 = OWN + 11;
pub(super) const AXIS_DELIM: u16 = OWN + 12;
pub(super) const QUADRANT_1: u16 = OWN + 13; // ..+16
pub(super) const CLASSDEF: u16 = OWN + 17;
pub(super) const MD_STRING_START: u16 = OWN + 18;
pub(super) const MD_STR: u16 = OWN + 19;
pub(super) const MD_STRING_END: u16 = OWN + 20;
pub(super) const STRING_START: u16 = OWN + 21;
pub(super) const STR: u16 = OWN + 22;
pub(super) const STRING_END: u16 = OWN + 23;
pub(super) const CLASS_MARKER: u16 = OWN + 24;
pub(super) const CLASS_NAME: u16 = OWN + 25;
pub(super) const POINT_START: u16 = OWN + 26;
pub(super) const POINT_X: u16 = OWN + 27;
pub(super) const POINT_COMMA: u16 = OWN + 28;
pub(super) const POINT_Y: u16 = OWN + 29;
pub(super) const POINT_END: u16 = OWN + 30;
pub(super) const ALPHA: u16 = OWN + 31;
pub(super) const UNICODE_TEXT: u16 = OWN + 32;
pub(super) const COLON: u16 = OWN + 33;
pub(super) const PLUS: u16 = OWN + 34;
pub(super) const COMMA: u16 = OWN + 35;
pub(super) const EQUALS: u16 = OWN + 36;
pub(super) const MULT: u16 = OWN + 37;
pub(super) const BRKT: u16 = OWN + 38;
pub(super) const UNDERSCORE: u16 = OWN + 39;
pub(super) const DOT: u16 = OWN + 40;
pub(super) const AMP: u16 = OWN + 41;
pub(super) const MINUS: u16 = OWN + 42;
pub(super) const NUM: u16 = OWN + 43;
pub(super) const SPACE: u16 = OWN + 44;
pub(super) const SEMI: u16 = OWN + 45;
pub(super) const PUNCTUATION: u16 = OWN + 46;
pub(super) const T_EOF: u16 = OWN + 47;
const COMMENT_K: u16 = OWN + 48;

#[derive(Clone, Copy, PartialEq)]
enum S {
    Initial,
    Title,
    AccTitle,
    AccDescr,
    Multiline,
    MdString,
    Str,
    ClassName,
    PointStart,
    PointX,
    PointY,
}

/// the case-insensitive `word` (lower case) at `p`
fn literal(lx: &Lx, word: &str, p: usize) -> Option<usize> {
    let w = word.as_bytes();
    let b = lx.b.get(p..p + w.len())?;
    b.iter().zip(w).all(|(a, w)| a.to_ascii_lowercase() == *w).then_some(p + w.len())
}

fn spaces_only(lx: &Lx, mut p: usize) -> usize {
    while p < lx.n && lx.b[p] == b' ' {
        p += 1;
    }
    p
}

/// `" "*word" "*`
fn padded(lx: &Lx, word: &str, p: usize) -> Option<usize> {
    let e = literal(lx, word, spaces_only(lx, p))?;
    Some(spaces_only(lx, e))
}

fn keyword(lx: &Lx, word: &str, p: usize) -> Option<usize> {
    let e = literal(lx, word, p)?;
    (!is_word(lx.at(e))).then_some(e)
}

fn word_then(lx: &Lx, word: &str, c: u8, p: usize) -> Option<usize> {
    let e = literal(lx, word, p)?;
    let b = lx.spaces(e);
    (lx.at(b) == c).then(|| lx.spaces(b + 1))
}

/// `(1)|(0(.\d+)?)` with the `.` any character but a line terminator
fn coordinate(lx: &Lx, p: usize) -> Option<usize> {
    match lx.at(p) {
        b'1' => Some(p + 1),
        b'0' => {
            let Some(c) = lx.t.get(p + 1..).and_then(|s| s.chars().next()) else { return Some(p + 1) };
            let dot_ok = !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}') && c.len_utf16() == 1;
            let q = p + 1 + c.len_utf8();
            if dot_ok && lx.at(q).is_ascii_digit() {
                let mut j = q + 1;
                while j < lx.n && lx.b[j].is_ascii_digit() {
                    j += 1;
                }
                return Some(j);
            }
            Some(p + 1)
        }
        _ => None,
    }
}

/// `" "*\-\-+\>" "*`
fn delimiter(lx: &Lx, p: usize) -> Option<usize> {
    let s = spaces_only(lx, p);
    let mut j = s;
    while j < lx.n && lx.b[j] == b'-' {
        j += 1;
    }
    (j - s >= 2 && lx.at(j) == b'>').then(|| spaces_only(lx, j + 1))
}

fn spaces_then_dashes(lx: &Lx, p: usize) -> usize {
    let mut j = spaces_only(lx, p);
    while j < lx.n && lx.b[j] == b'-' {
        j += 1;
    }
    j
}

/// `\s*\:\s*\[\s*`
fn point_start(lx: &Lx, p: usize) -> Option<usize> {
    let a = lx.spaces(p);
    if lx.at(a) != b':' {
        return None;
    }
    let b = lx.spaces(a + 1);
    (lx.at(b) == b'[').then(|| lx.spaces(b + 1))
}

fn is_punctuation(c: u8) -> bool {
    matches!(c, b'!' | b'"' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b',' | b'-' | b'.' | b'`' | b'?' | b'\\' | b'_' | b'/')
}

struct Lexer<'a> {
    lx: Lx<'a>,
    out: Vec<Tok>,
    state: S,
    stack: Vec<S>,
    /// per blank-led rule, the end of the blank run it last failed across
    failed_to: [usize; 64],
}

impl Lexer<'_> {
    fn emit(&mut self, kind: u16, s: usize, e: usize) {
        if kind != COMMENT_K {
            self.out.push(Tok { kind, s, e });
        }
    }

    fn begin(&mut self, s: S) {
        self.stack.push(self.state);
        self.state = s;
    }

    fn pop(&mut self) {
        self.state = self.stack.pop().unwrap_or(S::Initial);
    }

    /// try a blank-led rule `k` with memo: `lead` is the end of its blank run
    fn led(&mut self, k: usize, p: usize, lead: impl Fn(&Lx, usize) -> usize, m: impl Fn(&Lx, usize) -> Option<usize>) -> Option<usize> {
        if p < self.failed_to[k] {
            return None;
        }
        let r = m(&self.lx, p);
        if r.is_none() {
            self.failed_to[k] = lead(&self.lx, p);
        }
        r
    }

    /// the first rule of the current state that matches at `p`: its end, with its token and
    /// actions applied
    fn step(&mut self, p: usize) -> Option<usize> {
        let n = self.lx.n;
        let c = self.lx.at(p);
        match self.state {
            S::Title | S::AccTitle | S::AccDescr => {
                let e = self.lx.t[p.min(n)..].find('\n').map_or(n, |i| p + i);
                self.emit([TITLE_VALUE, ACC_TITLE_VALUE, ACC_DESCR_VALUE][self.state as usize - 1], p, e);
                self.pop();
                Some(e)
            }
            S::Multiline => {
                if c == b'}' && p < n {
                    self.emit(ACC_DESCR_MULTILINE_END, p, p + 1);
                    self.pop();
                    return Some(p + 1);
                }
                let e = self.lx.t[p.min(n)..].find('}').map_or(n, |i| p + i);
                self.emit(ACC_DESCR_MULTILINE_VALUE, p, e);
                Some(e)
            }
            S::MdString => {
                if p < n && c != b'`' && c != b'"' {
                    let mut j = p;
                    while j < n && self.lx.b[j] != b'`' && self.lx.b[j] != b'"' {
                        j += 1;
                    }
                    self.emit(MD_STR, p, j);
                    return Some(j);
                }
                if c == b'`' && self.lx.at(p + 1) == b'"' {
                    self.emit(MD_STRING_END, p, p + 2);
                    self.pop();
                    return Some(p + 2);
                }
                None
            }
            S::Str => {
                if c == b'"' && p < n {
                    self.emit(STRING_END, p, p + 1);
                    self.pop();
                    return Some(p + 1);
                }
                let e = self.lx.t[p.min(n)..].find('"').map_or(n, |i| p + i);
                self.emit(STR, p, e);
                Some(e)
            }
            S::ClassName => {
                let mut j = p;
                while j < n && is_word(self.lx.b[j]) {
                    j += 1;
                }
                if j > p {
                    self.emit(CLASS_NAME, p, j);
                    self.pop();
                    return Some(j);
                }
                None
            }
            S::PointStart => {
                if let Some(e) = coordinate(&self.lx, p) {
                    self.emit(POINT_X, p, e);
                    self.begin(S::PointX);
                    return Some(e);
                }
                let a = self.lx.spaces(p);
                if self.lx.at(a) == b']' {
                    let e = spaces_only(&self.lx, a + 1);
                    self.emit(POINT_END, p, e);
                    self.pop();
                    return Some(e);
                }
                None
            }
            S::PointX => {
                let a = self.lx.spaces(p);
                if self.lx.at(a) == b',' {
                    let e = self.lx.spaces(a + 1);
                    self.emit(POINT_COMMA, p, e);
                    self.pop();
                    self.begin(S::PointY);
                    return Some(e);
                }
                None
            }
            S::PointY => {
                let e = coordinate(&self.lx, p)?;
                self.emit(POINT_Y, p, e);
                self.pop();
                Some(e)
            }
            S::Initial => self.initial(p),
        }
    }

    fn initial(&mut self, p: usize) -> Option<usize> {
        let n = self.lx.n;
        let c = self.lx.at(p);
        // 0: `%%(?!\{)[^\n]*`
        if c == b'%' && self.lx.at(p + 1) == b'%' && self.lx.at(p + 2) != b'{' {
            let e = self.lx.t[p..].find('\n').map_or(n, |i| p + i);
            self.emit(COMMENT_K, p, e);
            return Some(e);
        }
        // 1: `[^}]%%[^\n]*`
        if p < n && c != b'}' {
            let cl = self.lx.t[p..].chars().next().map_or(1, char::len_utf8);
            if cl < 4 && self.lx.at(p + cl) == b'%' && self.lx.at(p + cl + 1) == b'%' {
                let q = p + cl + 2;
                let e = self.lx.t[q..].find('\n').map_or(n, |i| q + i);
                self.emit(COMMENT_K, p, e);
                return Some(e);
            }
        }
        // 2: newlines
        if c == b'\n' || c == b'\r' {
            let mut j = p;
            while j < n && (self.lx.b[j] == b'\n' || self.lx.b[j] == b'\r') {
                j += 1;
            }
            self.emit(NEWLINE, p, j);
            return Some(j);
        }
        // 3: `%%[^\n]*`
        if c == b'%' && self.lx.at(p + 1) == b'%' {
            let e = self.lx.t[p..].find('\n').map_or(n, |i| p + i);
            self.emit(COMMENT_K, p, e);
            return Some(e);
        }
        // 4, 6, 8, 10
        if matches!(c, b't' | b'T') {
            if let Some(e) = keyword(&self.lx, "title", p) {
                self.emit(TITLE, p, e);
                self.begin(S::Title);
                return Some(e);
            }
        }
        if matches!(c, b'a' | b'A') {
            if let Some(e) = word_then(&self.lx, "acctitle", b':', p) {
                self.emit(ACC_TITLE, p, e);
                self.begin(S::AccTitle);
                return Some(e);
            }
            if let Some(e) = word_then(&self.lx, "accdescr", b':', p) {
                self.emit(ACC_DESCR, p, e);
                self.begin(S::AccDescr);
                return Some(e);
            }
            if let Some(e) = word_then(&self.lx, "accdescr", b'{', p) {
                self.emit(ACC_DESCR_MULTILINE, p, e);
                self.begin(S::Multiline);
                return Some(e);
            }
        }
        // 13, 14: padded axes; 15: delimiter; 16..19: quadrant-N
        if matches!(c, b' ' | b'x' | b'X') {
            if let Some(e) = self.led(13, p, |lx, p| spaces_only(lx, p), |lx, p| padded(lx, "x-axis", p)) {
                self.emit(X_AXIS, p, e);
                return Some(e);
            }
        }
        if matches!(c, b' ' | b'y' | b'Y') {
            if let Some(e) = self.led(14, p, |lx, p| spaces_only(lx, p), |lx, p| padded(lx, "y-axis", p)) {
                self.emit(Y_AXIS, p, e);
                return Some(e);
            }
        }
        if matches!(c, b' ' | b'-') {
            if let Some(e) = self.led(15, p, spaces_then_dashes, delimiter) {
                self.emit(AXIS_DELIM, p, e);
                return Some(e);
            }
        }
        if matches!(c, b' ' | b'q' | b'Q') {
            for (i, w) in ["quadrant-1", "quadrant-2", "quadrant-3", "quadrant-4"].iter().enumerate() {
                if let Some(e) = self.led(16 + i, p, |lx, p| spaces_only(lx, p), |lx, p| padded(lx, w, p)) {
                    self.emit(QUADRANT_1 + i as u16, p, e);
                    return Some(e);
                }
            }
        }
        // 20: classDef
        if matches!(c, b'c' | b'C') {
            if let Some(e) = keyword(&self.lx, "classdef", p) {
                self.emit(CLASSDEF, p, e);
                return Some(e);
            }
        }
        // 21, 24: strings
        if c == b'"' {
            if self.lx.at(p + 1) == b'`' {
                self.emit(MD_STRING_START, p, p + 2);
                self.begin(S::MdString);
                return Some(p + 2);
            }
            self.emit(STRING_START, p, p + 1);
            self.begin(S::Str);
            return Some(p + 1);
        }
        // 27: `:::`
        if c == b':' && self.lx.at(p + 1) == b':' && self.lx.at(p + 2) == b':' {
            self.emit(CLASS_MARKER, p, p + 3);
            self.begin(S::ClassName);
            return Some(p + 3);
        }
        // 29: `\s*:\s*\[\s*`
        if c == b':' || self.lx.space_len(p) > 0 {
            if let Some(e) = self.led(29, p, |lx, p| lx.spaces(p), point_start) {
                self.emit(POINT_START, p, e);
                self.begin(S::PointStart);
                return Some(e);
            }
        }
        // 34: quadrantChart
        if matches!(c, b' ' | b'q' | b'Q') {
            if let Some(e) = self.led(34, p, |lx, p| spaces_only(lx, p), |lx, p| padded(lx, "quadrantchart", p)) {
                self.emit(QUADRANT, p, e);
                return Some(e);
            }
        }
        // 35..: runs and single characters
        if c.is_ascii_alphabetic() {
            let mut j = p;
            while j < n && self.lx.b[j].is_ascii_alphabetic() {
                j += 1;
            }
            self.emit(ALPHA, p, j);
            return Some(j);
        }
        if c >= 0x80 {
            let mut j = p;
            while j < n && self.lx.b[j] >= 0x80 {
                j += 1;
            }
            self.emit(UNICODE_TEXT, p, j);
            return Some(j);
        }
        if p < n {
            let single = match c {
                b':' => Some(COLON),
                b'+' => Some(PLUS),
                b',' => Some(COMMA),
                b'=' => Some(EQUALS),
                b'*' => Some(MULT),
                b'#' => Some(BRKT),
                b'_' => Some(UNDERSCORE),
                b'.' => Some(DOT),
                b'&' => Some(AMP),
                b'-' => Some(MINUS),
                _ => None,
            };
            if let Some(k) = single {
                self.emit(k, p, p + 1);
                return Some(p + 1);
            }
            if c.is_ascii_digit() {
                let mut j = p;
                while j < n && self.lx.b[j].is_ascii_digit() {
                    j += 1;
                }
                self.emit(NUM, p, j);
                return Some(j);
            }
            if self.lx.space_len(p) > 0 {
                self.emit(SPACE, p, p + 1);
                return Some(p + 1);
            }
            if c == b';' {
                self.emit(SEMI, p, p + 1);
                return Some(p + 1);
            }
            if is_punctuation(c) {
                self.emit(PUNCTUATION, p, p + 1);
                return Some(p + 1);
            }
        }
        if p == n {
            self.emit(T_EOF, p, p);
            return Some(p);
        }
        None
    }
}

pub(super) fn lex(text: &str) -> Vec<Tok> {
    let mut l = Lexer { lx: Lx::new(text), out: Vec::with_capacity(text.len() / 3 + 8), state: S::Initial, stack: Vec::new(), failed_to: [0; 64] };
    let n = l.lx.n;
    let mut p = 0;
    let mut done = false;
    while !done {
        if p >= n {
            done = true;
        }
        match l.step(p) {
            Some(e) => p = e,
            None => {
                if p >= n {
                    break;
                }
                // where jison would throw: one Error token, zero-width before a line break
                let end = if l.lx.b[p] == b'\n' { p } else { p + l.lx.t[p..].chars().next().map_or(1, char::len_utf8) };
                l.out.push(Tok { kind: ERROR, s: p, e: end });
                l.stack.clear();
                l.state = S::Initial;
                p = end;
            }
        }
    }
    let n = l.lx.n;
    l.out.push(Tok { kind: EOF, s: n, e: n });
    l.out
}
