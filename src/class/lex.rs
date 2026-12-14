//! The class diagram lexer: the start conditions and rules of Mermaid's own (`diagram-class`'s
//! `rules.ts`, checked token by token against the jison lexer of Mermaid 12). Rules are tried in
//! jison's order and the first match wins (not the longest). It reads bytes of the prepared
//! text (see `prep.rs`) and writes `(kind, start, end)` tokens; no token owns a string. Every
//! scan is linear in the text it consumes: the `.*direction…` rules cache what they learn.

use std::sync::OnceLock;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum K {
    None,
    Newline,
    DirTb,
    DirBt,
    DirRl,
    DirLr,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrMultilineValue,
    ClassDiagram,
    EdgeState,
    CallbackName,
    CallbackArgs,
    Str,
    Style,
    ClassDef,
    Namespace,
    StructStart,
    StructStop,
    EofInStruct,
    Class,
    OpenInStruct,
    Member,
    CssClass,
    Callback,
    Link,
    Click,
    NoteFor,
    Note,
    AnnotationStart,
    AnnotationEnd,
    Href,
    GenericType,
    BquoteStr,
    LinkTarget,
    Extension,
    Dependency,
    Composition,
    Aggregation,
    Lollipop,
    Line,
    DottedLine,
    Label,
    StyleSeparator,
    Minus,
    Dot,
    Plus,
    Colon,
    Comma,
    Brkt,
    Pct,
    Equals,
    Alpha,
    Sqs,
    Sqe,
    Punctuation,
    Num,
    UnicodeText,
    Space,
    Eof,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: u32,
    pub e: u32,
}

const INITIAL: u8 = 0;
const STRING: u8 = 1;
const BQSTRING: u8 = 2;
const GENERIC: u8 = 3;
const CALLBACK_NAME: u8 = 4;
const CALLBACK_ARGS: u8 = 5;
const ACC_TITLE: u8 = 6;
const ACC_DESCR: u8 = 7;
const ACC_DESCR_MULTI: u8 = 8;
const CLASS: u8 = 9;
const CLASS_BODY: u8 = 10;
const NAMESPACE: u8 = 11;
const NAMESPACE_BODY: u8 = 12;

#[derive(Clone, Copy, PartialEq, Eq)]
enum A {
    None,
    Begin,
    Pop,
    Pop2,
    PopLess,
    PopBegin,
}

/// (token kind, action, state to begin) of jison rules 0 to 98
const fn rule_info(id: u8) -> (K, A, u8) {
    use A::*;
    match id {
        0 => (K::DirTb, None, 0),
        1 => (K::DirBt, None, 0),
        2 => (K::DirRl, None, 0),
        3 => (K::DirLr, None, 0),
        4 | 5 => (K::None, None, 0),
        6 => (K::AccTitle, Begin, ACC_TITLE),
        7 => (K::AccTitleValue, Pop, 0),
        8 => (K::AccDescr, Begin, ACC_DESCR),
        9 => (K::AccDescrValue, Pop, 0),
        10 => (K::None, Begin, ACC_DESCR_MULTI),
        11 => (K::None, Pop, 0),
        12 => (K::AccDescrMultilineValue, None, 0),
        13 => (K::Newline, None, 0),
        14 => (K::None, None, 0),
        15 | 16 => (K::ClassDiagram, None, 0),
        17 => (K::EdgeState, None, 0),
        18 => (K::None, Begin, CALLBACK_NAME),
        19 => (K::None, Pop, 0),
        20 => (K::None, PopBegin, CALLBACK_ARGS),
        21 => (K::CallbackName, None, 0),
        22 => (K::None, Pop, 0),
        23 => (K::CallbackArgs, None, 0),
        24 => (K::None, Pop, 0),
        25 => (K::Str, None, 0),
        26 => (K::None, Begin, STRING),
        27 => (K::Style, None, 0),
        28 => (K::ClassDef, None, 0),
        29 => (K::Namespace, Begin, NAMESPACE),
        30 => (K::Newline, Pop, 0),
        31 => (K::None, None, 0),
        32 => (K::StructStart, Begin, NAMESPACE_BODY),
        33 => (K::None, PopLess, 0),
        34 => (K::StructStop, Pop, 0),
        35 => (K::EofInStruct, None, 0),
        36 => (K::Newline, None, 0),
        37 => (K::None, None, 0),
        38 => (K::EdgeState, None, 0),
        39 => (K::Class, Begin, CLASS),
        40 => (K::Newline, Pop, 0),
        41 => (K::None, None, 0),
        42 => (K::StructStop, Pop2, 0),
        43 => (K::StructStart, Begin, CLASS_BODY),
        44 => (K::StructStop, Pop, 0),
        45 => (K::EofInStruct, None, 0),
        46 => (K::EdgeState, None, 0),
        47 => (K::OpenInStruct, None, 0),
        48 => (K::None, None, 0),
        49 => (K::Member, None, 0),
        50 => (K::CssClass, None, 0),
        51 => (K::Callback, None, 0),
        52 => (K::Link, None, 0),
        53 => (K::Click, None, 0),
        54 => (K::NoteFor, None, 0),
        55 => (K::Note, None, 0),
        56 => (K::AnnotationStart, None, 0),
        57 => (K::AnnotationEnd, None, 0),
        58 => (K::Href, None, 0),
        59 => (K::None, Pop, 0),
        60 => (K::GenericType, None, 0),
        61 => (K::None, Begin, GENERIC),
        62 => (K::None, Pop, 0),
        63 => (K::BquoteStr, None, 0),
        64 => (K::None, Begin, BQSTRING),
        65..=68 => (K::LinkTarget, None, 0),
        69 | 70 => (K::Extension, None, 0),
        71 | 72 => (K::Dependency, None, 0),
        73 => (K::Composition, None, 0),
        74 => (K::Aggregation, None, 0),
        75 => (K::Lollipop, None, 0),
        76 => (K::Line, None, 0),
        77 => (K::DottedLine, None, 0),
        78 => (K::Label, None, 0),
        79 => (K::StyleSeparator, None, 0),
        80 => (K::Minus, None, 0),
        81 => (K::Dot, None, 0),
        82 => (K::Plus, None, 0),
        83 => (K::Colon, None, 0),
        84 => (K::Comma, None, 0),
        85 | 86 => (K::Brkt, None, 0),
        87 => (K::Pct, None, 0),
        88 | 89 => (K::Equals, None, 0),
        90 => (K::Alpha, None, 0),
        91 => (K::Sqs, None, 0),
        92 => (K::Sqe, None, 0),
        93 => (K::Punctuation, None, 0),
        94 => (K::Num, None, 0),
        95 => (K::UnicodeText, None, 0),
        96 | 97 => (K::Space, None, 0),
        _ => (K::Eof, None, 0),
    }
}

