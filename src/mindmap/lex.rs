//! The mindmap lexer: the start conditions and rule order of Mermaid 12's `mindmap.jison`, as
//! Mermaid 13's shared indentation-tree lexer keeps them. The first rule that matches wins (no
//! longest match), keywords ignore ASCII case, and the text is what `prep` made of the source.
//!
//! The text jison matches without returning a token (`:::`, `::icon(`, the `)` after an icon, the
//! quotes of a string, a line break after a bare `:::`) gives no token here either.

use crate::shared::yaml::is_js_space;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum K {
    Mindmap,
    /// a blank line, or a comment `%%` that is left, with the blanks and line breaks before it
    SpaceLine,
    /// the indent before a node
    SpaceList,
    NodeId,
    DStart,
    Descr,
    DEnd,
    Icon,
    Class,
    /// a run of line breaks
    Nl,
    /// jison's `EOF`: at the end, outside a shape
    Eof,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub kind: K,
    pub start: usize,
    pub end: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum S {
    Initial,
    Node,
    NStr,
    NStr2,
    Icon,
    Class,
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// the end of the JS whitespace run at `p`
fn spaces(t: &str, p: usize) -> usize {
    let mut e = p;
    for c in t[p..].chars() {
        if !is_js_space(c) {
            break;
        }
        e += c.len_utf8();
    }
    e
}

/// the end of `.*` at `p`
fn dot_end(t: &str, p: usize) -> usize {
    t[p..].find(is_line_end).map_or(t.len(), |i| p + i)
}

/// the length of the shape opener at the start of `s` (`-)`, `(-`, `))`, `)`, `((`, `{{`, `(`, `[`), or 0
fn opener(s: &[u8]) -> usize {
    let d = s.get(1).copied();
    match s[0] {
        b'-' => (d == Some(b')')) as usize * 2,
        b'(' => {
            if d == Some(b'-') || d == Some(b'(') {
                2
            } else {
                1
            }
        }
        b')' => {
            if d == Some(b')') {
                2
            } else {
                1
            }
        }
        b'{' => (d == Some(b'{')) as usize * 2,
        b'[' => 1,
        _ => 0,
    }
}

/// the length of the shape closer at the start of `s` (`))`, `)`, `]`, `}}`, `(-`, `-)`, `((`, `(`), or 0
fn closer(s: &[u8]) -> usize {
    let d = s.get(1).copied();
    match s[0] {
        b')' => {
            if d == Some(b')') {
                2
            } else {
                1
            }
        }
        b']' => 1,
        b'}' => (d == Some(b'}')) as usize * 2,
        b'(' => {
            if d == Some(b'-') || d == Some(b'(') {
                2
            } else {
                1
            }
        }
        b'-' => (d == Some(b')')) as usize * 2,
        _ => 0,
    }
}

fn starts_ci(t: &str, p: usize, lit: &str) -> bool {
    t.as_bytes().get(p..p + lit.len()).is_some_and(|b| b.eq_ignore_ascii_case(lit.as_bytes()))
}

/// Lex `t` (the prepared text). A character jison has no rule for is an error.
pub(crate) fn lex(t: &str) -> Result<Vec<Tok>, String> {
    let b = t.as_bytes();
    let n = t.len();
    let mut out: Vec<Tok> = Vec::with_capacity(n / 6 + 4);
    let mut p = 0;
    let mut state = S::Initial;
    let mut stack: Vec<S> = Vec::new();
    // trim: leading blanks went in prep already
    macro_rules! emit {
        ($k:expr, $s:expr, $e:expr) => {{
            out.push(Tok { kind: $k, start: $s, end: $e });
        }};
    }
    let err = |p: usize| -> String { format!("Lexical error at offset {p}: unrecognized text") };
    while p < n {
        match state {
            S::Initial => {
                let c = t[p..].chars().next().unwrap();
                let sp = is_js_space(c);
                let bb = if sp { spaces(t, p) } else { p };
                // `\s*%%.*`
                if b.get(bb) == Some(&b'%') && b.get(bb + 1) == Some(&b'%') {
                    let e = dot_end(t, bb + 2);
                    emit!(K::SpaceLine, p, e);
                    p = e;
                    continue;
                }
                if c.is_ascii() && c.to_ascii_lowercase() == 'm' && starts_ci(t, p, "mindmap") && !b.get(p + 7).is_some_and(|&x| is_word(x as char)) {
                    emit!(K::Mindmap, p, p + 7);
                    p += 7;
                    continue;
                }
                if c == ':' {
                    if b.get(p + 1) == Some(&b':') && b.get(p + 2) == Some(&b':') {
                        stack.push(S::Initial);
                        state = S::Class;
                        p += 3;
                        continue;
                    }
                    if starts_ci(t, p, "::icon(") {
                        stack.push(S::Initial);
                        state = S::Icon;
                        p += 7;
                        continue;
                    }
                }
                if sp {
                    // `[\s]+[\n]`: back from the end of the run to its last line break
                    let mut l = bb - 1;
                    while l > p && b[l] != b'\n' {
                        l -= 1;
                    }
                    if l > p {
                        emit!(K::SpaceLine, p, l + 1);
                        p = l + 1;
                        continue;
                    }
                    if c == '\n' {
                        let mut e = p + 1;
                        while b.get(e) == Some(&b'\n') {
                            e += 1;
                        }
                        emit!(K::Nl, p, e);
                        p = e;
                        continue;
                    }
                    emit!(K::SpaceList, p, bb);
                    p = bb;
                    continue;
                }
                let o = opener(&b[p..]);
                if o > 0 {
                    emit!(K::DStart, p, p + o);
                    stack.push(S::Initial);
                    state = S::Node;
                    p += o;
                    continue;
                }
                // NODE_ID `[^\(\[\n\)\{\}]+`
                let mut e = p;
                while e < n && !matches!(b[e], b'(' | b'[' | b'\n' | b')' | b'{' | b'}') {
                    e += 1;
                }
                if e > p {
                    emit!(K::NodeId, p, e);
                    p = e;
                } else {
                    return Err(err(p));
                }
            }
            S::Node => {
                let c = b[p];
                if c == b'"' {
                    if b.get(p + 1) == Some(&b'`') {
                        stack.push(S::Node);
                        state = S::NStr2;
                        p += 2;
                    } else {
                        stack.push(S::Node);
                        state = S::NStr;
                        p += 1;
                    }
                    continue;
                }
                let cl = closer(&b[p..]);
                if cl > 0 {
                    emit!(K::DEnd, p, p + cl);
                    state = stack.pop().unwrap_or(S::Initial);
                    p += cl;
                    continue;
                }
                if c != b'}' {
                    let mut e = p + 1;
                    while e < n && !matches!(b[e], b')' | b']' | b'(' | b'}') {
                        e += 1;
                    }
                    emit!(K::Descr, p, e);
                    p = e;
                } else {
                    let e = dot_end(t, p);
                    emit!(K::Descr, p, e);
                    p = e;
                }
            }
            S::NStr => {
                if b[p] == b'"' {
                    state = stack.pop().unwrap_or(S::Initial);
                    p += 1;
                } else {
                    let e = t[p..].find('"').map_or(n, |i| p + i);
                    emit!(K::Descr, p, e);
                    p = e;
                }
            }
            S::NStr2 => {
                let c = b[p];
                if c != b'`' && c != b'"' {
                    let mut e = p + 1;
                    while e < n && b[e] != b'`' && b[e] != b'"' {
                        e += 1;
                    }
                    emit!(K::Descr, p, e);
                    p = e;
                } else if c == b'`' && b.get(p + 1) == Some(&b'"') {
                    state = stack.pop().unwrap_or(S::Initial);
                    p += 2;
                } else {
                    return Err(err(p));
                }
            }
            S::Icon => {
                if b[p] == b')' {
                    state = stack.pop().unwrap_or(S::Initial);
                    p += 1;
                } else {
                    let e = t[p..].find(')').map_or(n, |i| p + i);
                    emit!(K::Icon, p, e);
                    p = e;
                }
            }
            S::Class => {
                let c = t[p..].chars().next().unwrap();
                if !is_line_end(c) {
                    let e = dot_end(t, p);
                    emit!(K::Class, p, e);
                    state = stack.pop().unwrap_or(S::Initial);
                    p = e;
                } else if c == '\n' {
                    state = stack.pop().unwrap_or(S::Initial);
                    p += 1;
                } else {
                    // U+2028, U+2029 or CR: neither `.` nor `\n` matches
                    return Err(err(p));
                }
            }
        }
    }
    // at the end jison tries the rules once more on the empty input: only INITIAL's `<<EOF>>` matches
    if state == S::Initial {
        out.push(Tok { kind: K::Eof, start: n, end: n });
    }
    Ok(out)
}
