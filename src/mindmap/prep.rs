//! What Mermaid does to a diagram's text before its lexer sees it: front matter, CRLF, tag
//! quotes, `%%{}%%` directives, `%%` comment lines, the `;` dropped from `style … #…;` lines,
//! `#name;` entities turned into placeholders, the leading blanks and the line break appended. A port of Mermaid 13's `preprocess` and
//! `source-view` (the text its lexer reads is the source with the removed spans cut out).

use std::borrow::Cow;

use super::yaml::{self, is_js_space};

/// a private-use character standing for a removed span right after `"``, so that the lexer's
/// markdown test can tell a gap there from none (see [`Prepared::holes`])
const HOLE: char = '\u{F8FD}';

pub(crate) struct Prepared {
    /// where the diagram keyword is in the source: after the front matter, directives, `%%`
    /// comment lines and blanks (Mermaid's `diagramStart`, on the text as written)
    pub start: usize,
    /// the same on the body with its directives cut out (a keyword may be split by one)
    pub cut_start: Option<usize>,
    pub cut_body: String,
    /// where a removed directive or dropped `;` sat right after a `"`` (only with `prepare_marked`)
    pub holes: Vec<usize>,
    /// the text to lex, with the appended line break
    pub text: String,
    /// the front matter's `title`
    pub title: Option<String>,
}

fn char_at(s: &str, i: usize) -> Option<char> {
    s.get(i..).and_then(|r| r.chars().next())
}

fn is_word_b(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// end of the JS whitespace run starting at `i`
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
            match char_at(s, i) {
                Some(c) if is_js_space(c) => i += c.len_utf8(),
                _ => break,
            }
        }
    }
    i
}

fn word_end(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() && is_word_b(b[i]) {
        i += 1;
    }
    i
}

// ---------------------------------------------------------------------------------------------
// front matter

fn hspace(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() {
        if b[i] < 0x80 {
            if b[i] != b'\n' && b[i] != b'\r' && matches!(b[i], b' ' | 9..=13) {
                i += 1;
            } else {
                break;
            }
        } else {
            match char_at(s, i) {
                Some(c) if is_js_space(c) => i += c.len_utf8(),
                _ => break,
            }
        }
    }
    i
}

fn line_end(s: &str, from: usize) -> usize {
    s.as_bytes()[from..].iter().position(|&b| b == b'\n' || b == b'\r').map_or(s.len(), |p| from + p)
}

fn newline_len(s: &str, at: usize) -> usize {
    match s.as_bytes().get(at) {
        Some(b'\n') => 1,
        Some(b'\r') => {
            if s.as_bytes().get(at + 1) == Some(&b'\n') {
                2
            } else {
                1
            }
        }
        _ => 0,
    }
}

fn next_line(s: &str, at: usize) -> usize {
    at + newline_len(s, at)
}

fn is_fence(s: &str, start: usize, end: usize, indent: &str) -> bool {
    if !s[start..].starts_with(indent) {
        return false;
    }
    let dash = start + indent.len();
    s[dash..].starts_with("---") && hspace(s, dash + 3) == end
}

fn skippable_line(s: &str, start: usize) -> Option<usize> {
    let first = hspace(s, start);
    let end = line_end(s, first);
    if end >= s.len() {
        return None;
    }
    if end > first {
        if !s[first..].starts_with("%%") {
            return None;
        }
        if s.as_bytes().get(first + 2) == Some(&b'{') {
            let close = s[first + 3..].find("}%%").map(|c| c + first + 3)?;
            if close >= end || hspace(s, close + 3) != end {
                return None;
            }
        }
    }
    Some(next_line(s, end))
}

