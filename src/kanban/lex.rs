//! The kanban lexer: the start conditions and rules of `kanban.jison` (a fork of `mindmap.jison`
//! with `@{ … }` shape data) as Mermaid 13's shared indentation-tree lexer ports them. The first
//! rule that matches wins, not the longest. It reads the prepared text (see `boardkit::prep`) and
//! writes `(kind, start, end)` tokens; no token owns a string.

use crate::boardkit::js::{blanks, char_at, dot_end, lit_ci, space_len, spaces};

type R<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum K {
    Kanban,
    SpaceLine,
    SpaceList,
    NodeId,
    NodeDStart,
    NodeDescr,
    NodeDEnd,
    IconStart,
    Icon,
    IconEnd,
    ClassStart,
    Class,
    ClassEnd,
    StringStart,
    StringEnd,
    MdStringStart,
    MdStringEnd,
    Newline,
    Eof,
    ShapeDataStart,
    ShapeData,
    ShapeDataQuote,
    ShapeDataStr,
    ShapeDataEnd,
    AccTitle,
    AccDescr,
}

impl K {
    /// the text jison matched without returning a token
    pub(crate) fn skipped(self) -> bool {
        matches!(self, K::IconStart | K::IconEnd | K::ClassStart | K::ClassEnd | K::StringStart | K::StringEnd | K::MdStringStart | K::MdStringEnd | K::ShapeDataEnd)
    }
    pub(crate) fn is_data(self) -> bool {
        matches!(self, K::ShapeDataStart | K::ShapeData | K::ShapeDataQuote | K::ShapeDataStr)
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: usize,
    pub e: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum S {
    Initial,
    Node,
    NStr,
    NStr2,
    Icon,
    Class,
    ShapeData,
    ShapeDataStr,
}

#[inline]
fn is_id_stop(c: u8) -> bool {
    matches!(c, b'(' | b'[' | b'\n' | b')' | b'{' | b'}' | b'@')
}

/// the length of the shape opener at `c d` (`-)`, `(-`, `))`, `)`, `((`, `{{`, `(`, `[`), or 0
fn opener(c: u8, d: u8) -> usize {
    match c {
        b'-' => {
            if d == b')' {
                2
            } else {
                0
            }
        }
        b'(' => {
            if d == b'-' || d == b'(' {
                2
            } else {
                1
            }
        }
        b')' => {
            if d == b')' {
                2
            } else {
                1
            }
        }
        b'{' => {
            if d == b'{' {
                2
            } else {
                0
            }
        }
        b'[' => 1,
        _ => 0,
    }
}

/// the length of the shape closer at `c d` (`))`, `)`, `]`, `}}`, `(-`, `-)`, `((`, `(`), or 0
fn closer(c: u8, d: u8) -> usize {
    match c {
        b')' => {
            if d == b')' {
                2
            } else {
                1
            }
        }
        b']' => 1,
        b'}' => {
            if d == b'}' {
                2
            } else {
                0
            }
        }
        b'(' => {
            if d == b'-' || d == b'(' {
                2
            } else {
                1
            }
        }
        b'-' => {
            if d == b')' {
                2
            } else {
                0
            }
        }
        _ => 0,
    }
}

fn is_line_end_at(t: &str, p: usize) -> bool {
    dot_end(t, p) == p
}

pub(crate) fn lex(t: &str) -> R<Vec<Tok>> {
    let b = t.as_bytes();
    let n = b.len();
    let mut out: Vec<Tok> = Vec::with_capacity(n / 5 + 4);
    let mut p = 0;
    let mut stack: Vec<S> = vec![];
    let mut state = S::Initial;
    macro_rules! push {
        ($k:expr, $s:expr, $e:expr) => {
            out.push(Tok { k: $k, s: $s, e: $e })
        };
    }
    // begin(kind, to, state): emit the token and enter `state`
    macro_rules! begin {
        ($k:expr, $s:expr, $to:expr, $st:expr) => {{
            push!($k, $s, $to);
            stack.push(state);
            state = $st;
            p = $to;
        }};
    }
    macro_rules! pop {
        ($k:expr, $s:expr, $to:expr) => {{
            push!($k, $s, $to);
            state = stack.pop().unwrap_or(S::Initial);
            p = $to;
        }};
    }
    // the lexer starts after the blanks that `prepare` trimmed
    while p < n {
        let c = b[p];
        match state {
            S::Initial => {
                if c == b'@' && b.get(p + 1) == Some(&b'{') {
                    begin!(K::ShapeDataStart, p, p + 2, S::ShapeData);
                    continue;
                }
                let sp = space_len(t, p) > 0;
                let bb = if sp { spaces(t, p) } else { p };
                if b.get(bb) == Some(&b'%') && b.get(bb + 1) == Some(&b'%') {
                    let e = dot_end(t, bb + 2);
                    push!(K::SpaceLine, p, e);
                    p = e;
                    continue;
                }
                if c.to_ascii_lowercase() == b'k' && lit_ci(t, p, "kanban") && !b.get(p + 6).is_some_and(|&x| crate::boardkit::js::is_word_byte(x)) {
                    push!(K::Kanban, p, p + 6);
                    p += 6;
                    continue;
                }
                if c == b':' {
                    if b.get(p + 1) == Some(&b':') && b.get(p + 2) == Some(&b':') {
                        begin!(K::ClassStart, p, p + 3, S::Class);
                        continue;
                    }
                    if lit_ci(t, p, "::icon(") {
                        begin!(K::IconStart, p, p + 7, S::Icon);
                        continue;
                    }
                }
                if sp {
                    // a blank run: up to its last line break (a blank line), a line break, or an indent
                    let mut l = bb - 1;
                    while l > p && b[l] != b'\n' {
                        l -= 1;
                    }
                    if l > p {
                        push!(K::SpaceLine, p, l + 1);
                        p = l + 1;
                    } else if c == b'\n' {
                        let mut e = p + 1;
                        while b.get(e) == Some(&b'\n') {
                            e += 1;
                        }
                        push!(K::Newline, p, e);
                        p = e;
                    } else {
                        push!(K::SpaceList, p, bb);
                        p = bb;
                    }
                    continue;
                }
                let o = opener(c, b.get(p + 1).copied().unwrap_or(0));
                if o > 0 {
                    begin!(K::NodeDStart, p, p + o, S::Node);
                    continue;
                }
                // `accTitle: …`, `accDescr: …`, `accDescr { … }` on a line of their own
                if c.to_ascii_lowercase() == b'a' {
                    let title = lit_ci(t, p, "acctitle");
                    if title || lit_ci(t, p, "accdescr") {
                        let mut q = p;
                        while q > 0 && (b[q - 1] == b' ' || b[q - 1] == b'\t') {
                            q -= 1;
                        }
                        if q == 0 || b[q - 1] == b'\n' {
                            let r = blanks(t, p + 8);
                            let d = b.get(r).copied();
                            if d == Some(b':') {
                                let e = dot_end(t, r + 1);
                                push!(if title { K::AccTitle } else { K::AccDescr }, p, e);
                                p = e;
                                continue;
                            }
                            if !title && d == Some(b'{') {
                                let e = t[r + 1..].find('}').map_or(n, |x| r + 1 + x + 1);
                                push!(K::AccDescr, p, e);
                                p = e;
                                continue;
                            }
                        }
                    }
                }
                let mut e = p;
                while e < n && !(is_id_stop(b[e])) {
                    e += 1;
                }
                if e > p {
                    push!(K::NodeId, p, e);
                    p = e;
                } else {
                    return Err(format!("Lexical error: unexpected `{}`.", char_at(t, p).unwrap_or('?')));
                }
            }
            S::Node => {
                let d = b.get(p + 1).copied().unwrap_or(0);
                if c == b'"' {
                    if d == b'`' {
                        begin!(K::MdStringStart, p, p + 2, S::NStr2);
                    } else {
                        begin!(K::StringStart, p, p + 1, S::NStr);
                    }
                    continue;
                }
                let cl = closer(c, d);
                if cl > 0 {
                    pop!(K::NodeDEnd, p, p + cl);
                    continue;
                }
                if c != b'}' {
                    let mut e = p + 1;
                    while e < n && !matches!(b[e], b')' | b']' | b'(' | b'}') {
                        e += 1;
                    }
                    push!(K::NodeDescr, p, e);
                    p = e;
                } else {
                    let e = dot_end(t, p);
                    push!(K::NodeDescr, p, e);
                    p = e;
                }
            }
            S::NStr => {
                if c == b'"' {
                    pop!(K::StringEnd, p, p + 1);
                } else {
                    let e = t[p..].find('"').map_or(n, |x| p + x);
                    push!(K::NodeDescr, p, e);
                    p = e;
                }
            }
            S::NStr2 => {
                if c != b'`' && c != b'"' {
                    let mut e = p + 1;
                    while e < n && b[e] != b'`' && b[e] != b'"' {
                        e += 1;
                    }
                    push!(K::NodeDescr, p, e);
                    p = e;
                } else if c == b'`' && b.get(p + 1) == Some(&b'"') {
                    pop!(K::MdStringEnd, p, p + 2);
                } else {
                    return Err("Lexical error: a lone quote or backtick in a markdown string.".into());
                }
            }
            S::Icon => {
                if c == b')' {
                    pop!(K::IconEnd, p, p + 1);
                } else {
                    let e = t[p..].find(')').map_or(n, |x| p + x);
                    push!(K::Icon, p, e);
                    p = e;
                }
            }
            S::Class => {
                if !is_line_end_at(t, p) {
                    let e = dot_end(t, p);
                    pop!(K::Class, p, e);
                } else if c == b'\n' {
                    pop!(K::ClassEnd, p, p + 1);
                } else {
                    return Err("Lexical error: a line separator after `:::`.".into());
                }
            }
            S::ShapeData => {
                if c == b'"' {
                    begin!(K::ShapeDataQuote, p, p + 1, S::ShapeDataStr);
                } else if c == b'}' {
                    pop!(K::ShapeDataEnd, p, p + 1);
                } else if c == b'^' {
                    return Err("Lexical error: `^` in shape data.".into());
                } else {
                    let mut e = p + 1;
                    while e < n && !matches!(b[e], b'}' | b'^' | b'"') {
                        e += 1;
                    }
                    push!(K::ShapeData, p, e);
                    p = e;
                }
            }
            S::ShapeDataStr => {
                if c == b'"' {
                    pop!(K::ShapeDataQuote, p, p + 1);
                } else {
                    let e = t[p..].find('"').map_or(n, |x| p + x);
                    push!(K::ShapeDataStr, p, e);
                    p = e;
                }
            }
        }
    }
    if state == S::Initial {
        push!(K::Eof, n, n);
    }
    Ok(out)
}