/// the ASCII characters a rule can start with (`None`: any), and whether it may start with a
/// blank; only used to skip rules that cannot match
fn first(id: u8) -> (Option<&'static str>, bool) {
    match id {
        6 | 8 | 10 => (Some("a"), false),
        11 | 33 | 34 | 42 | 44 => (Some("}"), false),
        15 | 16 | 28 | 39 | 50 | 51 | 53 => (Some("c"), false),
        17 | 38 | 46 | 91 => (Some("["), false),
        20 | 21 | 32 | 43 | 47 => (None, false),
        22 | 92 => (Some(if id == 22 { ")" } else { "]" }), false),
        24 | 26 => (Some("\""), false),
        27 => (Some("s"), false),
        29 | 54 | 55 => (Some("n"), false),
        48 => (Some("\n"), false),
        52 => (Some("l"), false),
        56 => (Some("<"), false),
        57 => (Some(">"), false),
        58 => (Some("h"), false),
        59 | 61 => (Some("~"), false),
        62 | 64 => (Some("`"), false),
        65..=68 => (Some("_"), false),
        69 => (Some("<"), true),
        70 => (Some("|"), true),
        71 => (Some(">"), true),
        72 => (Some("<"), true),
        73 => (Some("*"), true),
        75 => (Some("("), true),
        76 => (Some("-"), false),
        77 => (Some("."), false),
        79 => (Some(":"), false),
        80 => (Some("-"), false),
        81 => (Some("."), false),
        82 => (Some("+"), false),
        83 => (Some(":"), false),
        84 => (Some(","), false),
        85 | 86 => (Some("#"), false),
        87 => (Some("%"), false),
        88 | 89 => (Some("="), false),
        _ => (None, false),
    }
}

fn can_start(id: u8, cls: usize) -> bool {
    let (chars, blank) = first(id);
    let Some(chars) = chars else { return true };
    if cls >= 129 {
        return true;
    }
    if cls == 128 {
        return blank;
    }
    let c = cls as u8;
    chars.as_bytes().contains(&c) || (blank && matches!(c, b' ' | 9..=13))
}

static FILTERED: OnceLock<Vec<Vec<Vec<u8>>>> = OnceLock::new();

fn filtered() -> &'static Vec<Vec<Vec<u8>>> {
    FILTERED.get_or_init(|| {
        CONDITIONS
            .iter()
            .map(|rules| (0..130).map(|cls| rules.iter().copied().filter(|&id| can_start(id, cls)).collect()).collect())
            .collect()
    })
}

