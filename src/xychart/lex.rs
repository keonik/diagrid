//! The XY chart lexer: the rules of the lexer jison generated from Mermaid 12.2's
//! `xychart.jison`, in its order and with its start conditions
//! (`packages/diagram-xychart/src/parser/lexer.ts`). The first rule of the current start
//! condition that matches wins; ASCII letters match without regard to case. `axis_data`,
//! `axis_band_data`, `data` and `data_inner` are inclusive: the rules with no state apply too.

use crate::chartkit::scan::{Lx, Tok, EOF, ERROR, NEWLINE, OWN};

pub(super) const XYCHART: u16 = OWN;
pub(super) const ORIENTATION: u16 = OWN + 1;
pub(super) const TITLE: u16 = OWN + 2;
pub(super) const ACC_TITLE: u16 = OWN + 3;
pub(super) const ACC_TITLE_VALUE: u16 = OWN + 4;
pub(super) const ACC_DESCR: u16 = OWN + 5;
pub(super) const ACC_DESCR_VALUE: u16 = OWN + 6;
pub(super) const ACC_DESCR_MULTILINE: u16 = OWN + 7;
pub(super) const ACC_DESCR_MULTILINE_VALUE: u16 = OWN + 8;
pub(super) const ACC_DESCR_MULTILINE_END: u16 = OWN + 9;
pub(super) const X_AXIS: u16 = OWN + 10;
pub(super) const Y_AXIS: u16 = OWN + 11;
pub(super) const SQ_START: u16 = OWN + 12;
pub(super) const SQ_END: u16 = OWN + 13;
pub(super) const ARROW: u16 = OWN + 14;
pub(super) const LINE: u16 = OWN + 15;
pub(super) const BAR: u16 = OWN + 16;
pub(super) const NUMBER: u16 = OWN + 17;
pub(super) const STRING_START: u16 = OWN + 18;
pub(super) const STR: u16 = OWN + 19;
pub(super) const STRING_END: u16 = OWN + 20;
pub(super) const ALPHA: u16 = OWN + 21;
pub(super) const COLON: u16 = OWN + 22;
pub(super) const PLUS: u16 = OWN + 23;
pub(super) const COMMA: u16 = OWN + 24;
pub(super) const EQUALS: u16 = OWN + 25;
pub(super) const MULT: u16 = OWN + 26;
pub(super) const BRKT: u16 = OWN + 27;
pub(super) const UNDERSCORE: u16 = OWN + 28;
pub(super) const DOT: u16 = OWN + 29;
pub(super) const AMP: u16 = OWN + 30;
pub(super) const MINUS: u16 = OWN + 31;
pub(super) const NUM: u16 = OWN + 32;
pub(super) const BLANKS: u16 = OWN + 33;
pub(super) const SEMI: u16 = OWN + 34;
pub(super) const T_EOF: u16 = OWN + 35;
pub(super) const DEAD_MD: u16 = OWN + 36;
const COMMENT_K: u16 = OWN + 37;

#[derive(Clone, Copy, PartialEq)]
enum S {
    Initial = 0,
    AccTitle,
    AccDescr,
    Multiline,
    Str,
    AxisData,
    AxisBand,
    Data,
    DataInner,
}

#[derive(Clone, Copy, PartialEq)]
enum Act {
    None,
    Begin(S),
    Pop,
}

fn lit(lx: &Lx, word: &str, p: usize) -> Option<usize> {
    let w = word.as_bytes();
    let b = lx.b.get(p..p + w.len())?;
    b.iter().zip(w).all(|(a, w)| a.to_ascii_lowercase() == *w).then_some(p + w.len())
}

fn keyword(lx: &Lx, word: &str, p: usize) -> Option<usize> {
    let e = lit(lx, word, p)?;
    (!crate::chartkit::scan::is_word(lx.at(e))).then_some(e)
}

