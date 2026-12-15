//! The sequence diagram lexer: the start conditions and rule order of Mermaid's own
//! (`diagram-sequence`'s `lexer.ts`, checked token by token against the jison lexer of Mermaid
//! 12). The first rule that matches wins (not the longest), keywords ignore ASCII case, and
//! `\n` in a rule is LF only while `\s` and `trim()` take every JavaScript space. It reads the
//! prepared text (see `prep.rs`: CRLF read as LF, comments and directives removed, entities
//! turned into placeholders, a line break appended) and writes `(kind, start, end)` tokens in
//! bytes of that text. Comments are not tokens. Every scan is linear in what it consumes.

use crate::shared::prep::spaces;
use crate::shared::yaml::is_js_space;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum K {
    /// the end of the token stream
    Stop,
    /// a character no rule takes: jison threw here
    Error,
    Newline,
    Sd,
    Num,
    ConfigStart,
    ConfigContent,
    ConfigEnd,
    Actor,
    Invalid,
    Box,
    Participant,
    ParticipantActor,
    Create,
    Destroy,
    As,
    Loop,
    Rect,
    Opt,
    Alt,
    Else,
    Par,
    ParOver,
    And,
    Critical,
    Option,
    Break,
    RestOfLine,
    End,
    LeftOf,
    RightOf,
    Links,
    Link,
    Properties,
    Details,
    Over,
    Note,
    Activate,
    Deactivate,
    Title,
    LegacyTitle,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrMultilineValue,
    Autonumber,
    Off,
    Comma,
    Semi,
    // arrows
    SolidArrow,
    BidirectionalSolidArrow,
    DottedArrow,
    BidirectionalDottedArrow,
    SolidOpenArrow,
    DottedOpenArrow,
    SolidCross,
    DottedCross,
    SolidPoint,
    DottedPoint,
    SolidArrowTopDotted,
    SolidArrowBottomDotted,
    StickArrowTopDotted,
    StickArrowBottomDotted,
    SolidArrowTopReverseDotted,
    SolidArrowBottomReverseDotted,
    StickArrowTopReverseDotted,
    StickArrowBottomReverseDotted,
    SolidArrowTop,
    SolidArrowBottom,
    StickArrowTop,
    StickArrowBottom,
    SolidArrowTopReverse,
    SolidArrowBottomReverse,
    StickArrowTopReverse,
    StickArrowBottomReverse,
    Txt,
    Plus,
    Minus,
    Parens,
    /// the empty match after an id that `\s+as\s` sent to the alias state when no `as` followed
    AliasEnd,
    /// jison's `<<EOF>>` newline
    Eof,
}

