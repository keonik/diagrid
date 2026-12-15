//! The ishikawa lexer: the rules of Mermaid 12's `ishikawa.jison` in order, over the prepared
//! text. There are no start conditions and the first rule that matches wins; keywords ignore
//! case (ASCII letters only) and end at a word boundary. Every character matches some rule, so
//! lexing never fails.

use crate::shared::yaml::is_js_space;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum K {
    /// `ishikawa-beta` or `ishikawa`, wherever a token starts
    Ishikawa,
    /// `\s*%%.*`
    CommentLine,
    /// `[\s]+[\n]`: blanks through the last line break of their run
    SpaceLine,
    /// `[\s]+` with no line break
    SpaceList,
    /// `[^\n]+`
    Text,
    /// `[\n]` (one)
    Newline,
    /// jison's `<<EOF>>`, zero-width at the end of the text
    Eof,
    /// the end of the token stream
    End,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: u32,
    pub e: u32,
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// the length of the keyword at `at` (`ishikawa-beta` or `ishikawa`, any case, then `\b`), or 0
fn keyword_at(t: &[u8], at: usize) -> usize {
    for word in [&b"ishikawa-beta"[..], &b"ishikawa"[..]] {
        let after = at + word.len();
        if after > t.len() || t.get(after).is_some_and(|&b| is_word(b)) {
            continue;
        }
        if t[at..after].eq_ignore_ascii_case(word) {
            return word.len();
        }
    }
    0
}

fn spaces(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() {
        if b[i] < 0x80 {
            if matches!(b[i], b' ' | 9..=13) {
                i += 1;
            } else {
                break;
            }
        } else {
            match s[i..].chars().next() {
                Some(c) if is_js_space(c) => i += c.len_utf8(),
                _ => break,
            }
        }
    }
    i
}

/// the end of `.*` from `at`: a regex `.` stops at LF, CR, U+2028 and U+2029
fn dot_end(s: &str, at: usize) -> usize {
    s[at..].find(['\n', '\r', '\u{2028}', '\u{2029}']).map_or(s.len(), |p| at + p)
}

pub(crate) fn lex(s: &str) -> Vec<Tok> {
    let t = s.as_bytes();
    let n = s.len();
    let mut toks = Vec::with_capacity(n / 8 + 4);
    let mut p = 0;
    let mut next_lf: Option<usize> = None;
    while p < n {
        let c = t[p];
        let blank_end = if c < 0x80 && !matches!(c, b' ' | 9..=13) { p } else { spaces(s, p) };
        let push = |toks: &mut Vec<Tok>, k, e: usize| {
            toks.push(Tok { k, s: p as u32, e: e as u32 });
            e
        };
        if t.get(blank_end) == Some(&b'%') && t.get(blank_end + 1) == Some(&b'%') {
            p = push(&mut toks, K::CommentLine, dot_end(s, blank_end + 2));
            continue;
        }
        if c.to_ascii_lowercase() == b'i' {
            let k = keyword_at(t, p);
            if k > 0 {
                p = push(&mut toks, K::Ishikawa, p + k);
                continue;
            }
        }
        if blank_end > p {
            // `[\s]+[\n]` backtracks to the last line break of the run
            let mut last = blank_end - 1;
            while last > p && t[last] != b'\n' {
                last -= 1;
            }
            if last > p {
                p = push(&mut toks, K::SpaceLine, last + 1);
            } else if c == b'\n' {
                p = push(&mut toks, K::Newline, p + 1);
            } else {
                p = push(&mut toks, K::SpaceList, blank_end);
            }
            continue;
        }
        // `[^\n]+`
        let e = match next_lf {
            Some(e) if e >= p => e,
            _ => {
                let e = s[p..].find('\n').map_or(n, |x| p + x);
                next_lf = Some(e);
                e
            }
        };
        p = push(&mut toks, K::Text, e);
    }
    toks.push(Tok { k: K::Eof, s: n as u32, e: n as u32 });
    toks.push(Tok { k: K::End, s: n as u32, e: n as u32 });
    toks
}