fn word_then(lx: &Lx, word: &str, c: u8, p: usize) -> Option<usize> {
    let e = lit(lx, word, p)?;
    let b = lx.spaces(e);
    (lx.at(b) == c).then(|| lx.spaces(b + 1))
}

fn digits(lx: &Lx, mut p: usize) -> usize {
    while p < lx.n && lx.b[p].is_ascii_digit() {
        p += 1;
    }
    p
}

/// `[+-]?(?:\d+(?:\.\d+)?|\.\d+)`
fn number(lx: &Lx, p: usize) -> Option<usize> {
    let s = if matches!(lx.at(p), b'+' | b'-') { p + 1 } else { p };
    let int = digits(lx, s);
    if int > s {
        if lx.at(int) != b'.' {
            return Some(int);
        }
        let frac = digits(lx, int + 1);
        return Some(if frac > int + 1 { frac } else { int });
    }
    if lx.at(s) != b'.' {
        return None;
    }
    let frac = digits(lx, s + 1);
    (frac > s + 1).then_some(frac)
}

fn line_break(lx: &Lx, p: usize) -> Option<usize> {
    let q = if lx.at(p) == b'\r' { p + 1 } else { p };
    (lx.at(q) == b'\n').then_some(q + 1)
}

/// the source text of the three `md_string` rules that jison read as one rule (lower case)
fn dead_md() -> String {
    format!("`){}{{ this.pushstate(md_string); }}\n<md_string>(?:(?!`\").)+{}{{ return md_str; }}\n<md_string>(?:`", " ".repeat(36), " ".repeat(18))
}

type M = fn(&Lx, usize) -> Option<usize>;

struct Rule {
    kind: u16,
    act: Act,
    m: M,
}

fn single(c: u8) -> impl Fn(&Lx, usize) -> Option<usize> {
    move |lx, p| (lx.at(p) == c && p < lx.n).then_some(p + 1)
}