/// the offset where the diagram text starts and the front matter's title
fn front_matter(src: &str) -> Result<(usize, Option<String>, Option<serde_json::Value>, usize), String> {
    if !src.contains("---") {
        return Ok((0, None, None, 0));
    }
    let mut line_start = if src.starts_with('\u{feff}') { 3 } else { 0 };
    while let Some(next) = skippable_line(src, line_start) {
        line_start = next;
    }
    let dash = hspace(src, line_start);
    let open_end = line_end(src, dash);
    let indent = &src[line_start..dash];
    if !is_fence(src, line_start, open_end, indent) {
        return Ok((0, None, None, 0));
    }
    let yaml_start = next_line(src, open_end);
    let mut closer = None;
    let mut unindented = None;
    let mut at = yaml_start;
    while at < src.len() {
        let end = line_end(src, at);
        if is_fence(src, at, end, indent) {
            closer = Some(at);
            if at != yaml_start {
                break;
            }
        } else if unindented.is_none() && !indent.is_empty() && is_fence(src, at, end, "") {
            unindented = Some(at);
        }
        at = next_line(src, end);
    }
    if let Some(closer) = closer {
        let body_start = next_line(src, line_end(src, closer));
        let mut end = closer;
        if end > yaml_start && src.as_bytes()[end - 1] == b'\n' {
            end -= 1;
        }
        if end > yaml_start && src.as_bytes()[end - 1] == b'\r' {
            end -= 1;
        }
        let text = &src[yaml_start..end.max(yaml_start)];
        let value = yaml::parse(text, indent).map_err(|e| format!("Invalid YAML: {e}"))?;
        let title = value.as_object().and_then(|m| m.get("title")).filter(|t| yaml::js_truthy(t)).map(yaml::js_string);
        return Ok((body_start, title, Some(value), line_start));
    }
    if let Some(u) = unindented {
        return Ok((next_line(src, line_end(src, u)), None, None, line_start));
    }
    Err("The front matter is never closed.".into())
}

// ---------------------------------------------------------------------------------------------
// the rewrites

fn tag_quotes(text: &str) -> Cow<'_, str> {
    if !text.contains('<') || !text.contains("=\"") {
        return Cow::Borrowed(text);
    }
    let b = text.as_bytes();
    let mut out = String::new();
    let mut done = 0;
    let mut i = 0;
    let mut changed = false;
    while let Some(p) = text[i..].find('<') {
        let lt = i + p;
        i = lt + 1;
        if !b.get(lt + 1).copied().is_some_and(is_word_b) {
            continue;
        }
        let j = word_end(text, lt + 1);
        let Some(close) = text[j..].find('>') else {
            // no `>` anywhere after: no later tag can match either
            break;
        };
        let gt = j + close;
        let attrs = &text[j..gt];
        if attrs.contains("=\"") {
            let ab = attrs.as_bytes();
            let mut k = 0;
            let mut seg = String::new();
            let mut any = false;
            while k < ab.len() {
                if ab[k] == b'=' && ab.get(k + 1) == Some(&b'"') {
                    if let Some(q) = attrs[k + 2..].find('"') {
                        seg.push_str("='");
                        seg.push_str(&attrs[k + 2..k + 2 + q]);
                        seg.push('\'');
                        k += q + 3;
                        any = true;
                        continue;
                    }
                }
                // copy one char
                let ch = char_at(attrs, k).unwrap();
                seg.push(ch);
                k += ch.len_utf8();
            }
            if any {
                out.push_str(&text[done..j]);
                out.push_str(&seg);
                done = gt;
                changed = true;
            }
        }
        i = gt + 1;
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

/// The end of the directive that starts at `at` (`%%{`): one needs a word after the `%%{`, and
/// ends at the first `}%%` after it; with none, it takes the word after its name, or else the
/// text up to a line or paragraph separator (U+2028, U+2029) or the end. None without a name.
fn directive_end(text: &str, at: usize) -> Option<usize> {
    let name_start = spaces(text, at + 3);
    let name_end = word_end(text, name_start);
    if name_end == name_start {
        return None;
    }
    let mut a = spaces(text, name_end);
    if text.as_bytes().get(a) == Some(&b':') {
        a = spaces(text, a + 1);
    }
    Some(match text[at + 3..].find("}%%") {
        Some(c) => at + 3 + c + 3,
        None => {
            let mut b = word_end(text, a);
            if b == a {
                b = text[b..].find(['\u{2028}', '\u{2029}']).map_or(text.len(), |x| b + x);
            }
            spaces(text, b)
        }
    })
}

// ---------------------------------------------------------------------------------------------
// removed spans: a port of Mermaid 13's `source-view` (`holes`, `commentAt`, `cut`). It reads the
// directives, then the `%%` comment lines "as in the text with the directives cut out", with
// helpers that remember where they were (so a line checked after a look-ahead can see a
// directive differently than one checked alone); ported as written, quirks included.

#[derive(Clone, Copy)]
struct Hole {
    start: usize,
    end: usize,
    directive: bool,
}

/// the directives of `text`, as Mermaid's directive scan finds them: from `%%{`, ending at the
/// first `}%%` (see [`directive_end`]), the next search starting at the end of the last one
fn scan_directives(text: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(p) = text[i..].find("%%{") {
        let at = i + p;
        match directive_end(text, at) {
            Some(end) => {
                out.push((at, end));
                i = end.max(at + 3);
            }
            None => i = at + 3,
        }
    }
    out
}

/// `lineEnds`: the first of `chars` at or after `q`, found with a cached search per character
struct LineEnds {
    chars: &'static [u8],
    next: Vec<i64>,
}

impl LineEnds {
    fn new(chars: &'static [u8], ucode: bool) -> Self {
        LineEnds { chars, next: vec![-2; chars.len() + if ucode { 2 } else { 0 }] }
    }

    fn find(&mut self, text: &str, q: usize) -> usize {
        let mut min = text.len();
        let n = self.next.len();
        for k in 0..n {
            let mut at = self.next[k];
            if at != -1 && at < q as i64 {
                let from = q.min(text.len());
                let found = if k < self.chars.len() {
                    text[from..].find(self.chars[k] as char)
                } else {
                    text[from..].find(if k == self.chars.len() { '\u{2028}' } else { '\u{2029}' })
                };
                at = found.map_or(-1, |p| (from + p) as i64);
                self.next[k] = at;
            }
            if at != -1 && (at as usize) < min {
                min = at as usize;
            }
        }
        min
    }
}

/// `outsideDirectives`: line ends found outside the directives
struct Outside {
    d: usize,
}

impl Outside {
    fn find(&mut self, text: &str, le: &mut LineEnds, dirs: &[(usize, usize)], mut q: usize) -> usize {
        if dirs.is_empty() {
            return le.find(text, q);
        }
        loop {
            let e = le.find(text, q);
            while self.d < dirs.len() && dirs[self.d].1 <= e {
                self.d += 1;
            }
            match dirs.get(self.d) {
                Some(r) if r.0 <= e => q = r.1,
                _ => return e,
            }
        }
    }
}

struct Holes<'a> {
    text: &'a str,
    dirs: &'a [(usize, usize)],
    d: usize,
}