impl K {
    pub fn is_arrow(self) -> bool {
        (self as u8) >= (K::SolidArrow as u8) && (self as u8) <= (K::StickArrowBottomReverse as u8)
    }
    /// jison's `NEWLINE`: a line break, `;`, the alias state's empty match, the end of the text
    pub fn is_line_end(self) -> bool {
        matches!(self, K::Newline | K::Semi | K::AliasEnd | K::Eof)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: u32,
    pub e: u32,
}

const INITIAL: u8 = 0;
const ID: u8 = 1;
const ALIAS: u8 = 2;
const LINE: u8 = 3;
const CONFIG: u8 = 4;
const ACC_TITLE: u8 = 5;
const ACC_DESCR: u8 = 6;
const ACC_MULTI: u8 = 7;
const ARROW_END: u8 = 8;

/// the INITIAL keyword literals in rule order: (word, kind, state to begin, menu boundary)
const KEYWORDS: &[(&str, K, u8, bool)] = &[
    ("box", K::Box, LINE, false),
    ("participant", K::Participant, ID, false),
    ("actor", K::ParticipantActor, ID, false),
    ("create", K::Create, 255, false),
    ("destroy", K::Destroy, ID, false),
    ("loop", K::Loop, LINE, false),
    ("rect", K::Rect, LINE, false),
    ("opt", K::Opt, LINE, false),
    ("alt", K::Alt, LINE, false),
    ("else", K::Else, LINE, false),
    ("par", K::Par, LINE, false),
    ("par_over", K::ParOver, LINE, false),
    ("and", K::And, LINE, false),
    ("critical", K::Critical, LINE, false),
    ("option", K::Option, LINE, false),
    ("break", K::Break, LINE, false),
    ("end", K::End, 255, false),
    ("left of", K::LeftOf, 255, false),
    ("right of", K::RightOf, 255, false),
    ("links", K::Links, 255, true),
    ("link", K::Link, 255, true),
    ("properties", K::Properties, 255, true),
    ("details", K::Details, 255, true),
    ("over", K::Over, 255, false),
    ("note", K::Note, 255, false),
    ("activate", K::Activate, ID, false),
    ("deactivate", K::Deactivate, ID, false),
];

const LATE_KEYWORDS: &[(&str, K, u8, bool)] = &[("sequencediagram", K::Sd, 255, false), ("autonumber", K::Autonumber, 255, false), ("off", K::Off, 255, false)];

/// the arrow literals in rule order; `x` matches either case
const ARROWS: &[(&str, K)] = &[
    ("->>", K::SolidArrow),
    ("<<->>", K::BidirectionalSolidArrow),
    ("-->>", K::DottedArrow),
    ("<<-->>", K::BidirectionalDottedArrow),
    ("->", K::SolidOpenArrow),
    ("-->", K::DottedOpenArrow),
    ("-x", K::SolidCross),
    ("--x", K::DottedCross),
    ("-)", K::SolidPoint),
    ("--)", K::DottedPoint),
    ("--|\\", K::SolidArrowTopDotted),
    ("--|/", K::SolidArrowBottomDotted),
    ("--\\\\", K::StickArrowTopDotted),
    ("--//", K::StickArrowBottomDotted),
    ("/|--", K::SolidArrowTopReverseDotted),
    ("\\|--", K::SolidArrowBottomReverseDotted),
    ("//--", K::StickArrowTopReverseDotted),
    ("\\\\--", K::StickArrowBottomReverseDotted),
    ("-|\\", K::SolidArrowTop),
    ("-|/", K::SolidArrowBottom),
    ("-\\\\", K::StickArrowTop),
    ("-//", K::StickArrowBottom),
    ("/|-", K::SolidArrowTopReverse),
    ("\\|-", K::SolidArrowBottomReverse),
    ("//-", K::StickArrowTopReverse),
    ("\\\\-", K::StickArrowBottomReverse),
];

fn is_word(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// not in the generic ACTOR rule's first class `[^/\\+()<\->:\n,;]`
fn is_actor_stop(c: u8) -> bool {
    matches!(c, b'/' | b'\\' | b'(' | b')') || is_actor_tail_stop(c)
}

/// not in the generic ACTOR rule's repeated class `[^+<\->:\n,;]`
fn is_actor_tail_stop(c: u8) -> bool {
    matches!(c, b'+' | b'<' | b'-' | b'>' | b':' | b'\n' | b',' | b';')
}

/// not in the ID state's class `[^<>:\n,;@]`
fn is_id_stop(c: u8) -> bool {
    matches!(c, b'<' | b'>' | b':' | b'\n' | b',' | b';' | b'@')
}

fn is_line_stop(c: u8) -> bool {
    matches!(c, b'#' | b'\n' | b';')
}

/// not in the menu keywords' lookahead class `[^/\\+()<>:\n,;\s-]`; `i` is the position
fn is_menu_stop(t: &str, i: usize) -> bool {
    let Some(c) = t.get(i..).and_then(|r| r.chars().next()) else { return true };
    is_js_space(c) || matches!(c, '/' | '\\' | '+' | '(' | ')' | '<' | '>' | ':' | ',' | ';' | '-')
}

pub(crate) struct Lexer<'a> {
    s: &'a str,
    t: &'a [u8],
    n: usize,
    p: usize,
    state: u8,
    stack: Vec<u8>,
    pub toks: Vec<Tok>,
}

pub(crate) fn lex(text: &str) -> Vec<Tok> {
    let mut lx = Lexer { s: text, t: text.as_bytes(), n: text.len(), p: 0, state: INITIAL, stack: Vec::new(), toks: Vec::with_capacity(text.len() / 4 + 8) };
    // v12 trimmed leading blanks before lexing
    lx.p = spaces(text, 0);
    while lx.p < lx.n {
        lx.step();
    }
    let len = lx.n - 1;
    let kind = match lx.state {
        INITIAL => Some(K::Eof),
        ALIAS => Some(K::AliasEnd),
        LINE => Some(K::RestOfLine),
        ACC_TITLE => Some(K::AccTitleValue),
        ACC_DESCR => Some(K::AccDescrValue),
        ACC_MULTI => Some(K::AccDescrMultilineValue),
        _ => None,
    };
    if let Some(k) = kind {
        lx.toks.push(Tok { k, s: len as u32, e: len as u32 });
    }
    lx.toks
}

impl<'a> Lexer<'a> {
    #[inline]
    fn at(&self, i: usize) -> u8 {
        self.t.get(i).copied().unwrap_or(0)
    }