// the rules, by their number in the generated lexer
fn rule(k: usize) -> Rule {
    let r = |kind: u16, act: Act, m: M| Rule { kind, act, m };
    match k {
        0 => r(COMMENT_K, Act::None, |lx, p| (lx.at(p) == b'%' && lx.at(p + 1) == b'%' && lx.at(p + 2) != b'{').then(|| lx.t[p..].find('\n').map_or(lx.n, |i| p + i))),
        1 => r(COMMENT_K, Act::None, |lx, p| {
            if p >= lx.n || lx.at(p) == b'}' {
                return None;
            }
            let cl = lx.t[p..].chars().next().map_or(1, char::len_utf8);
            if cl == 4 || lx.at(p + cl) != b'%' || lx.at(p + cl + 1) != b'%' {
                return None;
            }
            let q = p + cl + 2;
            Some(lx.t[q..].find('\n').map_or(lx.n, |i| q + i))
        }),
        2 => r(NEWLINE, Act::Pop, line_break),
        3 => r(NEWLINE, Act::Pop, line_break),
        4 => r(NEWLINE, Act::None, |lx, p| {
            let mut j = p;
            while j < lx.n && matches!(lx.b[j], b'\n' | b'\r') {
                j += 1;
            }
            (j > p).then_some(j)
        }),
        5 => r(COMMENT_K, Act::None, |lx, p| (lx.at(p) == b'%' && lx.at(p + 1) == b'%').then(|| lx.t[p..].find('\n').map_or(lx.n, |i| p + i))),
        6 => r(TITLE, Act::None, |lx, p| keyword(lx, "title", p)),
        7 => r(ACC_TITLE, Act::Begin(S::AccTitle), |lx, p| word_then(lx, "acctitle", b':', p)),
        8 => r(ACC_TITLE_VALUE, Act::Pop, |lx, p| Some(lx.t[p.min(lx.n)..].find('\n').map_or(lx.n, |i| p + i))),
        9 => r(ACC_DESCR, Act::Begin(S::AccDescr), |lx, p| word_then(lx, "accdescr", b':', p)),
        10 => r(ACC_DESCR_VALUE, Act::Pop, |lx, p| Some(lx.t[p.min(lx.n)..].find('\n').map_or(lx.n, |i| p + i))),
        11 => r(ACC_DESCR_MULTILINE, Act::Begin(S::Multiline), |lx, p| word_then(lx, "accdescr", b'{', p)),
        12 => r(ACC_DESCR_MULTILINE_END, Act::Pop, |lx, p| (lx.at(p) == b'}' && p < lx.n).then_some(p + 1)),
        13 => r(ACC_DESCR_MULTILINE_VALUE, Act::None, |lx, p| Some(lx.t[p.min(lx.n)..].find('}').map_or(lx.n, |i| p + i))),
        14 => r(XYCHART, Act::None, |lx, p| keyword(lx, "xychart-beta", p)),
        15 => r(XYCHART, Act::None, |lx, p| keyword(lx, "xychart", p)),
        16 => r(ORIENTATION, Act::None, |lx, p| lit(lx, "vertical", p).or_else(|| lit(lx, "horizontal", p))),
        17 => r(X_AXIS, Act::Begin(S::AxisData), |lx, p| keyword(lx, "x-axis", p)),
        18 => r(Y_AXIS, Act::Begin(S::AxisData), |lx, p| keyword(lx, "y-axis", p)),
        19 => r(SQ_START, Act::Begin(S::AxisBand), |lx, p| (lx.at(p) == b'[').then_some(p + 1)),
        20 => r(ARROW, Act::None, |lx, p| lx.starts(p, "-->").then_some(p + 3)),
        21 => r(LINE, Act::Begin(S::Data), |lx, p| keyword(lx, "line", p)),
        22 => r(BAR, Act::Begin(S::Data), |lx, p| keyword(lx, "bar", p)),
        23 => r(SQ_START, Act::Begin(S::DataInner), |lx, p| (lx.at(p) == b'[').then_some(p + 1)),
        24 => r(NUMBER, Act::None, number),
        25 => r(SQ_END, Act::Pop, |lx, p| (lx.at(p) == b']').then_some(p + 1)),
        26 => r(DEAD_MD, Act::Pop, |lx, p| {
            if lx.at(p) != b'`' {
                return None;
            }
            let d = dead_md();
            lit(lx, &d, p)
        }),
        27 => r(STRING_START, Act::Begin(S::Str), |lx, p| (lx.at(p) == b'"').then_some(p + 1)),
        28 => r(STRING_END, Act::Pop, |lx, p| (lx.at(p) == b'"' && p < lx.n).then_some(p + 1)),
        29 => r(STR, Act::None, |lx, p| Some(lx.t[p.min(lx.n)..].find('"').map_or(lx.n, |i| p + i))),
        30 => r(SQ_START, Act::None, |lx, p| (lx.at(p) == b'[').then_some(p + 1)),
        31 => r(SQ_END, Act::None, |lx, p| (lx.at(p) == b']').then_some(p + 1)),
        32 => r(ALPHA, Act::None, |lx, p| {
            let mut j = p;
            while j < lx.n && lx.b[j].is_ascii_alphabetic() {
                j += 1;
            }
            (j > p).then_some(j)
        }),
        33 => r(COLON, Act::None, |lx, p| single(b':')(lx, p)),
        34 => r(PLUS, Act::None, |lx, p| single(b'+')(lx, p)),
        35 => r(COMMA, Act::None, |lx, p| single(b',')(lx, p)),
        36 => r(EQUALS, Act::None, |lx, p| single(b'=')(lx, p)),
        37 => r(MULT, Act::None, |lx, p| single(b'*')(lx, p)),
        38 => r(BRKT, Act::None, |lx, p| single(b'#')(lx, p)),
        39 => r(UNDERSCORE, Act::None, |lx, p| single(b'_')(lx, p)),
        40 => r(DOT, Act::None, |lx, p| single(b'.')(lx, p)),
        41 => r(AMP, Act::None, |lx, p| single(b'&')(lx, p)),
        42 => r(MINUS, Act::None, |lx, p| single(b'-')(lx, p)),
        43 => r(NUM, Act::None, |lx, p| {
            let j = digits(lx, p);
            (j > p).then_some(j)
        }),
        44 => r(BLANKS, Act::None, |lx, p| {
            let e = lx.spaces(p);
            (e > p).then_some(e)
        }),
        45 => r(SEMI, Act::None, |lx, p| single(b';')(lx, p)),
        _ => r(T_EOF, Act::None, |lx, p| (p == lx.n).then_some(p)),
    }
}

