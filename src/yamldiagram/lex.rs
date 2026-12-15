//! The part of the YAML diagram's lexer that decides what is a statement: the header, the
//! `direction`, `classDef`, `class`, `style`, `path@{ view: ... }`, `accTitle` and `accDescr`
//! lines before the YAML body, and where the body starts. It is Mermaid 13's `lexYaml` (its
//! `scanPreambleToHeader` and `scanYamlStatementLines`) over the JSON diagram's statement
//! lexer in its statement-only mode. The YAML body itself is read by [`super::reader`], which
//! needs no token stream: the parser takes nothing from the tokens of the body.

use std::collections::HashMap;

use crate::jsondiagram::lex::{K, Tok, accessibility_end, fold_path_end, is_blank, is_number_char, is_word_char, line_end, newline_at, path_end, quoted_string_end, styles_end, word_end, char_len};

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Direction,
    ClassDef,
    Class,
    Style,
    Styles,
    ClassName,
    Fold,
    FoldEnd,
}

struct Lexer<'a> {
    src: &'a str,
    b: &'a [u8],
    out: Vec<Tok>,
    mode: Option<Mode>,
    directives: &'a HashMap<usize, usize>,
}

impl Lexer<'_> {
    fn push(&mut self, k: K, s: usize, e: usize) -> usize {
        self.out.push(Tok { k, s, e });
        e
    }

    /// read the token at `i`; where it ends
    fn scan(&mut self, i: usize) -> usize {
        let c = self.b[i];
        if self.mode.is_some() {
            return self.statement_token(i, c);
        }
        if is_blank(c) {
            let mut j = i;
            while j < self.b.len() && is_blank(self.b[j]) {
                j += 1;
            }
            return j;
        }
        let nl = newline_at(self.b, i);
        if nl > 0 {
            return self.push(K::Newline, i, i + nl);
        }
        if c == b'%' && self.b.get(i + 1) == Some(&b'%') {
            // a directive or a comment: trivia
            return self.directives.get(&i).copied().unwrap_or_else(|| line_end(self.b, i));
        }
        if let Some(e) = fold_path_end(self.b, i) {
            self.mode = Some(Mode::Fold);
            return self.push(K::FoldPath, i, e);
        }
        self.value(i, c)
    }

    fn statement_token(&mut self, i: usize, c: u8) -> usize {
        let b = self.b;
        let nl = newline_at(b, i);
        if nl > 0 {
            self.mode = None;
            return self.push(K::Newline, i, i + nl);
        }
        if is_blank(c) {
            let mut j = i;
            while j < b.len() && is_blank(b[j]) {
                j += 1;
            }
            return j;
        }
        if c == b'%' && b.get(i + 1) == Some(&b'%') {
            return line_end(b, i);
        }
        let mode = self.mode.unwrap();
        match mode {
            Mode::Direction => {
                let e = word_end(b, i);
                let k = if matches!(&self.src[i..e], "TB" | "TD" | "BT" | "LR" | "RL") { K::DirectionValue } else { K::Error };
                self.push(k, i, e)
            }
            Mode::Fold | Mode::FoldEnd => {
                if mode == Mode::FoldEnd {
                    return self.push(K::Error, i, word_end(b, i));
                }
                self.mode = Some(Mode::FoldEnd);
                let stop = line_end(b, i);
                let close = b[i..stop].iter().position(|&x| x == b'}').map(|p| i + p);
                self.push(K::FoldData, i, close.map_or(stop, |p| p + 1))
            }
            Mode::Styles => {
                let e = styles_end(b, i);
                self.push(K::Styles, i, e)
            }
            Mode::ClassDef => {
                self.mode = Some(Mode::Styles);
                self.push(K::ClassNames, i, word_end(b, i))
            }
            Mode::Class => {
                self.mode = Some(Mode::ClassName);
                self.push(K::Paths, i, path_end(b, i))
            }
            Mode::Style => {
                self.mode = Some(Mode::Styles);
                self.push(K::Path, i, path_end(b, i))
            }
            Mode::ClassName => {
                self.mode = None;
                self.push(K::ClassName, i, word_end(b, i))
            }
        }
    }

    fn value(&mut self, i: usize, c: u8) -> usize {
        let b = self.b;
        match c {
            b'"' => self.push(K::String, i, quoted_string_end(b, i)),
            b'{' => self.push(K::LBrace, i, i + 1),
            b'}' => self.push(K::RBrace, i, i + 1),
            b'[' => self.push(K::LBracket, i, i + 1),
            b']' => self.push(K::RBracket, i, i + 1),
            b':' => self.push(K::Colon, i, i + 1),
            b',' => self.push(K::Comma, i, i + 1),
            c if c.is_ascii_digit() || c == b'-' => {
                let mut j = i;
                while j < b.len() && is_number_char(b[j]) {
                    j += 1;
                }
                self.push(K::Number, i, j)
            }
            c if c.is_ascii_alphabetic() => self.word(i),
            _ => {
                let e = i + char_len(self.src, i);
                self.push(K::Error, i, e)
            }
        }
    }

    fn word(&mut self, i: usize) -> usize {
        let b = self.b;
        let mut end = i;
        while end < b.len() && is_word_char(b[end]) {
            end += 1;
        }
        let k = match &self.src[i..end] {
            "true" => K::True,
            "false" => K::False,
            "null" => K::Null,
            "direction" => K::Direction,
            "TB" | "TD" | "BT" | "LR" | "RL" => K::DirectionValue,
            "classDef" => K::ClassDef,
            "class" => K::Class,
            "style" => K::Style,
            "accTitle" => K::AccTitle,
            "accDescr" => K::AccDescr,
            // `json` and `json-beta` are no statement words in a YAML diagram
            _ => return self.push(K::Error, i, end),
        };
        if k == K::AccTitle || k == K::AccDescr {
            return match accessibility_end(b, end, k == K::AccDescr) {
                Some(e) => self.push(k, i, e),
                None => self.push(K::Error, i, end),
            };
        }
        self.push(k, i, end);
        self.mode = match k {
            K::Direction => Some(Mode::Direction),
            K::ClassDef => Some(Mode::ClassDef),
            K::Class => Some(Mode::Class),
            K::Style => Some(Mode::Style),
            _ => None,
        };
        end
    }

    /// lex to the end of the line, its break included
    fn to_line_end(&mut self, from: usize) -> usize {
        let mut i = from;
        while i < self.src.len() {
            let before = self.out.len();
            let e = self.scan(i);
            let nl = self.out.len() > before && self.out[self.out.len() - 1].k == K::Newline;
            i = e.max(i + 1);
            if nl {
                break;
            }
        }
        i
    }
}