    fn emit(&mut self, k: K, s: usize, e: usize) -> bool {
        self.emit_to(k, s, e, e)
    }

    fn emit_to(&mut self, k: K, s: usize, e: usize, next: usize) -> bool {
        // the appended line break is not text
        let len = self.n - 1;
        let a = s.min(len);
        let b = e.min(len).max(a);
        self.toks.push(Tok { k, s: a as u32, e: b as u32 });
        self.p = next;
        true
    }

    /// `text[s, e)` trimmed (jison's `yytext.trim()`), then on past it
    fn trimmed(&mut self, k: K, s: usize, e: usize) -> bool {
        let mut a = s;
        let mut b = e;
        while a < b {
            let c = self.s[a..].chars().next().unwrap();
            if is_js_space(c) {
                a += c.len_utf8();
            } else {
                break;
            }
        }
        while b > a {
            let c = self.s[..b].chars().next_back().unwrap();
            if is_js_space(c) {
                b -= c.len_utf8();
            } else {
                break;
            }
        }
        self.emit_to(k, a, b, e)
    }

    fn push_state(&mut self, s: u8) {
        self.stack.push(self.state);
        self.state = s;
    }

    fn pop_state(&mut self) {
        self.state = self.stack.pop().unwrap_or(0);
    }

    fn line_end(&self, q: usize) -> usize {
        self.t[q.min(self.n)..].iter().position(|&b| b == b'\n').map_or(self.n, |x| q + x)
    }

    fn line_run(&self, q: usize) -> usize {
        let mut j = q;
        while j < self.n && !is_line_stop(self.t[j]) {
            j += 1;
        }
        j
    }

    fn literal(&self, word: &str, q: usize) -> bool {
        let w = word.as_bytes();
        if q + w.len() > self.n {
            return false;
        }
        self.t[q..q + w.len()].iter().zip(w).all(|(a, b)| a.to_ascii_lowercase() == *b)
    }

    /// `as` followed by `\s`, at `q`
    fn as_at(&self, q: usize) -> bool {
        self.literal("as", q) && self.is_space_at(q + 2)
    }

    fn is_space_at(&self, i: usize) -> bool {
        self.s.get(i..).and_then(|r| r.chars().next()).is_some_and(is_js_space)
    }

    fn is_line_blank_at(&self, i: usize) -> bool {
        self.at(i) != b'\n' && self.is_space_at(i)
    }

    /// the end of the run of `(?!\n)\s` from `q`
    fn blanks(&self, mut q: usize) -> usize {
        while q < self.n && self.is_line_blank_at(q) {
            q += self.s[q..].chars().next().map_or(1, |c| c.len_utf8());
        }
        q
    }

    fn step(&mut self) {
        let ok = match self.state {
            INITIAL => self.initial(),
            ID => self.id(),
            ALIAS => self.alias(),
            LINE => self.line(),
            CONFIG => self.config(),
            ACC_TITLE | ACC_DESCR => self.acc_value(),
            ARROW_END => self.arrow_end(),
            _ => self.acc_multi(),
        };
        if !ok {
            // no rule matches (jison throws): an Error token, then the initial state again
            let c = self.at(self.p);
            let e = if c == b'\n' { self.p } else { self.p + self.s[self.p..].chars().next().map_or(1, |c| c.len_utf8()) };
            let p = self.p;
            self.emit_to(K::Error, p, e, p);
            self.stack.clear();
            self.state = INITIAL;
        }
    }

