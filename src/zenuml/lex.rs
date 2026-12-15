//! The ZenUML lexer: the token rules of Mermaid 13's `diagram-zenuml` lexer, in one pass with no
//! backtracking. Whitespace and `%%` comments, directives and `/* */` comments leave no token. A
//! `:` outside parentheses starts a line of async message text; a `title` at the start of a line
//! starts a line of title text; inside parentheses all white space (line breaks too) is skipped.

use std::collections::HashMap;

use super::letters::LETTERS;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum K {
    /// the end of the text; also, as in Mermaid, a word that is a property of every JS object
    Eof,
    Newline,
    /// text no rule matched
    Error,
    Header,
    Title,
    TitleText,
    AccTitle,
    AccDescr,
    ZenComment,
    Divider,
    Stereotype,
    Wrapper,
    Annotator,
    Color,
    As,
    Group,
    New,
    Return,
    If,
    Else,
    While,
    For,
    ForEach,
    Loop,
    Opt,
    Par,
    Try,
    Catch,
    Finally,
    Critical,
    Section,
    Ref,
    Modifier,
    Literal,
    ReturnArrow,
    Arrow,
    Op,
    Equals,
    LBrace,
    RBrace,
    LParen,
    RParen,
    Dot,
    Comma,
    Colon,
    Semi,
    AsyncText,
    String,
    Number,
    Ident,
}

#[derive(Clone, Copy, Debug)]
pub struct Tok {
    pub k: K,
    pub s: usize,
    pub e: usize,
}

/// the words Mermaid's lexer looks up in a plain JS object, so that the properties every object
/// has answer too: the answer is not a token kind, and stored as one it reads as the end of the
/// text. Everything after such a word is lost.
pub fn is_object_property(w: &str) -> bool {
    matches!(w, "constructor" | "__defineGetter__" | "__defineSetter__" | "hasOwnProperty" | "__lookupGetter__" | "__lookupSetter__" | "isPrototypeOf" | "propertyIsEnumerable" | "toString" | "valueOf" | "__proto__" | "toLocaleString")
}

fn keyword(w: &str) -> Option<K> {
    Some(match w {
        "zenuml" => K::Header,
        "as" => K::As,
        "group" => K::Group,
        "new" => K::New,
        "return" => K::Return,
        "if" => K::If,
        "else" => K::Else,
        "while" => K::While,
        "for" => K::For,
        "forEach" | "foreach" => K::ForEach,
        "loop" => K::Loop,
        "opt" => K::Opt,
        "par" => K::Par,
        "try" => K::Try,
        "catch" => K::Catch,
        "finally" => K::Finally,
        "critical" => K::Critical,
        "section" | "frame" => K::Section,
        "ref" => K::Ref,
        "const" | "readonly" | "static" | "await" => K::Modifier,
        "true" | "false" | "null" | "nil" => K::Literal,
        _ => return None,
    })
}

fn unicode_letter(c: char) -> bool {
    let c = c as u32;
    if !(0xaa..=0xffdc).contains(&c) {
        return false;
    }
    LETTERS.binary_search_by(|&(lo, hi)| if c < lo { std::cmp::Ordering::Greater } else if c > hi { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }).is_ok()
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_' || c == '$' || (!c.is_ascii() && unicode_letter(c))
}

fn is_ident_part(c: char) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

fn is_annotator_part(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

fn is_blank(b: u8) -> bool {
    b == b' ' || b == b'\t'
}

fn is_paren_space(b: u8) -> bool {
    matches!(b, b' ' | b'\t' | b'\n' | b'\r')
}

#[derive(Clone, Copy, PartialEq)]
enum LineMode {
    TitleText,
    AsyncMsg,
}

struct Lexer<'a> {
    src: &'a str,
    b: &'a [u8],
    out: Vec<Tok>,
    paren: usize,
    brace: usize,
    line_mode: Option<LineMode>,
    at_line_start: bool,
    directives: &'a HashMap<usize, usize>,
}