impl Holes<'_> {
    /// the directive that starts at `i`, looking forward only
    fn dir_at(&mut self, i: usize) -> Option<(usize, usize)> {
        while self.d < self.dirs.len() && self.dirs[self.d].1 <= i {
            self.d += 1;
        }
        self.dirs.get(self.d).filter(|r| r.0 == i).copied()
    }

    /// `i`, or the first offset after the directives that start there
    fn past(&mut self, mut i: usize) -> usize {
        while let Some(r) = self.dir_at(i) {
            i = r.1;
        }
        i
    }

    fn ch(&self, i: usize) -> Option<char> {
        self.text.get(i..).and_then(|r| r.chars().next())
    }

    /// the offset of the first character after `%%` on the line starting at `q` (skipping blanks
    /// and directives), or none when the line is no comment
    fn comment_at(&mut self, q: usize) -> Option<usize> {
        let mut q = self.past(q);
        while let Some(c) = self.ch(q) {
            if !is_js_space(c) {
                break;
            }
            q = self.past(q + c.len_utf8());
        }
        if self.ch(q) != Some('%') {
            return None;
        }
        let second = self.past(q + 1);
        if self.ch(second) != Some('%') {
            return None;
        }
        let third = self.past(second + 1);
        match self.ch(third) {
            Some(c) if c != '{' && c != '\n' && c != '\r' => Some(third),
            _ => None,
        }
    }
}

/// Mermaid's `diagramStart` in the body: past blanks and `%%` comment lines (a `%%{` that is a
/// directive stays: those are skipped by the caller's loop over the directives)
fn diagram_start(body: &str) -> usize {
    let dirs = scan_directives(body);
    let skip_trivia = |from: usize| -> usize {
        let mut i = from;
        loop {
            while let Some(c) = char_at(body, i) {
                if !is_js_space(c) {
                    break;
                }
                i += c.len_utf8();
            }
            let at_dir = body.as_bytes().get(i + 2) == Some(&b'{') && dirs.iter().any(|d| d.0 == i);
            if !body[i.min(body.len())..].starts_with("%%") || at_dir {
                return i;
            }
            match body[i..].find('\n') {
                Some(p) => i += p,
                None => return body.len(),
            }
        }
    };
    let mut i = skip_trivia(0);
    for &(s, e) in &dirs {
        if e <= i {
            continue;
        }
        if s > i {
            break;
        }
        i = skip_trivia(e);
    }
    i
}