    fn initial(&mut self) -> bool {
        let p = self.p;
        let c = self.at(p);
        // [\n]+ and \s+
        if c == b'\n' {
            let mut e = p + 1;
            while self.at(e) == b'\n' {
                e += 1;
            }
            return self.emit(K::Newline, p, e);
        }
        if self.is_space_at(p) {
            self.p = spaces(self.s, p);
            return true;
        }
        // comments: `#[^\n]*`, `%(?!\{)[^\n]*`, `[^\}]%%[^\n]*`
        let clen = self.s[p..].chars().next().map_or(1, |c| c.len_utf8());
        if c == b'#' || (c == b'%' && self.at(p + 1) != b'{') || (c != b'}' && self.at(p + clen) == b'%' && self.at(p + clen + 1) == b'%') {
            self.p = self.line_end(p);
            return true;
        }
        if self.num(c) {
            return true;
        }
        if self.keyword(KEYWORDS) {
            return true;
        }
        if self.titles(c) {
            return true;
        }
        if self.acc(c) {
            return true;
        }
        if self.keyword(LATE_KEYWORDS) {
            return true;
        }
        if c == b',' {
            return self.emit(K::Comma, p, p + 1);
        }
        if c == b';' {
            return self.emit(K::Semi, p, p + 1);
        }
        if self.actor(c) {
            return true;
        }
        if matches!(c, b'-' | b'<' | b'/' | b'\\') && self.arrow() {
            return true;
        }
        if c == b':' {
            let e = self.line_run(p + 1);
            return self.emit(K::Txt, p, e);
        }
        if c == b'+' {
            return self.emit(K::Plus, p, p + 1);
        }
        if c == b'-' {
            return self.emit(K::Minus, p, p + 1);
        }
        if c == b'(' && self.at(p + 1) == b')' {
            return self.emit(K::Parens, p, p + 2);
        }
        // `.`: one character (line terminators were taken by `\s+`)
        let len = self.s[p..].chars().next().map_or(1, |c| c.len_utf8());
        self.emit(K::Invalid, p, p + len)
    }

    /// `([0-9]+(\.[0-9]{1,2})?|\.[0-9]{1,2})(?=[ \n]+)`
    fn num(&mut self, c: u8) -> bool {
        let p = self.p;
        let mut e = p;
        while self.at(e).is_ascii_digit() {
            e += 1;
        }
        if e == p && c != b'.' {
            return false;
        }
        if self.at(e) == b'.' && self.at(e + 1).is_ascii_digit() {
            e += 2;
            if self.at(e).is_ascii_digit() {
                e += 1;
            }
        } else if e == p {
            return false;
        }
        let d = self.at(e);
        if d != b' ' && d != b'\n' {
            return false;
        }
        self.emit(K::Num, p, e)
    }

    fn keyword(&mut self, list: &[(&str, K, u8, bool)]) -> bool {
        let p = self.p;
        let c = self.at(p).to_ascii_lowercase();
        for &(word, kind, begin, menu) in list {
            if word.as_bytes()[0] != c || !self.literal(word, p) {
                continue;
            }
            let e = p + word.len();
            if !menu {
                if is_word(self.at(e)) {
                    continue;
                }
            } else {
                let mut j = e;
                while self.at(j) == b' ' || self.at(j) == b'\t' {
                    j += 1;
                }
                if j == e || is_menu_stop(self.s, j) {
                    continue;
                }
            }
            self.emit(kind, p, e);
            if begin != 255 {
                self.push_state(begin);
            }
            return true;
        }
        false
    }

    /// `title\s[^#\n;]+` and `title:\s[^#\n;]+`
    fn titles(&mut self, c: u8) -> bool {
        if c.to_ascii_lowercase() != b't' || !self.literal("title", self.p) {
            return false;
        }
        let q = self.p + 5;
        let colon = usize::from(self.at(q) == b':');
        if !self.is_space_at(q + colon) {
            return false;
        }
        let after = q + colon + self.s[q + colon..].chars().next().map_or(1, |c| c.len_utf8());
        let e = self.line_run(after);
        if e == after {
            return false;
        }
        let p = self.p;
        self.emit(if colon == 1 { K::LegacyTitle } else { K::Title }, p, e)
    }