const KEYWORDS: [usize; 11] = [4, 5, 6, 7, 9, 11, 14, 15, 16, 17, 18];
const REST: [usize; 19] = [26, 27, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 41, 42, 43, 44, 45, 46];

fn conditions(s: S) -> Vec<usize> {
    let mut v = vec![];
    let c01 = [0usize, 1];
    match s {
        S::Initial => {
            v.extend(c01);
            v.extend(KEYWORDS);
            v.extend([21, 22]);
            v.extend(REST);
        }
        S::AccTitle => v.push(8),
        S::AccDescr => v.push(10),
        S::Multiline => v.extend([12, 13]),
        S::Str => v.extend([28, 29]),
        S::AxisData => {
            v.extend(c01);
            v.push(2);
            v.extend(KEYWORDS);
            v.extend([19, 20, 21, 22, 24]);
            v.extend(REST);
        }
        S::AxisBand => {
            v.extend(c01);
            v.extend(KEYWORDS);
            v.extend([21, 22, 25]);
            v.extend(REST);
        }
        S::Data => {
            v.extend(c01);
            v.push(3);
            v.extend(KEYWORDS);
            v.extend([21, 22, 23]);
            v.extend(REST);
        }
        S::DataInner => {
            v.extend(c01);
            v.extend(KEYWORDS);
            v.extend([21, 22, 24, 25]);
            v.extend(REST);
        }
    }
    v
}

pub(super) fn lex(text: &str) -> Vec<Tok> {
    let lx = Lx::new(text);
    let n = lx.n;
    let rules: Vec<Rule> = (0..47).map(rule).collect();
    let states = [S::Initial, S::AccTitle, S::AccDescr, S::Multiline, S::Str, S::AxisData, S::AxisBand, S::Data, S::DataInner];
    let table: Vec<Vec<usize>> = states.iter().map(|s| conditions(*s)).collect();
    let mut out: Vec<Tok> = Vec::with_capacity(n / 3 + 8);
    let mut stack: Vec<S> = Vec::new();
    let mut state = S::Initial;
    let mut p = 0;
    let mut done = false;
    while !done {
        if p >= n {
            done = true;
        }
        let mut hit = None;
        for &k in &table[state as usize] {
            let r = &rules[k];
            if let Some(e) = (r.m)(&lx, p) {
                hit = Some((r, e));
                break;
            }
        }
        match hit {
            Some((r, e)) => {
                match r.act {
                    Act::Begin(s) => {
                        stack.push(state);
                        state = s;
                    }
                    Act::Pop => state = stack.pop().unwrap_or(S::Initial),
                    Act::None => {}
                }
                if r.kind != COMMENT_K {
                    out.push(Tok { kind: r.kind, s: p, e });
                }
                p = e;
            }
            None => {
                if p >= n {
                    break;
                }
                let end = if lx.b[p] == b'\n' { p } else { p + text[p..].chars().next().map_or(1, char::len_utf8) };
                out.push(Tok { kind: ERROR, s: p, e: end });
                stack.clear();
                state = S::Initial;
                p = end;
            }
        }
    }
    out.push(Tok { kind: EOF, s: n, e: n });
    out
}