fn wordish(b: &[u8], i: usize) -> bool {
    b.get(i).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_' || *c == b'-')
}

/// the length of the header `yaml(?:-beta)?(?![\w-])` at `i`
fn header_len(b: &[u8], i: usize) -> Option<usize> {
    let rest = &b[i..];
    if rest.starts_with(b"yaml-beta") && !wordish(b, i + 9) {
        return Some(9);
    }
    (rest.starts_with(b"yaml") && !wordish(b, i + 4)).then_some(4)
}

/// whether the text at `i` starts a statement line before a YAML body
fn statement_start(src: &str, i: usize) -> bool {
    let b = src.as_bytes();
    if fold_path_end(b, i).is_some() {
        return true;
    }
    let mut end = i;
    while end < b.len() && is_word_char(b[end]) {
        end += 1;
    }
    let word = &src[i..end];
    let after_blanks = |from: usize| {
        let mut j = from;
        while j < b.len() && is_blank(b[j]) {
            j += 1;
        }
        b.get(j).copied()
    };
    if word == "accTitle" || word == "accDescr" {
        let ch = after_blanks(end);
        return ch == Some(b':') || (word == "accDescr" && ch == Some(b'{'));
    }
    if !matches!(word, "direction" | "classDef" | "class" | "style") {
        return false;
    }
    if end == b.len() || newline_at(b, end) > 0 || src[end..].starts_with("%%") {
        return true;
    }
    if !is_blank(b[end]) {
        return false;
    }
    let ch = after_blanks(end);
    ch != Some(b':') && ch != Some(b'#')
}

/// the tokens of the header and the statements before the YAML body, and where the body
/// starts. `from` is the start of the diagram body (after front matter); `fallback` is the
/// range of the header as the parser read it, which the lexer accepts where its own pattern fails.
pub fn preamble(src: &str, from: usize, directives: &HashMap<usize, usize>, fallback: Option<(usize, usize)>) -> (Vec<Tok>, usize) {
    let b = src.as_bytes();
    let mut l = Lexer { src, b, out: Vec::with_capacity(32), mode: None, directives };
    // up to the header
    let mut i = from;
    let mut after_header = None;
    while i < src.len() {
        let c = b[i];
        if is_blank(c) {
            i += 1;
            continue;
        }
        let nl = newline_at(b, i);
        if nl > 0 {
            l.push(K::Newline, i, i + nl);
            i += nl;
            continue;
        }
        if c == b'%' && b.get(i + 1) == Some(&b'%') {
            i = directives.get(&i).copied().unwrap_or_else(|| line_end(b, i));
            continue;
        }
        if let Some(n) = header_len(b, i) {
            l.push(K::Header, i, i + n);
            after_header = Some(i + n);
            break;
        }
        if let Some((s, e)) = fallback {
            if i == s {
                l.push(K::Header, s, e);
                after_header = Some(e);
                break;
            }
        }
        let e = i + char_len(src, i);
        l.push(K::Error, i, e);
        i = e;
    }
    let Some(h) = after_header else {
        l.push(K::Eof, src.len(), src.len());
        return (l.out, src.len());
    };
    let mut at = l.to_line_end(h);
    // the statement lines
    let mut line_start = at;
    let body_start = loop {
        if line_start >= src.len() {
            break src.len();
        }
        // blanks and directives at the start of the line
        let mut pos = line_start;
        let mut has_directive = false;
        loop {
            while pos < src.len() && is_blank(b[pos]) {
                pos += 1;
            }
            if pos < src.len() && src[pos..].starts_with("%%") {
                if let Some(&d) = directives.get(&pos) {
                    pos = d;
                    has_directive = true;
                    continue;
                }
            }
            break;
        }
        if pos >= src.len() {
            break src.len();
        }
        let nl = newline_at(b, pos);
        if nl > 0 {
            l.push(K::Newline, pos, pos + nl);
            line_start = pos + nl;
            continue;
        }
        if !src[pos..].starts_with("%%") && !statement_start(src, pos) {
            break if has_directive { pos } else { line_start };
        }
        at = l.to_line_end(pos);
        line_start = at;
    };
    l.push(K::Eof, src.len(), src.len());
    (l.out, body_start)
}