fn skip_cr_lf(text: &str, e: usize, min: usize) -> usize {
    let b = text.as_bytes();
    let mut n = e;
    if b.get(n) == Some(&b'\r') {
        n += 1;
    }
    if b.get(n) == Some(&b'\n') {
        n += 1;
    }
    if n == e { e + if min > 0 { char_at(text, e).map_or(1, |c| c.len_utf8()) } else { 0 } } else { n }
}

/// the directive spans and the comment lines Mermaid removes, sorted by start (they may overlap)
fn holes(text: &str) -> Vec<Hole> {
    let dirs = scan_directives(text);
    if dirs.is_empty() && !text.contains("%%") {
        return Vec::new();
    }
    let mut out: Vec<Hole> = Vec::new();
    let mut h = Holes { text, dirs: &dirs, d: 0 };
    let mut le = LineEnds::new(b"\n\r", false);
    let mut nl = LineEnds::new(b"\n\r", true);
    let (mut od_le, mut od_nl) = (Outside { d: 0 }, Outside { d: 0 });
    let mut ls = 0;
    while ls < text.len() {
        if let Some(third) = h.comment_at(ls) {
            let e = skip_cr_lf(text, od_le.find(text, &mut le, &dirs, third), 0);
            out.push(Hole { start: ls, end: e, directive: false });
            ls = e;
            continue;
        }
        let e = od_nl.find(text, &mut nl, &dirs, ls);
        if e >= text.len() {
            break;
        }
        ls = skip_cr_lf(text, e, 1);
    }
    if dirs.is_empty() {
        return out;
    }
    // the directives no comment swallowed, merged into the comments in source order
    let mut all: Vec<Hole> = Vec::with_capacity(out.len() + dirs.len());
    let mut k = 0;
    for &(rs, re) in &dirs {
        while k < out.len() && out[k].end <= rs {
            all.push(out[k]);
            k += 1;
        }
        if let Some(c) = out.get(k) {
            if c.start <= rs && re <= c.end {
                continue;
            }
            if c.start <= rs {
                all.push(*c);
                k += 1;
            }
        }
        all.push(Hole { start: rs, end: re, directive: true });
    }
    all.extend_from_slice(&out[k..]);
    all
}

