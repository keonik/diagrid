//! The requirement diagram lexer: the start conditions and rules of Mermaid's own
//! (`diagram-requirement`'s `lexer.ts`, checked against the jison lexer of Mermaid 12). Rules are
//! tried in jison's order and the first match wins. It reads bytes of the prepared text (see
//! `prep.rs`, which appends a line break) and writes `(kind, start, end)` tokens; comments and
//! the blanks the lexer skips are not tokens.

use crate::shared::yaml::is_js_space;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum K {
    /// the end of the token stream
    End,
    Newline,
    Error,
    Title,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrOpen,
    AccDescrMultilineValue,
    AccDescrClose,
    DirTb,
    DirBt,
    DirRl,
    DirLr,
    NewlineAfterBlank,
    Eof,
    Rd,
    StructStart,
    StructStop,
    StyleSeparator,
    ColonSep,
    Id,
    Text,
    Risk,
    VerifyMethod,
    Requirement,
    FunctionalRequirement,
    InterfaceRequirement,
    PerformanceRequirement,
    PhysicalRequirement,
    DesignConstraint,
    LowRisk,
    MedRisk,
    HighRisk,
    VerifyAnalysis,
    VerifyDemonstration,
    VerifyInspection,
    VerifyTest,
    Element,
    Contains,
    Copies,
    Derives,
    Satisfies,
    Verifies,
    Refines,
    Traces,
    Type,
    DocRef,
    Style,
    ClassDef,
    Class,
    EndArrowL,
    EndArrowR,
    Line,
    Quote,
    QString,
    UnqString,
    Alpha,
    Comma,
    Colon,
    Semicolon,
    Percent,
    Minus,
    Brkt,
    StyleEnd,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: u32,
    pub e: u32,
}

/// the keyword rules in jison's order (lower case; `\b` after each)
const KEYWORDS: &[(&str, K)] = &[
    ("requirementdiagram", K::Rd),
    ("id", K::Id),
    ("text", K::Text),
    ("risk", K::Risk),
    ("verifymethod", K::VerifyMethod),
    ("requirement", K::Requirement),
    ("functionalrequirement", K::FunctionalRequirement),
    ("interfacerequirement", K::InterfaceRequirement),
    ("performancerequirement", K::PerformanceRequirement),
    ("physicalrequirement", K::PhysicalRequirement),
    ("designconstraint", K::DesignConstraint),
    ("low", K::LowRisk),
    ("medium", K::MedRisk),
    ("high", K::HighRisk),
    ("analysis", K::VerifyAnalysis),
    ("demonstration", K::VerifyDemonstration),
    ("inspection", K::VerifyInspection),
    ("test", K::VerifyTest),
    ("element", K::Element),
    ("contains", K::Contains),
    ("copies", K::Copies),
    ("derives", K::Derives),
    ("satisfies", K::Satisfies),
    ("verifies", K::Verifies),
    ("refines", K::Refines),
    ("traces", K::Traces),
    ("type", K::Type),
    ("docref", K::DocRef),
    ("style", K::Style),
    ("classdef", K::ClassDef),
    ("class", K::Class),
];

const S_INITIAL: u8 = 0;
const S_STRING: u8 = 1;
const S_STYLE: u8 = 2;
const S_ACC_TITLE: u8 = 3;
const S_ACC_DESCR: u8 = 4;
const S_ACC_MULTI: u8 = 5;

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

struct Lexer<'a> {
    text: &'a str,
    b: &'a [u8],
    /// the text without the appended line break
    len: usize,
    /// the text with it
    n: usize,
    p: usize,
    state: u8,
    stack: Vec<u8>,
    clean: bool,
    next_quote: isize,
    next_brace: isize,
    out: Vec<Tok>,
}

pub(crate) fn lex(text: &str) -> Vec<Tok> {
    let mut l = Lexer { text, b: text.as_bytes(), len: text.len() - 1, n: text.len(), p: 0, state: S_INITIAL, stack: Vec::new(), clean: true, next_quote: -2, next_brace: -2, out: Vec::with_capacity(text.len() / 4 + 8) };
    l.run();
    l.out
}