#[inline]
fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// the length of the JS whitespace character at `i` (0: none), `t` being UTF-8
#[inline]
pub(crate) fn space_len(t: &[u8], i: usize) -> usize {
    match t.get(i) {
        Some(b' ' | 9..=13) => 1,
        Some(0xC2) => (t.get(i + 1) == Some(&0xA0)) as usize * 2,
        Some(0xE1) => (t.get(i + 1) == Some(&0x9A) && t.get(i + 2) == Some(&0x80)) as usize * 3,
        Some(0xE2) => match (t.get(i + 1), t.get(i + 2)) {
            (Some(0x80), Some(0x80..=0x8A | 0xA8 | 0xA9 | 0xAF)) => 3,
            (Some(0x81), Some(0x9F)) => 3,
            _ => 0,
        },
        Some(0xE3) => (t.get(i + 1) == Some(&0x80) && t.get(i + 2) == Some(&0x80)) as usize * 3,
        Some(0xEF) => (t.get(i + 1) == Some(&0xBB) && t.get(i + 2) == Some(&0xBF)) as usize * 3,
        _ => 0,
    }
}

/// jison's PUNCTUATION class (its `,-.` is a range: comma, dash and dot)
#[inline]
fn is_punct(b: u8) -> bool {
    matches!(b, b'!' | b'"' | b'#' | b'$' | b'%' | b'&' | b'\'' | b'*' | b'+' | b',' | b'-' | b'.' | b'`' | b'?' | b'\\' | b'/')
}

pub(crate) fn is_unicode_letter(c: char) -> bool {
    let c = c as u32;
    if !(0xaa..=0xffdc).contains(&c) {
        return false;
    }
    LETTERS.binary_search_by(|&(lo, hi)| if c < lo { std::cmp::Ordering::Greater } else if c > hi { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }).is_ok()
}

const DIRECTION: &[u8] = b"direction";
const DIR_WORDS: [&[u8]; 4] = [b"TB", b"BT", b"RL", b"LR"];

struct Lexer<'a> {
    s: &'a str,
    t: &'a [u8],
    n: usize,
    toks: Vec<Tok>,
    stack: Vec<u8>,
    dir_failed: [usize; 4],
    line_end_at: usize,
}

#[inline]
fn find(hay: &[u8], from: usize, b: u8) -> Option<usize> {
    hay[from.min(hay.len())..].iter().position(|&c| c == b).map(|x| x + from)
}