/// `text` without the removed spans; with `mark`, a [`HOLE`] stands where a removed directive
/// sits right in or after a `"``
fn cut(text: &str, removed: &[Hole], mark: bool) -> String {
    if removed.is_empty() {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    for h in removed {
        if h.start > at {
            out.push_str(&text[at..h.start]);
        }
        if h.end > at {
            if mark && h.directive {
                let before = out.trim_end_matches(HOLE);
                if before.ends_with("\"`") || (before.ends_with('"') && text[h.end.min(text.len())..].starts_with('`')) {
                    out.push(HOLE);
                }
            }
            at = h.end;
        }
    }
    out.push_str(&text[at.min(text.len())..]);
    out
}

/// on a line with `style…:<non-blanks>#…;` (and then `classDef…`), the last `;` goes
fn drop_style_semicolons(text: &str, mark: bool) -> Cow<'_, str> {
    if !text.contains(';') || !(text.contains("style") || text.contains("classDef")) {
        return Cow::Borrowed(text);
    }
    let mut out = String::new();
    let mut done = 0;
    let mut changed = false;
    let mut ls = 0;
    loop {
        let le = text[ls..].find(['\n', '\r', '\u{2028}', '\u{2029}']).map_or(text.len(), |p| ls + p);
        let line = &text[ls..le];
        if line.contains(';') && (line.contains("style") || line.contains("classDef")) {
            let mut chars: Vec<char> = line.chars().collect();
            let mut drop_any = false;
            for word in ["style", "classDef"] {
                if let Some(m) = style_semicolon(&chars, word) {
                    let before: Vec<char> = chars[..m].iter().rev().filter(|&&c| c != HOLE).take(2).copied().collect();
                    if mark && (before == ['`', '"'] || (before.first() == Some(&'"') && chars.get(m + 1) == Some(&'`'))) {
                        chars[m] = HOLE;
                    } else {
                        chars.remove(m);
                    }
                    drop_any = true;
                }
            }
            if drop_any {
                out.push_str(&text[done..ls]);
                out.extend(chars);
                done = le;
                changed = true;
            }
        }
        if le >= text.len() {
            break;
        }
        ls = le + char_at(text, le).unwrap().len_utf8();
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

fn style_semicolon(l: &[char], word: &str) -> Option<usize> {
    let w: Vec<char> = word.chars().collect();
    let k = (0..l.len().saturating_sub(w.len() - 1)).find(|&k| l[k..k + w.len()] == w[..])?;
    let mut colon = false;
    let mut hash = None;
    for (j, &c) in l.iter().enumerate().skip(k + w.len()) {
        if c == ':' {
            colon = true;
        } else if c == '#' && colon {
            hash = Some(j);
            break;
        } else if is_js_space(c) {
            colon = false;
        }
    }
    let hash = hash?;
    (hash + 1..l.len()).rev().find(|&j| l[j] == ';')
}

fn step<'a>(text: Cow<'a, str>, f: impl for<'b> Fn(&'b str) -> Cow<'b, str>) -> Cow<'a, str> {
    let owned = match f(&text) {
        Cow::Owned(s) => Some(s),
        Cow::Borrowed(_) => None,
    };
    match owned {
        Some(s) => Cow::Owned(s),
        None => text,
    }
}

const PH_OPEN: &str = "ﬂ°";
const PH_OPEN_DIGITS: &str = "ﬂ°°";
const PH_CLOSE: &str = "¶ß";



/// `#name;` -> `ﬂ°name¶ß`, `#123;` -> `ﬂ°°123¶ß`
fn entities_to_placeholders(text: &str) -> Cow<'_, str> {
    if !text.contains('#') {
        return Cow::Borrowed(text);
    }
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len() + 16);
    let mut done = 0;
    let mut changed = false;
    let mut i = 0;
    while let Some(p) = b[i..].iter().position(|&c| c == b'#') {
        let at = i + p;
        let j = word_end(text, at + 1);
        if j > at + 1 && b.get(j) == Some(&b';') {
            out.push_str(&text[done..at]);
            let digits = b[at + 1..j].iter().all(|c| c.is_ascii_digit());
            out.push_str(if digits { PH_OPEN_DIGITS } else { PH_OPEN });
            out.push_str(&text[at + 1..j]);
            out.push_str(PH_CLOSE);
            done = j + 1;
            changed = true;
            i = j + 1;
        } else {
            i = at + 1;
        }
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

#[allow(dead_code)]
pub(crate) fn prepare(src: &str, semis: bool) -> Result<Prepared, String> {
    prepare_inner(src, semis, false)
}

/// [`prepare`], with [`Prepared::holes`] filled in
pub(crate) fn prepare_marked(src: &str, semis: bool) -> Result<Prepared, String> {
    prepare_inner(src, semis, !src.contains(HOLE))
}

fn prepare_inner(src: &str, semis: bool, mark: bool) -> Result<Prepared, String> {
    let (body_start, title, _fm, _fence) = front_matter(src)?;
    let body = &src[body_start..];
    // 1. CRLF and CR read as LF; `="x"` inside a tag becomes `='x'`
    let mut text: Cow<str> = if body.contains('\r') { Cow::Owned(body.replace("\r\n", "\n").replace('\r', "\n")) } else { Cow::Borrowed(body) };
    text = step(text, tag_quotes);
    // 2. directives, then whole-line comments
    text = step(text, |t| {
        let h = holes(t);
        if h.is_empty() { Cow::Borrowed(t) } else { Cow::Owned(cut(t, &h, mark)) }
    });
    // 3. `style …:…#…;` loses its last `;`, then entities become placeholders
    if semis {
        text = step(text, |t| drop_style_semicolons(t, mark));
    }
    text = step(text, entities_to_placeholders);
    // 4. leading blanks trimmed, a line break appended
    let lead = spaces(&text, 0);
    let mut s = String::with_capacity(text.len() - lead + 1);
    s.push_str(&text[lead..]);
    s.push('\n');
    let mut holes = Vec::new();
    if mark && s.contains(HOLE) {
        let mut clean = String::with_capacity(s.len());
        for c in s.chars() {
            if c == HOLE {
                holes.push(clean.len());
            } else {
                clean.push(c);
            }
        }
        s = clean;
    }
    let (cut_body, cut_start) = {
        let dirs = scan_directives(body);
        if dirs.is_empty() {
            (String::new(), None)
        } else {
            let hs: Vec<Hole> = dirs.iter().map(|&(a, b)| Hole { start: a, end: b, directive: true }).collect();
            let t = cut(body, &hs, false);
            let st = diagram_start(&t);
            (t, Some(st))
        }
    };
    Ok(Prepared { text: s, title, holes, start: body_start + diagram_start(body), cut_start, cut_body })
}

// ---------------------------------------------------------------------------------------------
// entities

/// the character references Mermaid decodes; the first 20 are the legacy ones HTML reads even
/// without a `;`
const LEGACY: [&str; 20] = ["amp", "lt", "gt", "quot", "nbsp", "shy", "copy", "reg", "deg", "plusmn", "times", "divide", "middot", "sect", "para", "pound", "yen", "cent", "laquo", "raquo"];
const NAMED: &[&str] = &[
    "apos", "trade", "bull", "hellip", "ndash", "mdash", "lsquo", "rsquo", "ldquo", "rdquo", "euro", "larr", "rarr", "uarr", "darr", "harr", "rArr", "lArr", "hArr", "ne", "le", "ge", "infin", "check", "hearts", "colon", "semi", "vert", "verbar", "lpar", "rpar", "lsqb", "rsqb", "lcub", "rcub", "num", "excl", "quest", "commat", "equals", "plus", "comma", "period", "sol", "bsol", "grave", "lowbar", "percnt", "dollar", "ast",
];

/// whether Mermaid decodes `&name;`: a known name, or a name that starts with a legacy one
fn known_entity(name: &str) -> bool {
    if LEGACY.contains(&name) || NAMED.contains(&name) {
        return true;
    }
    (2..=name.len()).rev().any(|n| name.is_char_boundary(n) && LEGACY.contains(&&name[..n]))
}

/// `ﬂ°name¶ß` back to `&name;` (`#name;` where Mermaid cannot decode the name)
pub(crate) fn decode_placeholders(text: &str) -> Cow<'_, str> {
    if !text.contains('ﬂ') && !text.contains(PH_CLOSE) {
        return Cow::Borrowed(text);
    }
    // `ﬂ°(?!°)(\w+)¶ß` whose name is not an entity goes back to `#name;`
    let mut mid = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(PH_OPEN) {
        mid.push_str(&rest[..at]);
        let after = &rest[at + PH_OPEN.len()..];
        let ab = after.as_bytes();
        let mut j = 0;
        while j < ab.len() && (ab[j].is_ascii_alphanumeric() || ab[j] == b'_') {
            j += 1;
        }
        if !after.starts_with('°') && j > 0 && after[j..].starts_with(PH_CLOSE) && !known_entity(&after[..j]) {
            mid.push('#');
            mid.push_str(&after[..j]);
            mid.push(';');
            rest = &after[j + PH_CLOSE.len()..];
        } else {
            mid.push_str(PH_OPEN);
            rest = after;
        }
    }
    mid.push_str(rest);
    Cow::Owned(mid.replace("ﬂ°°", "&#").replace(PH_OPEN, "&").replace(PH_CLOSE, ";"))
}