impl<'a> Lexer<'a> {
    fn run(&mut self) {
        // leading blanks (the prepared text has none, but a text of blanks only ends here)
        while self.p < self.len && self.space_at(self.p) > 0 {
            self.p += self.space_at(self.p);
        }
        while self.p < self.n {
            let c = self.b[self.p];
            self.step(c);
        }
        let end = self.len;
        let k = match self.state {
            S_INITIAL => Some(K::Eof),
            S_STRING => Some(K::QString),
            S_ACC_TITLE => Some(K::AccTitleValue),
            S_ACC_DESCR => Some(K::AccDescrValue),
            S_ACC_MULTI => Some(K::AccDescrMultilineValue),
            _ => None,
        };
        if let Some(k) = k {
            self.out.push(Tok { k, s: end as u32, e: end as u32 });
        }
        self.out.push(Tok { k: K::End, s: end as u32, e: end as u32 });
    }

    /// the byte length of the JS whitespace character at `i`, or 0
    fn space_at(&self, i: usize) -> usize {
        match self.b.get(i) {
            None => 0,
            Some(&c) if c < 0x80 => usize::from(matches!(c, b' ' | 9..=13)),
            Some(_) => match self.text[i..].chars().next() {
                Some(ch) if is_js_space(ch) => ch.len_utf8(),
                _ => 0,
            },
        }
    }

    fn spaces(&self, mut q: usize) -> usize {
        loop {
            let w = self.space_at(q);
            if w == 0 {
                return q;
            }
            q += w;
        }
    }

    fn push(&mut self, k: K, s: usize, e: usize) {
        let (s, e) = (s.min(self.len), e.min(self.len).max(s.min(self.len)));
        self.out.push(Tok { k, s: s as u32, e: e as u32 });
    }

    /// write a token and move on to `consumed`, keeping `clean` up to date
    fn emit(&mut self, k: K, s: usize, e: usize, consumed: usize) {
        self.push(k, s, e);
        self.advance(consumed);
    }

    fn advance(&mut self, to: usize) {
        for ch in self.text[self.p..to].chars().rev() {
            if ch == '\n' {
                self.clean = true;
                break;
            }
            if !is_js_space(ch) {
                self.clean = false;
                break;
            }
        }
        self.p = to;
    }

    fn line_end(&self, q: usize) -> usize {
        self.b[q..].iter().position(|&c| c == b'\n').map_or(self.n, |p| q + p)
    }

    fn quote(&mut self, q: usize) -> usize {
        let mut e = self.next_quote;
        if e == -2 || (e != -1 && (e as usize) < q) {
            e = self.b[q..].iter().position(|&c| c == b'"').map_or(-1, |p| (q + p) as isize);
            self.next_quote = e;
        }
        if e == -1 { self.n } else { e as usize }
    }

    fn brace(&mut self, q: usize) -> usize {
        let mut e = self.next_brace;
        if e == -2 || (e != -1 && (e as usize) < q) {
            e = self.b[q..].iter().position(|&c| c == b'}').map_or(-1, |p| (q + p) as isize);
            self.next_brace = e;
        }
        if e == -1 { self.n } else { e as usize }
    }

    fn literal(&self, word: &str, q: usize) -> bool {
        let w = word.as_bytes();
        q + w.len() <= self.n && self.b[q..q + w.len()].iter().zip(w).all(|(a, b)| a.to_ascii_lowercase() == *b)
    }

    fn pop_state(&mut self) {
        self.state = self.stack.pop().unwrap_or(0);
    }

    fn push_state(&mut self, s: u8) {
        self.stack.push(self.state);
        self.state = s;
    }