fn line_end(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i] != b'\n' && b[i] != b'\r' {
        i += 1;
    }
    i
}

fn newline_at(b: &[u8], i: usize) -> usize {
    match b.get(i) {
        Some(b'\n') => 1,
        Some(b'\r') => 1 + usize::from(b.get(i + 1) == Some(&b'\n')),
        _ => 0,
    }
}

impl<'a> Lexer<'a> {
    fn at(&self, i: usize) -> u8 {
        self.b.get(i).copied().unwrap_or(0)
    }

    fn char_at(&self, i: usize) -> Option<char> {
        self.src.get(i..).and_then(|r| r.chars().next())
    }

    fn push(&mut self, k: K, s: usize, e: usize) -> usize {
        self.out.push(Tok { k, s, e });
        e
    }

    fn ident_end(&self, i: usize) -> usize {
        let mut j = i;
        while j < self.b.len() {
            let Some(c) = self.char_at(j) else { break };
            if is_ident_part(c) {
                j += c.len_utf8();
            } else if c == '-' && self.char_at(j + 1).is_some_and(is_ident_part) {
                j += 1;
            } else {
                break;
            }
        }
        j
    }

    fn scan_string_end(&self, open: usize) -> usize {
        let b = self.b;
        let mut pos = open + 1;
        while pos < b.len() {
            match b[pos] {
                b'\n' | b'\r' => return pos,
                b'\\' => {
                    if matches!(b.get(pos + 1), Some(b'\n' | b'\r')) {
                        return pos + 1;
                    }
                    pos += 1;
                }
                b'"' => {
                    if pos > open + 1 && b.get(pos + 1) == Some(&b'"') {
                        pos += 1;
                    } else {
                        return pos + 1;
                    }
                }
                _ => {}
            }
            pos += 1;
        }
        b.len()
    }

    fn comment_or_line_end(&self, i: usize) -> usize {
        let stop = line_end(self.b, i);
        match self.src[i.min(stop)..stop].find("%%") {
            Some(p) => i + p,
            None => stop,
        }
    }

    fn accessibility_end(&self, i: usize, descr: bool) -> Option<usize> {
        let mut j = i;
        while is_blank(self.at(j)) {
            j += 1;
        }
        match self.at(j) {
            b':' => Some(self.comment_or_line_end(j + 1)),
            b'{' if descr => Some(self.src[j + 1..].find('}').map_or(self.b.len(), |p| j + 1 + p + 1)),
            _ => None,
        }
    }

    fn stereotype_end(&self, i: usize) -> Option<usize> {
        let stop = line_end(self.b, i);
        let mut j = i + 2;
        while j < stop {
            if self.at(j) == b'>' && self.at(j + 1) == b'>' {
                return (j > i + 2).then_some(j + 2);
            }
            j += 1;
        }
        None
    }

    fn color_end(&self, i: usize) -> Option<usize> {
        let mut hex_end = i + 1;
        while self.at(hex_end).is_ascii_hexdigit() {
            hex_end += 1;
        }
        let hex_len = hex_end - (i + 1);
        if (3..=8).contains(&hex_len) && !self.char_at(hex_end).is_some_and(is_ident_part) {
            return Some(hex_end);
        }
        let mut name_end = i + 1;
        while self.at(name_end).is_ascii_alphabetic() {
            name_end += 1;
        }
        (name_end > i + 1 && !self.char_at(name_end).is_some_and(is_ident_part)).then_some(name_end)
    }

    fn is_title_line(&self, end: usize) -> bool {
        if !is_blank(self.at(end)) {
            return false;
        }
        let mut next = end;
        while is_blank(self.at(next)) {
            next += 1;
        }
        if next >= self.b.len() {
            return false;
        }
        let c = self.at(next);
        if matches!(c, b'\n' | b'\r' | b'=' | b'.' | b'(' | b':') {
            return false;
        }
        if c != b'-' {
            return true;
        }
        let after = self.at(next + 1);
        after != b'>' && after != b'-'
    }