impl Lexer<'_> {
    #[inline]
    fn at(&self, i: usize) -> u8 {
        self.t.get(i).copied().unwrap_or(0)
    }

    fn blanks_end(&self, mut i: usize) -> usize {
        loop {
            let l = space_len(self.t, i);
            if l == 0 {
                return i;
            }
            i += l;
        }
    }

    fn lit(&self, p: usize, word: &str) -> Option<usize> {
        let w = word.as_bytes();
        if !self.t[p..].starts_with(w) {
            return None;
        }
        let e = p + w.len();
        if is_word(w[w.len() - 1]) && is_word(self.at(e)) { None } else { Some(e) }
    }

    fn ch(&self, p: usize, c: u8) -> Option<usize> {
        (self.at(p) == c && p < self.n).then_some(p + 1)
    }

    fn two(&self, p: usize, a: u8, b: u8) -> Option<usize> {
        (p + 1 < self.n && self.t[p] == a && self.t[p + 1] == b).then_some(p + 2)
    }

    fn until(&self, p: usize, stop: u8, min: usize) -> Option<usize> {
        let e = find(self.t, p, stop).unwrap_or(self.n);
        (e - p >= min).then_some(e)
    }

    fn newlines(&self, p: usize) -> Option<usize> {
        let mut end = None;
        let mut i = p;
        loop {
            let l = space_len(self.t, i);
            if l == 0 {
                break;
            }
            if self.t[i] == b'\n' {
                end = Some(i + 1);
            }
            i += l;
        }
        end
    }

    fn blanks(&self, p: usize) -> Option<usize> {
        let e = self.blanks_end(p);
        (e > p).then_some(e)
    }

    /// `literal\s*close\s*`
    fn lit_blanks(&self, p: usize, word: &str, close: u8) -> Option<usize> {
        if !self.t[p..].starts_with(word.as_bytes()) {
            return None;
        }
        let i = self.blanks_end(p + word.len());
        if self.at(i) != close || i >= self.n {
            return None;
        }
        Some(self.blanks_end(i + 1))
    }

    /// the next line end as a regex `.` sees it (LF, U+2028, U+2029), at or after `p`
    fn line_end_from(&mut self, p: usize) -> usize {
        if self.line_end_at != usize::MAX && self.line_end_at >= p {
            return self.line_end_at;
        }
        let t = self.t;
        let mut i = p;
        while i < self.n {
            let b = t[i];
            if b == b'\n' || (b == 0xE2 && t.get(i + 1) == Some(&0x80) && matches!(t.get(i + 2), Some(0xA8 | 0xA9))) {
                break;
            }
            i += 1;
        }
        self.line_end_at = i;
        i
    }

    /// `.*direction\s+XX[^\n]*`: the last `direction` on the line from `p` that is followed by
    /// blanks and `XX` (greedy `.*`), through the next line feed
    fn direction(&mut self, d: usize, p: usize) -> Option<usize> {
        let le = self.line_end_from(p);
        if self.dir_failed[d] == le {
            return None;
        }
        let t = self.t;
        let dd = DIR_WORDS[d];
        // the occurrences of `direction` that start in [p, le), last first
        let mut hi = le;
        while hi >= p + DIRECTION.len() {
            let hay = &t[p..hi];
            let Some(k) = rfind(hay, DIRECTION) else { break };
            let k = p + k;
            hi = k + DIRECTION.len() - 1;
            let mut i = k + DIRECTION.len();
            if space_len(t, i) == 0 {
                continue;
            }
            i = self.blanks_end(i);
            if !t[i.min(self.n)..].starts_with(dd) {
                continue;
            }
            return Some(find(t, i + 2, b'\n').unwrap_or(self.n));
        }
        self.dir_failed[d] = le;
        None
    }

    /// `:[^:\n;]+`
    fn label(&self, p: usize) -> Option<usize> {
        if self.at(p) != b':' || p >= self.n {
            return None;
        }
        let mut i = p + 1;
        while i < self.n && !matches!(self.t[i], b':' | b'\n' | b';') {
            i += 1;
        }
        (i > p + 1).then_some(i)
    }

    fn member(&self, p: usize) -> Option<usize> {
        let mut i = p;
        while i < self.n && !matches!(self.t[i], b'{' | b'}' | b'\n') {
            i += 1;
        }
        Some(i)
    }

    fn word(&self, p: usize) -> Option<usize> {
        let mut i = p;
        while is_word(self.at(i)) && i < self.n {
            i += 1;
        }
        (i > p).then_some(i)
    }

    fn blanks_then(&self, p: usize, rest: impl Fn(&Self, usize) -> Option<usize>) -> Option<usize> {
        rest(self, self.blanks_end(p))
    }

    fn try_rule(&mut self, id: u8, p: usize) -> Option<usize> {
        let t = self.t;
        match id {
            0..=3 => self.direction(id as usize, p),
            4 | 5 => {
                if self.two(p, b'%', b'%').is_none() {
                    return None;
                }
                let Some(mut i) = find(t, p, b'\n') else { return Some(self.n) };
                while self.at(i) == b'\n' && i < self.n {
                    i += 1;
                }
                Some(i)
            }
            6 => self.lit_blanks(p, "accTitle", b':'),
            7 | 9 => self.until(p, b'\n', 0),
            8 => self.lit_blanks(p, "accDescr", b':'),
            10 => self.lit_blanks(p, "accDescr", b'{'),
            11 | 33 | 34 | 42 | 44 => self.ch(p, b'}'),
            12 => self.until(p, b'}', 0),
            13 | 30 | 36 | 40 => self.newlines(p),
            14 | 31 | 37 | 41 => self.blanks(p),
            15 => self.lit(p, "classDiagram-v2"),
            16 => self.lit(p, "classDiagram"),
            17 | 38 | 46 => self.lit(p, "[*]"),
            18 => {
                if !t[p..].starts_with(b"call") {
                    return None;
                }
                self.blanks(p + 4)
            }
            19 => {
                if self.at(p) != b'(' || p >= self.n {
                    return None;
                }
                let i = self.blanks_end(p + 1);
                (self.at(i) == b')' && i < self.n).then_some(i + 1)
            }
            20 | 32 | 43 | 47 => self.ch(p, if id == 20 { b'(' } else { b'{' }),
            21 => self.until(p, b'(', 0),
            22 => self.ch(p, b')'),
            23 => self.until(p, b')', 0),
            24 | 26 => self.ch(p, b'"'),
            25 => self.until(p, b'"', 0),
            27 => self.lit(p, "style"),
            28 => self.lit(p, "classDef"),
            29 => self.lit(p, "namespace"),
            35 | 45 | 98 => (p >= self.n).then_some(p),
            39 => self.lit(p, "class"),
            48 => self.ch(p, b'\n'),
            49 => self.member(p),
            50 => self.lit(p, "cssClass"),
            51 => self.lit(p, "callback"),
            52 => self.lit(p, "link"),
            53 => self.lit(p, "click"),
            54 => self.lit(p, "note for"),
            55 => self.lit(p, "note"),
            56 => self.two(p, b'<', b'<'),
            57 => self.two(p, b'>', b'>'),
            58 => self.lit(p, "href"),
            59 | 61 => self.ch(p, b'~'),
            60 => self.until(p, b'~', 0),
            62 | 64 => self.ch(p, b'`'),
            63 => self.until(p, b'`', 1),
            65 => self.lit(p, "_self"),
            66 => self.lit(p, "_blank"),
            67 => self.lit(p, "_parent"),
            68 => self.lit(p, "_top"),
            69 => self.blanks_then(p, |s, i| s.two(i, b'<', b'|')),
            70 => self.blanks_then(p, |s, i| s.two(i, b'|', b'>')),
            71 => self.blanks_then(p, |s, i| s.ch(i, b'>')),
            72 => self.blanks_then(p, |s, i| s.ch(i, b'<')),
            73 => self.blanks_then(p, |s, i| s.ch(i, b'*')),
            74 => self.blanks_then(p, |s, i| (s.at(i) == b'o' && i < s.n && !is_word(s.at(i + 1))).then_some(i + 1)),
            75 => self.blanks_then(p, |s, i| s.two(i, b'(', b')')),
            76 => self.two(p, b'-', b'-'),
            77 => self.two(p, b'.', b'.'),
            78 => self.label(p),
            79 => self.lit(p, ":::"),
            80 => self.ch(p, b'-'),
            81 => self.ch(p, b'.'),
            82 => self.ch(p, b'+'),
            83 => self.ch(p, b':'),
            84 => self.ch(p, b','),
            85 | 86 => self.ch(p, b'#'),
            87 => self.ch(p, b'%'),
            88 | 89 => self.ch(p, b'='),
            90 => self.word(p),
            91 => self.ch(p, b'['),
            92 => self.ch(p, b']'),
            93 => (p < self.n && is_punct(self.t[p])).then_some(p + 1),
            94 => {
                let mut i = p;
                while i < self.n && self.t[i].is_ascii_digit() {
                    i += 1;
                }
                (i > p).then_some(i)
            }
            95 => {
                if p >= self.n || self.t[p] < 0x80 {
                    return None;
                }
                let c = self.s[p..].chars().next()?;
                is_unicode_letter(c).then_some(p + c.len_utf8())
            }
            96 | 97 => {
                let l = space_len(t, p);
                (l > 0).then_some(p + l)
            }
            _ => None,
        }
    }

    fn run(&mut self) -> Result<(), String> {
        let table = filtered();
        let mut p = 0;
        self.stack.push(INITIAL);
        loop {
            let done = p >= self.n;
            let state = *self.stack.last().unwrap_or(&INITIAL) as usize;
            let cls = if p >= self.n { 129 } else if self.t[p] < 128 { self.t[p] as usize } else { 128 };
            let mut matched = None;
            for &id in &table[state][cls] {
                if let Some(e) = self.try_rule(id, p) {
                    matched = Some((id, e));
                    break;
                }
            }
            match matched {
                Some((id, e)) => {
                    let (kind, action, st) = rule_info(id);
                    match action {
                        A::Begin => self.stack.push(st),
                        A::Pop | A::PopLess => {
                            if self.stack.len() > 1 {
                                self.stack.pop();
                            }
                        }
                        A::Pop2 => {
                            for _ in 0..2 {
                                if self.stack.len() > 1 {
                                    self.stack.pop();
                                }
                            }
                        }
                        A::PopBegin => {
                            if self.stack.len() > 1 {
                                self.stack.pop();
                            }
                            self.stack.push(st);
                        }
                        A::None => {}
                    }
                    if action == A::PopLess {
                        // the match is given back
                    } else {
                        if kind != K::None {
                            self.toks.push(Tok { k: kind, s: p as u32, e: e as u32 });
                        }
                        if e == p && action == A::None && !done {
                            return Err(format!("the lexer is stuck at offset {p}"));
                        }
                        p = e;
                    }
                }
                None => {
                    if !done {
                        let c = self.s[p..].chars().next();
                        return Err(format!("Unrecognized text {:?} at offset {p}", c.unwrap_or('\u{fffd}')));
                    }
                }
            }
            if done {
                return Ok(());
            }
        }
    }
}