    fn step(&mut self, c: u8) {
        let p = self.p;
        match self.state {
            S_INITIAL => self.initial(c),
            S_STRING => {
                if c == b'"' {
                    self.pop_state();
                    self.emit(K::Quote, p, p + 1, p + 1);
                } else {
                    let q = self.quote(p);
                    self.emit(K::QString, p, q, q);
                }
            }
            S_STYLE => self.style(c),
            S_ACC_TITLE | S_ACC_DESCR => {
                let k = if self.state == S_ACC_TITLE { K::AccTitleValue } else { K::AccDescrValue };
                self.pop_state();
                let e = self.line_end(p);
                self.emit(k, p, e, e);
            }
            _ => {
                if c == b'}' {
                    self.pop_state();
                    self.emit(K::AccDescrClose, p, p + 1, p + 1);
                } else {
                    let q = self.brace(p);
                    self.emit(K::AccDescrMultilineValue, p, q, q);
                }
            }
        }
    }

    fn newlines(&self, q: usize) -> usize {
        let mut e = q + 1;
        while self.b.get(e) == Some(&b'\n') {
            e += 1;
        }
        e
    }

    fn initial(&mut self, c: u8) {
        let p = self.p;
        let lc = c.to_ascii_lowercase();
        if lc == b't' && self.title() {
            return;
        }
        if lc == b'a' && self.acc() {
            return;
        }
        if self.clean && lc == b'd' && self.direction() {
            return;
        }
        if c == b'\n' {
            let e = self.newlines(p);
            self.emit(K::Newline, p, e, e);
            return;
        }
        if self.space_at(p) > 0 {
            self.blank_run();
            return;
        }
        if c == b'#' || c == b'%' {
            let e = self.line_end(p);
            self.advance(e);
            return;
        }
        if self.keyword(lc) || self.punctuation(c) {
            return;
        }
        if is_word(c) {
            let b = self.b;
            let mut e = p + 1;
            while e < self.n && !matches!(b[e], b':' | b',' | b'\r' | b'\n' | b'{' | b'<' | b'>' | b'-' | b'=') {
                e += 1;
            }
            let t = p + 1 + self.text[p + 1..e].trim_end_matches(is_js_space).len();
            self.emit(K::UnqString, p, t, e);
            return;
        }
        let w = self.text[p..].chars().next().map_or(1, |ch| ch.len_utf8());
        self.emit(K::Error, p, p + w, p + w);
    }

    fn punctuation(&mut self, c: u8) -> bool {
        let p = self.p;
        let b = self.b;
        match c {
            b'{' => self.emit(K::StructStart, p, p + 1, p + 1),
            b'}' => self.emit(K::StructStop, p, p + 1, p + 1),
            b':' => {
                if b.get(p + 1) == Some(&b':') && b.get(p + 2) == Some(&b':') {
                    self.emit(K::StyleSeparator, p, p + 3, p + 3)
                } else {
                    self.emit(K::ColonSep, p, p + 1, p + 1)
                }
            }
            b'<' => {
                if b.get(p + 1) == Some(&b'-') {
                    self.emit(K::EndArrowL, p, p + 2, p + 2);
                } else {
                    return false;
                }
            }
            b'-' => {
                if b.get(p + 1) == Some(&b'>') {
                    self.emit(K::EndArrowR, p, p + 2, p + 2)
                } else {
                    self.emit(K::Line, p, p + 1, p + 1)
                }
            }
            b'"' => {
                self.push_state(S_STRING);
                self.emit(K::Quote, p, p + 1, p + 1)
            }
            b',' => self.emit(K::Comma, p, p + 1, p + 1),
            _ => return false,
        }
        true
    }

    fn blank_run(&mut self) {
        let p = self.p;
        if self.clean {
            let e = self.spaces(p);
            self.advance(e);
            return;
        }
        let mut e = p + self.space_at(p);
        while e < self.n && self.space_at(e) > 0 && self.b[e] != b'\n' {
            e += self.space_at(e);
        }
        self.advance(e);
        if self.b.get(e) == Some(&b'\n') {
            let q = self.newlines(e);
            self.emit(K::NewlineAfterBlank, e, q, q);
        }
    }