/// every Mermaid config the diagram carries, in the order Mermaid applies them: the front
/// matter's `config`, then each `init` directive (above the front matter and in the body).
/// Directives are the non-overlapping matches Mermaid's directive pattern finds, in order.
pub(crate) fn configs(src: &str) -> Vec<serde_json::Value> {
    let Ok((body_start, _, fm, fence_start)) = front_matter(src) else { return Vec::new() };
    let mut out: Vec<serde_json::Value> = fm.as_ref().and_then(|v| v.get("config")).cloned().into_iter().collect();
    if !src.contains("%%{") {
        return out;
    }
    for region in [&src[..fence_start], &src[body_start..]] {
        let mut i = 0;
        while let Some(p) = region[i..].find("%%{") {
            let at = i + p;
            let Some(end) = directive_end(region, at) else {
                i = at + 3;
                continue;
            };
            i = end.max(at + 3);
            let name_start = spaces(region, at + 3);
            let name_end = word_end(region, name_start);
            if !matches!(&region[name_start..name_end], "init" | "initialize") {
                continue;
            }
            let mut a = spaces(region, name_end);
            if region.as_bytes().get(a) == Some(&b':') {
                a = spaces(region, a + 1);
            }
            // an unclosed directive takes what Mermaid's pattern took (see `directive_end`)
            let close = region[at + 3..].find("}%%").map_or(end, |c| c + at + 3);
            if close <= a {
                continue;
            }
            if let Some(v) = super::json::read(region[a..close].trim_matches(is_js_space)) {
                out.push(v);
            }
        }
    }
    out
}