    /// `accTitle\s*:\s*`, `accDescr\s*:\s*` and `accDescr\s*\{\s*`
    fn acc(&mut self, c: u8) -> bool {
        let p = self.p;
        if c.to_ascii_lowercase() != b'a' {
            return false;
        }
        let title = self.literal("acctitle", p);
        if !title && !self.literal("accdescr", p) {
            return false;
        }
        let j = spaces(self.s, p + 8);
        let d = self.at(j);
        if d == b':' {
            let e = spaces(self.s, j + 1);
            self.emit(K::AccTitle, p, e); // the token's own text is not read
            if !title {
                self.toks.last_mut().unwrap().k = K::AccDescr;
            }
            self.push_state(if title { ACC_TITLE } else { ACC_DESCR });
            return true;
        }
        if title || d != b'{' {
            return false;
        }
        // `accDescr {` returns no token
        self.p = spaces(self.s, j + 1);
        self.push_state(ACC_MULTI);
        true
    }

    /// The generic ACTOR rule, trimmed: a run of the first class, then repeats of
    /// `(?!arrow prefix)-*` and a run of the second class.
    fn actor(&mut self, c: u8) -> bool {
        let p = self.p;
        if is_actor_stop(c) {
            return false;
        }
        let mut q = p + 1;
        while q < self.n && !is_actor_stop(self.t[q]) {
            q += 1;
        }
        loop {
            if self.arrow_prefix(q) {
                break;
            }
            let mut j = q;
            while self.at(j) == b'-' {
                j += 1;
            }
            if j >= self.n || is_actor_tail_stop(self.t[j]) {
                break;
            }
            while j < self.n && !is_actor_tail_stop(self.t[j]) {
                j += 1;
            }
            q = j;
        }
        self.trimmed(K::Actor, p, q)
    }

    /// the ACTOR rule's negative lookahead: `-x`, `--x`, `-)`, `--)`, `-|\`, `-\`, `-/`, `-//`,
    /// `-|/`, `/|-`, `\|-`, `//-`, `\\-`, `--|\`, `--` or `()` at `q`
    fn arrow_prefix(&self, q: usize) -> bool {
        let c = self.at(q);
        let d = self.at(q + 1);
        if c == b'-' {
            if d.to_ascii_lowercase() == b'x' || d == b')' || d == b'\\' || d == b'/' || d == b'-' {
                return true;
            }
            let e = self.at(q + 2);
            return d == b'|' && (e == b'\\' || e == b'/');
        }
        if c == b'/' || c == b'\\' {
            return (d == b'|' || d == c) && self.at(q + 2) == b'-';
        }
        c == b'(' && d == b')'
    }

    fn arrow(&mut self) -> bool {
        let p = self.p;
        for &(word, kind) in ARROWS {
            if !self.literal(word, p) {
                continue;
            }
            self.emit(kind, p, p + word.len());
            self.push_state(ARROW_END);
            return true;
        }
        false
    }

    /// right after an arrow: a `-` or `+` is the activation shortcut, never another arrow
    fn arrow_end(&mut self) -> bool {
        let p = self.p;
        if self.is_line_blank_at(p) {
            // `(?!\n)\s+`: the run may go on over line breaks
            self.p = spaces(self.s, p);
            return true;
        }
        self.pop_state();
        match self.at(p) {
            b'-' => self.emit(K::Minus, p, p + 1),
            b'+' => self.emit(K::Plus, p, p + 1),
            _ => true,
        }
    }