    fn async_text_end(&self, i: usize) -> usize {
        let stop = line_end(self.b, i);
        if self.brace == 0 {
            return stop;
        }
        let (mut j, mut inner) = (i, 0usize);
        while j < stop {
            match self.at(j) {
                b'{' => inner += 1,
                b'}' => {
                    if inner == 0 {
                        break;
                    }
                    inner -= 1;
                }
                _ => {}
            }
            j += 1;
        }
        while j > i && is_blank(self.at(j - 1)) {
            j -= 1;
        }
        j
    }

    fn step(&mut self, pos: usize) -> usize {
        let ch = self.b[pos];
        if let Some(mode) = self.line_mode {
            return self.step_line_mode(pos, ch, mode);
        }
        // white space
        if self.paren > 0 {
            if is_paren_space(ch) {
                let mut j = pos;
                while j < self.b.len() && is_paren_space(self.b[j]) {
                    j += 1;
                }
                return j;
            }
        } else if is_blank(ch) {
            let mut j = pos;
            while j < self.b.len() && is_blank(self.b[j]) {
                j += 1;
            }
            return j;
        } else {
            let nl = newline_at(self.b, pos);
            if nl > 0 {
                self.at_line_start = true;
                return self.push(K::Newline, pos, pos + nl);
            }
        }
        let line_start = self.at_line_start;
        self.at_line_start = false;
        self.step_code(pos, ch, line_start)
    }

    fn step_line_mode(&mut self, pos: usize, ch: u8, mode: LineMode) -> usize {
        let nl = newline_at(self.b, pos);
        if nl > 0 {
            self.line_mode = None;
            self.at_line_start = true;
            return self.push(K::Newline, pos, pos + nl);
        }
        if is_blank(ch) {
            let mut j = pos;
            while is_blank(self.at(j)) {
                j += 1;
            }
            return j;
        }
        if mode == LineMode::AsyncMsg && ch == b'}' && self.brace > 0 {
            self.line_mode = None;
            self.brace -= 1;
            return self.push(K::RBrace, pos, pos + 1);
        }
        self.line_mode = None;
        if mode == LineMode::TitleText {
            let e = line_end(self.b, pos);
            self.push(K::TitleText, pos, e)
        } else {
            let e = self.async_text_end(pos);
            self.push(K::AsyncText, pos, e)
        }
    }