fn rfind(hay: &[u8], needle: &[u8]) -> Option<usize> {
    if hay.len() < needle.len() {
        return None;
    }
    (0..=hay.len() - needle.len()).rev().find(|&i| &hay[i..i + needle.len()] == needle)
}

/// lex the prepared text; the token list ends with `K::Eof` when the text does
pub(crate) fn lex(text: &str) -> Result<Vec<Tok>, String> {
    let mut lx = Lexer { s: text, t: text.as_bytes(), n: text.len(), toks: Vec::with_capacity(text.len() / 4 + 8), stack: Vec::with_capacity(8), dir_failed: [usize::MAX; 4], line_end_at: usize::MAX };
    lx.run()?;
    Ok(lx.toks)
}

const CONDITIONS: [&[u8]; 13] = [
    &[0, 1, 2, 3, 4, 5, 6, 8, 10, 13, 14, 15, 16, 17, 18, 26, 27, 28, 29, 39, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 97, 98],
    &[24, 25, 26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 62, 63, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 59, 60, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[19, 20, 21, 26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[22, 23, 26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[7, 26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[9, 26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[11, 12, 26, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[26, 40, 41, 42, 43, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[26, 44, 45, 46, 47, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[26, 29, 30, 31, 32, 33, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
    &[26, 29, 34, 35, 36, 37, 38, 39, 50, 51, 52, 53, 54, 55, 56, 57, 58, 61, 64, 65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 87, 88, 89, 90, 91, 92, 93, 94, 95, 96, 98],
];

const LETTERS: &[(u32, u32)] = &[
    (0x00AA, 0x00AA),
    (0x00B5, 0x00B5),
    (0x00BA, 0x00BA),
    (0x00C0, 0x00D6),
    (0x00D8, 0x00F6),
    (0x00F8, 0x02C1),
    (0x02C6, 0x02D1),
    (0x02E0, 0x02E4),
    (0x02EC, 0x02EC),
    (0x02EE, 0x02EE),
    (0x0370, 0x0374),
    (0x0376, 0x0377),
    (0x037A, 0x037D),
    (0x0386, 0x0386),
    (0x0388, 0x038A),
    (0x038C, 0x038C),
    (0x038E, 0x03A1),
    (0x03A3, 0x03F5),
    (0x03F7, 0x0481),
    (0x048A, 0x0527),
    (0x0531, 0x0556),
    (0x0559, 0x0559),
    (0x0561, 0x0587),
    (0x05D0, 0x05EA),
    (0x05F0, 0x05F2),
    (0x0620, 0x064A),
    (0x066E, 0x066F),
    (0x0671, 0x06D3),
    (0x06D5, 0x06D5),
    (0x06E5, 0x06E6),
    (0x06EE, 0x06EF),
    (0x06FA, 0x06FC),
    (0x06FF, 0x06FF),
    (0x0710, 0x0710),
    (0x0712, 0x072F),
    (0x074D, 0x07A5),
    (0x07B1, 0x07B1),
    (0x07CA, 0x07EA),
    (0x07F4, 0x07F5),
    (0x07FA, 0x07FA),
    (0x0800, 0x0815),
    (0x081A, 0x081A),
    (0x0824, 0x0824),
    (0x0828, 0x0828),
    (0x0840, 0x0858),
    (0x08A0, 0x08A0),
    (0x08A2, 0x08AC),
    (0x0904, 0x0939),
    (0x093D, 0x093D),
    (0x0950, 0x0950),
    (0x0958, 0x0961),
    (0x0971, 0x0977),
    (0x0979, 0x097F),
    (0x0985, 0x098C),
    (0x098F, 0x0990),
    (0x0993, 0x09A8),
    (0x09AA, 0x09B0),
    (0x09B2, 0x09B2),
    (0x09B6, 0x09B9),
    (0x09BD, 0x09BD),
    (0x09CE, 0x09CE),
    (0x09DC, 0x09DD),
    (0x09DF, 0x09E1),
    (0x09F0, 0x09F1),
    (0x0A05, 0x0A0A),
    (0x0A0F, 0x0A10),
    (0x0A13, 0x0A28),
    (0x0A2A, 0x0A30),
    (0x0A32, 0x0A33),
    (0x0A35, 0x0A36),
    (0x0A38, 0x0A39),
    (0x0A59, 0x0A5C),
    (0x0A5E, 0x0A5E),
    (0x0A72, 0x0A74),
    (0x0A85, 0x0A8D),
    (0x0A8F, 0x0A91),
    (0x0A93, 0x0AA8),
    (0x0AAA, 0x0AB0),
    (0x0AB2, 0x0AB3),
    (0x0AB5, 0x0AB9),
    (0x0ABD, 0x0ABD),
    (0x0AD0, 0x0AD0),
    (0x0AE0, 0x0AE1),
    (0x0B05, 0x0B0C),
    (0x0B0F, 0x0B10),
    (0x0B13, 0x0B28),
    (0x0B2A, 0x0B30),
    (0x0B32, 0x0B33),
    (0x0B35, 0x0B39),
    (0x0B3D, 0x0B3D),
    (0x0B5C, 0x0B5D),
    (0x0B5F, 0x0B61),
    (0x0B71, 0x0B71),
    (0x0B83, 0x0B83),
    (0x0B85, 0x0B8A),
    (0x0B8E, 0x0B90),
    (0x0B92, 0x0B95),
    (0x0B99, 0x0B9A),
    (0x0B9C, 0x0B9C),
    (0x0B9E, 0x0B9F),
    (0x0BA3, 0x0BA4),
    (0x0BA8, 0x0BAA),
    (0x0BAE, 0x0BB9),
    (0x0BD0, 0x0BD0),
    (0x0C05, 0x0C0C),
    (0x0C0E, 0x0C10),
    (0x0C12, 0x0C28),
    (0x0C2A, 0x0C33),
    (0x0C35, 0x0C39),
    (0x0C3D, 0x0C3D),
    (0x0C58, 0x0C59),
    (0x0C60, 0x0C61),
    (0x0C85, 0x0C8C),
    (0x0C8E, 0x0C90),
    (0x0C92, 0x0CA8),
    (0x0CAA, 0x0CB3),
    (0x0CB5, 0x0CB9),
    (0x0CBD, 0x0CBD),
    (0x0CDE, 0x0CDE),
    (0x0CE0, 0x0CE1),
    (0x0CF1, 0x0CF2),
    (0x0D05, 0x0D0C),
    (0x0D0E, 0x0D10),
    (0x0D12, 0x0D3A),
    (0x0D3D, 0x0D3D),
    (0x0D4E, 0x0D4E),
    (0x0D60, 0x0D61),
    (0x0D7A, 0x0D7F),
    (0x0D85, 0x0D96),
    (0x0D9A, 0x0DB1),
    (0x0DB3, 0x0DBB),
    (0x0DBD, 0x0DBD),
    (0x0DC0, 0x0DC6),
    (0x0E01, 0x0E30),
    (0x0E32, 0x0E33),
    (0x0E40, 0x0E46),
    (0x0E81, 0x0E82),
    (0x0E84, 0x0E84),
    (0x0E87, 0x0E88),
    (0x0E8A, 0x0E8A),
    (0x0E8D, 0x0E8D),
    (0x0E94, 0x0E97),
    (0x0E99, 0x0E9F),
    (0x0EA1, 0x0EA3),
    (0x0EA5, 0x0EA5),
    (0x0EA7, 0x0EA7),
    (0x0EAA, 0x0EAB),
    (0x0EAD, 0x0EB0),
    (0x0EB2, 0x0EB3),
    (0x0EBD, 0x0EBD),
    (0x0EC0, 0x0EC4),
    (0x0EC6, 0x0EC6),
    (0x0EDC, 0x0EDF),
    (0x0F00, 0x0F00),
    (0x0F40, 0x0F47),
    (0x0F49, 0x0F6C),
    (0x0F88, 0x0F8C),
    (0x1000, 0x102A),
    (0x103F, 0x103F),
    (0x1050, 0x1055),
    (0x105A, 0x105D),
    (0x1061, 0x1061),
    (0x1065, 0x1066),
    (0x106E, 0x1070),
    (0x1075, 0x1081),
    (0x108E, 0x108E),
    (0x10A0, 0x10C5),
    (0x10C7, 0x10C7),
    (0x10CD, 0x10CD),
    (0x10D0, 0x10FA),
    (0x10FC, 0x1248),
    (0x124A, 0x124D),
    (0x1250, 0x1256),
    (0x1258, 0x1258),
    (0x125A, 0x125D),
    (0x1260, 0x1288),
    (0x128A, 0x128D),
    (0x1290, 0x12B0),
    (0x12B2, 0x12B5),
    (0x12B8, 0x12BE),
    (0x12C0, 0x12C0),
    (0x12C2, 0x12C5),
    (0x12C8, 0x12D6),
    (0x12D8, 0x1310),
    (0x1312, 0x1315),
    (0x1318, 0x135A),
    (0x1380, 0x138F),
    (0x13A0, 0x13F4),
    (0x1401, 0x166C),
    (0x166F, 0x167F),
    (0x1681, 0x169A),
    (0x16A0, 0x16EA),
    (0x1700, 0x170C),
    (0x170E, 0x1711),
    (0x1720, 0x1731),
    (0x1740, 0x1751),
    (0x1760, 0x176C),
    (0x176E, 0x1770),
    (0x1780, 0x17B3),
    (0x17D7, 0x17D7),
    (0x17DC, 0x17DC),
    (0x1820, 0x1877),
    (0x1880, 0x18A8),
    (0x18AA, 0x18AA),
    (0x18B0, 0x18F5),
    (0x1900, 0x191C),
    (0x1950, 0x196D),
    (0x1970, 0x1974),
    (0x1980, 0x19AB),
    (0x19C1, 0x19C7),
    (0x1A00, 0x1A16),
    (0x1A20, 0x1A54),
    (0x1AA7, 0x1AA7),
    (0x1B05, 0x1B33),
    (0x1B45, 0x1B4B),
    (0x1B83, 0x1BA0),
    (0x1BAE, 0x1BAF),
    (0x1BBA, 0x1BE5),
    (0x1C00, 0x1C23),
    (0x1C4D, 0x1C4F),
    (0x1C5A, 0x1C7D),
    (0x1CE9, 0x1CEC),
    (0x1CEE, 0x1CF1),
    (0x1CF5, 0x1CF6),
    (0x1D00, 0x1DBF),
    (0x1E00, 0x1F15),
    (0x1F18, 0x1F1D),
    (0x1F20, 0x1F45),
    (0x1F48, 0x1F4D),
    (0x1F50, 0x1F57),
    (0x1F59, 0x1F59),
    (0x1F5B, 0x1F5B),
    (0x1F5D, 0x1F5D),
    (0x1F5F, 0x1F7D),
    (0x1F80, 0x1FB4),
    (0x1FB6, 0x1FBC),
    (0x1FBE, 0x1FBE),
    (0x1FC2, 0x1FC4),
    (0x1FC6, 0x1FCC),
    (0x1FD0, 0x1FD3),
    (0x1FD6, 0x1FDB),
    (0x1FE0, 0x1FEC),
    (0x1FF2, 0x1FF4),
    (0x1FF6, 0x1FFC),
    (0x2071, 0x2071),
    (0x207F, 0x207F),
    (0x2090, 0x209C),
    (0x2102, 0x2102),
    (0x2107, 0x2107),
    (0x210A, 0x2113),
    (0x2115, 0x2115),
    (0x2119, 0x211D),
    (0x2124, 0x2124),
    (0x2126, 0x2126),
    (0x2128, 0x2128),
    (0x212A, 0x212D),
    (0x212F, 0x2139),
    (0x213C, 0x213F),
    (0x2145, 0x2149),
    (0x214E, 0x214E),
    (0x2183, 0x2184),
    (0x2C00, 0x2C2E),
    (0x2C30, 0x2C5E),
    (0x2C60, 0x2CE4),
    (0x2CEB, 0x2CEE),
    (0x2CF2, 0x2CF3),
    (0x2D00, 0x2D25),
    (0x2D27, 0x2D27),
    (0x2D2D, 0x2D2D),
    (0x2D30, 0x2D67),
    (0x2D6F, 0x2D6F),
    (0x2D80, 0x2D96),
    (0x2DA0, 0x2DA6),
    (0x2DA8, 0x2DAE),
    (0x2DB0, 0x2DB6),
    (0x2DB8, 0x2DBE),
    (0x2DC0, 0x2DC6),
    (0x2DC8, 0x2DCE),
    (0x2DD0, 0x2DD6),
    (0x2DD8, 0x2DDE),
    (0x2E2F, 0x2E2F),
    (0x3005, 0x3006),
    (0x3031, 0x3035),
    (0x303B, 0x303C),
    (0x3041, 0x3096),
    (0x309D, 0x309F),
    (0x30A1, 0x30FA),
    (0x30FC, 0x30FF),
    (0x3105, 0x312D),
    (0x3131, 0x318E),
    (0x31A0, 0x31BA),
    (0x31F0, 0x31FF),
    (0x3400, 0x4DB5),
    (0x4E00, 0x9FCC),
    (0xA000, 0xA48C),
    (0xA4D0, 0xA4FD),
    (0xA500, 0xA60C),
    (0xA610, 0xA61F),
    (0xA62A, 0xA62B),
    (0xA640, 0xA66E),
    (0xA67F, 0xA697),
    (0xA6A0, 0xA6E5),
    (0xA717, 0xA71F),
    (0xA722, 0xA788),
    (0xA78B, 0xA78E),
    (0xA790, 0xA793),
    (0xA7A0, 0xA7AA),
    (0xA7F8, 0xA801),
    (0xA803, 0xA805),
    (0xA807, 0xA80A),
    (0xA80C, 0xA822),
    (0xA840, 0xA873),
    (0xA882, 0xA8B3),
    (0xA8F2, 0xA8F7),
    (0xA8FB, 0xA8FB),
    (0xA90A, 0xA925),
    (0xA930, 0xA946),
    (0xA960, 0xA97C),
    (0xA984, 0xA9B2),
    (0xA9CF, 0xA9CF),
    (0xAA00, 0xAA28),
    (0xAA40, 0xAA42),
    (0xAA44, 0xAA4B),
    (0xAA60, 0xAA76),
    (0xAA7A, 0xAA7A),
    (0xAA80, 0xAAAF),
    (0xAAB1, 0xAAB1),
    (0xAAB5, 0xAAB6),
    (0xAAB9, 0xAABD),
    (0xAAC0, 0xAAC0),
    (0xAAC2, 0xAAC2),
    (0xAADB, 0xAADD),
    (0xAAE0, 0xAAEA),
    (0xAAF2, 0xAAF4),
    (0xAB01, 0xAB06),
    (0xAB09, 0xAB0E),
    (0xAB11, 0xAB16),
    (0xAB20, 0xAB26),
    (0xAB28, 0xAB2E),
    (0xABC0, 0xABE2),
    (0xAC00, 0xD7A3),
    (0xD7B0, 0xD7C6),
    (0xD7CB, 0xD7FB),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
    (0xFB00, 0xFB06),
    (0xFB13, 0xFB17),
    (0xFB1D, 0xFB1D),
    (0xFB1F, 0xFB28),
    (0xFB2A, 0xFB36),
    (0xFB38, 0xFB3C),
    (0xFB3E, 0xFB3E),
    (0xFB40, 0xFB41),
    (0xFB43, 0xFB44),
    (0xFB46, 0xFBB1),
    (0xFBD3, 0xFD3D),
    (0xFD50, 0xFD8F),
    (0xFD92, 0xFDC7),
    (0xFDF0, 0xFDFB),
    (0xFE70, 0xFE74),
    (0xFE76, 0xFEFC),
    (0xFF21, 0xFF3A),
    (0xFF41, 0xFF5A),
    (0xFF66, 0xFFBE),
    (0xFFC2, 0xFFC7),
    (0xFFCA, 0xFFCF),
    (0xFFD2, 0xFFD7),
    (0xFFDA, 0xFFDC),
];