    fn id(&mut self) -> bool {
        let p = self.p;
        let c = self.at(p);
        if self.is_line_blank_at(p) {
            self.p = self.blanks(p);
            return true;
        }
        if c == b'#' {
            self.p = self.line_end(p);
            return true;
        }
        if c == b'@' && self.at(p + 1) == b'{' {
            self.emit(K::ConfigStart, p, p + 2);
            self.push_state(CONFIG);
            return true;
        }
        // `[^<>:\n,;@\s]+` followed by `\s*@\{` (stays in ID) or `\s+as\s` (to ALIAS)
        let mut e = p;
        while e < self.n && !is_id_stop(self.t[e]) && !self.is_space_at(e) {
            e += self.s[e..].chars().next().map_or(1, |c| c.len_utf8());
        }
        if e > p {
            let j = spaces(self.s, e);
            if self.at(j) == b'@' && self.at(j + 1) == b'{' {
                return self.emit(K::Actor, p, e);
            }
            if j > e && self.as_at(j) {
                self.emit(K::Actor, p, e);
                self.push_state(ALIAS);
                return true;
            }
        }
        self.id_run(c, e)
    }

    /// the ID rules after the lookahead ones: `[^<>:\n,;@]+(?=\s*[\n;#]|$)` (the whole run when a
    /// line end or `;` follows it, else the run up to its last `#`), then
    /// `[^<>:\n,;@]*<[^\n]*` and `[^\n]+` (trimmed), both INVALID
    fn id_run(&mut self, c: u8, from: usize) -> bool {
        let p = self.p;
        let mut e = from;
        while e < self.n && !is_id_stop(self.t[e]) {
            e += 1;
        }
        let d = self.at(e);
        if e > p {
            let mut end: isize = if d == b'\n' || d == b';' || e >= self.n { e as isize } else { -1 };
            let mut h = e as isize - 1;
            while end == -1 && h > p as isize {
                if self.t[h as usize] == b'#' {
                    end = h;
                }
                h -= 1;
            }
            if end != -1 {
                self.trimmed(K::Actor, p, end as usize);
                self.pop_state();
                return true;
            }
        }
        if d == b'<' {
            let le = self.line_end(e);
            self.emit(K::Invalid, p, le);
            self.pop_state();
            return true;
        }
        if c == b'\n' {
            return false;
        }
        let le = self.line_end(p);
        self.trimmed(K::Invalid, p, le);
        self.pop_state();
        true
    }

    fn alias(&mut self) -> bool {
        let p = self.p;
        if self.is_line_blank_at(p) {
            self.p = self.blanks(p);
            return true;
        }
        if self.at(p) == b'#' {
            self.p = self.line_end(p);
            return true;
        }
        self.pop_state();
        self.pop_state();
        if self.literal("as", p) && !is_word(self.at(p + 2)) {
            self.emit(K::As, p, p + 2);
            self.push_state(LINE);
            return true;
        }
        self.emit(K::AliasEnd, p, p)
    }

    fn line(&mut self) -> bool {
        let p = self.p;
        if self.is_line_blank_at(p) {
            self.p = self.blanks(p);
            return true;
        }
        if self.at(p) == b'#' {
            self.p = self.line_end(p);
            return true;
        }
        self.pop_state();
        let e = self.line_run(p);
        self.emit(K::RestOfLine, p, e)
    }

    fn config(&mut self) -> bool {
        let p = self.p;
        if self.at(p) != b'}' {
            let e = self.t[p..].iter().position(|&b| b == b'}').map_or(self.n, |x| p + x);
            return self.emit(K::ConfigContent, p, e);
        }
        self.emit(K::ConfigEnd, p, p + 1);
        self.pop_state();
        // `\}(?=\s+as\s)`: on to ALIAS; else out of ID too
        let j = spaces(self.s, p + 1);
        if j > p + 1 && self.as_at(j) {
            self.push_state(ALIAS);
        } else {
            self.pop_state();
        }
        true
    }

    /// `[^\n]*` (the acc title and the one-line acc description)
    fn acc_value(&mut self) -> bool {
        let kind = if self.state == ACC_TITLE { K::AccTitleValue } else { K::AccDescrValue };
        self.pop_state();
        let p = self.p;
        let e = self.line_end(p);
        self.emit(kind, p, e)
    }

    fn acc_multi(&mut self) -> bool {
        let p = self.p;
        if self.at(p) == b'}' {
            self.pop_state();
            // returns no token
            self.p = p + 1;
            return true;
        }
        let e = self.t[p..].iter().position(|&b| b == b'}').map_or(self.n, |x| p + x);
        self.emit(K::AccDescrMultilineValue, p, e)
    }
}