    fn step_code(&mut self, pos: usize, ch: u8, line_start: bool) -> usize {
        let b = self.b;
        let next = self.at(pos + 1);
        // comments and directives
        if ch == b'%' && next == b'%' {
            return match self.directives.get(&pos) {
                Some(&e) => e,
                None => line_end(b, pos),
            };
        }
        if ch == b'/' {
            if next == b'/' {
                let e = line_end(b, pos);
                return self.push(K::ZenComment, pos, e);
            }
            if next == b'*' {
                return self.src[pos + 2..].find("*/").map_or(b.len(), |p| pos + 2 + p + 2);
            }
        }
        // special prefixes
        match ch {
            b'=' if line_start && self.paren == 0 && next == b'=' => {
                let e = line_end(b, pos);
                return self.push(K::Divider, pos, e);
            }
            b'<' if next == b'<' => {
                if let Some(e) = self.stereotype_end(pos) {
                    return self.push(K::Stereotype, pos, e);
                }
            }
            b'@' if next.is_ascii_alphabetic() || next == b'_' => {
                let mut e = pos + 1;
                while e < b.len() && is_annotator_part(b[e]) {
                    e += 1;
                }
                let word = self.src[pos..e].to_ascii_lowercase();
                let k = if matches!(word.as_str(), "@startuml" | "@enduml" | "@startzenuml" | "@endzenuml") { K::Wrapper } else { K::Annotator };
                return self.push(k, pos, e);
            }
            b'#' => {
                if let Some(e) = self.color_end(pos) {
                    return self.push(K::Color, pos, e);
                }
            }
            _ => {}
        }
        // punctuation and operators
        if ch == b'-' && next == b'-' && self.at(pos + 2) == b'>' {
            return self.push(K::ReturnArrow, pos, pos + 3);
        }
        if ch == b'-' && next == b'>' {
            return self.push(K::Arrow, pos, pos + 2);
        }
        if matches!((ch, next), (b'=', b'=') | (b'!', b'=') | (b'<', b'=') | (b'>', b'=') | (b'&', b'&') | (b'|', b'|')) {
            return self.push(K::Op, pos, pos + 2);
        }
        match ch {
            b'.' => return self.push(K::Dot, pos, pos + 1),
            b',' => return self.push(K::Comma, pos, pos + 1),
            b';' => return self.push(K::Semi, pos, pos + 1),
            b'=' => return self.push(K::Equals, pos, pos + 1),
            b'<' | b'>' | b'!' | b'+' | b'-' | b'*' | b'/' | b'%' => return self.push(K::Op, pos, pos + 1),
            b'{' => {
                self.brace += 1;
                return self.push(K::LBrace, pos, pos + 1);
            }
            b'}' => {
                self.brace = self.brace.saturating_sub(1);
                return self.push(K::RBrace, pos, pos + 1);
            }
            b'(' => {
                self.paren += 1;
                return self.push(K::LParen, pos, pos + 1);
            }
            b')' => {
                self.paren = self.paren.saturating_sub(1);
                return self.push(K::RParen, pos, pos + 1);
            }
            b':' => {
                if self.paren == 0 {
                    self.line_mode = Some(LineMode::AsyncMsg);
                }
                return self.push(K::Colon, pos, pos + 1);
            }
            b'"' => {
                let e = self.scan_string_end(pos);
                return self.push(K::String, pos, e);
            }
            _ => {}
        }
        if ch.is_ascii_digit() {
            let mut d = pos;
            while self.at(d).is_ascii_digit() {
                d += 1;
            }
            if self.char_at(d).is_some_and(is_ident_start) {
                let e = self.ident_end(d);
                return self.push(K::Ident, pos, e);
            }
            if self.at(d) == b'.' && self.at(d + 1).is_ascii_digit() {
                let mut e = d + 1;
                while self.at(e).is_ascii_digit() {
                    e += 1;
                }
                return self.push(K::Number, pos, e);
            }
            return self.push(K::Number, pos, d);
        }
        let c = self.char_at(pos).unwrap_or('\0');
        if is_ident_start(c) {
            return self.scan_word(pos, line_start);
        }
        self.push(K::Error, pos, pos + c.len_utf8().max(1))
    }

    fn scan_word(&mut self, pos: usize, line_start: bool) -> usize {
        let end = self.ident_end(pos);
        let word = &self.src[pos..end];
        if self.paren == 0 {
            if word == "accTitle" || word == "accDescr" {
                if let Some(stop) = self.accessibility_end(end, word == "accDescr") {
                    return self.push(if word == "accTitle" { K::AccTitle } else { K::AccDescr }, pos, stop);
                }
            }
            if line_start && word == "title" && self.is_title_line(end) {
                self.line_mode = Some(LineMode::TitleText);
                return self.push(K::Title, pos, end);
            }
        }
        let k = if is_object_property(word) { K::Eof } else { keyword(word).unwrap_or(K::Ident) };
        self.push(k, pos, end)
    }
}

/// the tokens of `src[from..]`; `directives` maps the start of each `%%{...}%%` to its end. The
/// last token is the real end of the text.
pub fn lex(src: &str, from: usize, directives: &HashMap<usize, usize>) -> Vec<Tok> {
    let mut l = Lexer { src, b: src.as_bytes(), out: Vec::with_capacity((src.len() - from) / 4 + 8), paren: 0, brace: 0, line_mode: None, at_line_start: true, directives };
    let mut i = from;
    while i < src.len() {
        let e = l.step(i);
        i = e.max(i + 1);
    }
    l.out.push(Tok { k: K::Eof, s: src.len(), e: src.len() });
    l.out
}