    fn title(&mut self) -> bool {
        let p = self.p;
        if !self.literal("title", p) || self.space_at(p + 5) == 0 {
            return false;
        }
        // `title\s` takes one blank of any kind
        let mut e = p + 5 + self.space_at(p + 5);
        let from = e;
        while e < self.n && !matches!(self.b[e], b'#' | b'\n' | b';') {
            e += 1;
        }
        if e == from {
            return false;
        }
        self.emit(K::Title, p, e, e);
        true
    }

    fn acc(&mut self) -> bool {
        let p = self.p;
        let title = self.literal("acctitle", p);
        if !title && !self.literal("accdescr", p) {
            return false;
        }
        let j = self.spaces(p + 8);
        match self.b.get(j) {
            Some(b':') => {
                self.push_state(if title { S_ACC_TITLE } else { S_ACC_DESCR });
                let e = self.spaces(j + 1);
                self.emit(if title { K::AccTitle } else { K::AccDescr }, p, e, e);
                true
            }
            Some(b'{') if !title => {
                self.push_state(S_ACC_MULTI);
                let e = self.spaces(j + 1);
                self.emit(K::AccDescrOpen, p, e, e);
                true
            }
            _ => false,
        }
    }

    fn direction(&mut self) -> bool {
        let p = self.p;
        if !self.literal("direction", p) {
            return false;
        }
        let mut w = p + 9;
        // blanks within a line
        while self.space_at(w) > 0 && self.b[w] != b'\n' {
            w += self.space_at(w);
        }
        if w == p + 9 || self.b.get(w + 2).is_some_and(|&x| is_word(x)) {
            return false;
        }
        let pair = [self.b.get(w).map_or(0, |x| x.to_ascii_lowercase()), self.b.get(w + 1).map_or(0, |x| x.to_ascii_lowercase())];
        let k = match &pair {
            b"tb" => K::DirTb,
            b"bt" => K::DirBt,
            b"rl" => K::DirRl,
            b"lr" => K::DirLr,
            _ => return false,
        };
        self.emit(k, p, w + 2, w + 2);
        true
    }

    fn keyword(&mut self, lc: u8) -> bool {
        if !lc.is_ascii_lowercase() {
            return false;
        }
        let p = self.p;
        for (word, k) in KEYWORDS {
            if word.as_bytes()[0] != lc || !self.literal(word, p) || self.b.get(p + word.len()).is_some_and(|&x| is_word(x)) {
                continue;
            }
            if matches!(k, K::Style | K::ClassDef | K::Class) {
                self.push_state(S_STYLE);
            }
            self.emit(*k, p, p + word.len(), p + word.len());
            return true;
        }
        false
    }

    fn style(&mut self, c: u8) {
        let p = self.p;
        if is_word(c) {
            let mut e = p + 1;
            while self.b.get(e).is_some_and(|&x| is_word(x)) {
                e += 1;
            }
            self.emit(K::Alpha, p, e, e);
            return;
        }
        match c {
            b':' => self.emit(K::Colon, p, p + 1, p + 1),
            b';' => self.emit(K::Semicolon, p, p + 1, p + 1),
            b'%' => self.emit(K::Percent, p, p + 1, p + 1),
            b'-' => self.emit(K::Minus, p, p + 1, p + 1),
            b'#' => self.emit(K::Brkt, p, p + 1, p + 1),
            b' ' => {
                let mut e = p + 1;
                while self.b.get(e) == Some(&b' ') {
                    e += 1;
                }
                self.advance(e);
            }
            b'"' => {
                self.push_state(S_STRING);
                self.emit(K::Quote, p, p + 1, p + 1)
            }
            b'\n' => {
                self.pop_state();
                self.emit(K::StyleEnd, p, p + 1, p + 1)
            }
            b',' => self.emit(K::Comma, p, p + 1, p + 1),
            _ => {
                let w = self.text[p..].chars().next().map_or(1, |ch| ch.len_utf8());
                self.emit(K::Error, p, p + w, p + w)
            }
        }
    }
}
