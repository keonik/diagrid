//! What Mermaid does to a diagram's text before its lexer sees it: front matter, CRLF, tag
//! quotes, `%%{}%%` directives, `%%` comment lines, the `;` dropped from `style … #…;` lines,
//! the leading blanks and the line break appended. A port of Mermaid 13's `preprocess` and
//! `source-view` (the text its lexer reads is the source with the removed spans cut out).

use std::borrow::Cow;

use super::yaml::{self, is_js_space};

pub(crate) struct Prepared {
    /// the text to lex, with the appended line break
    pub text: String,
    /// the front matter's `title`
    pub title: Option<String>,
    /// piecewise-linear map from offsets in `text` to offsets in the source: `(text, source)`
    /// breakpoints in order; the appended line break is at the end of the source
    map: Vec<(usize, usize)>,
    /// length of `text` without the appended line break
    len: usize,
    /// where the text after the front matter starts in the source
    pub body_start: usize,
    src_len: usize,
}

impl Prepared {
    /// the source offset of the byte at `i` of `text`
    pub fn source(&self, i: usize) -> usize {
        if i >= self.len {
            return self.src_len;
        }
        let k = self.map.partition_point(|&(t, _)| t <= i);
        let (t, s) = self.map[k.saturating_sub(1)];
        s + (i - t)
    }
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
/// the front matter is unreadable: Mermaid's code, its message and the offset it points at
pub(crate) struct PrepError {
    pub code: &'static str,
    pub message: String,
    pub at: usize,
}

fn front_matter(src: &str) -> Result<(usize, Option<String>, Option<serde_json::Value>, usize), PrepError> {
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
        let value = yaml::parse_at(text, indent).map_err(|(e, at)| PrepError { code: "YAML_SYNTAX", message: format!("Invalid YAML: {e}"), at: yaml_start + at })?;
        let title = value.as_object().and_then(|m| m.get("title")).filter(|t| yaml::js_truthy(t)).map(yaml::js_string);
        return Ok((body_start, title, Some(value), line_start));
    }
    if let Some(u) = unindented {
        return Ok((next_line(src, line_end(src, u)), None, None, line_start));
    }
    Err(PrepError { code: "UNCLOSED_FRONT_MATTER", message: "The front matter is never closed.".into(), at: src.len() })
}


// ---------------------------------------------------------------------------------------------
// the rewrites, each as a list of edits so that the offsets can be mapped back to the source

struct Buf {
    text: String,
    map: Vec<(usize, usize)>,
}

impl Buf {
    fn src_at(&self, i: usize) -> usize {
        let k = self.map.partition_point(|&(t, _)| t <= i);
        let (t, s) = self.map[k.saturating_sub(1)];
        s + (i - t)
    }

    /// apply `edits` (sorted, not overlapping): delete `[a, b)` or replace it with a string
    fn apply(&mut self, edits: &[(usize, usize, Cow<'static, str>)]) {
        if edits.is_empty() {
            return;
        }
        let mut out = String::with_capacity(self.text.len());
        let mut map = Vec::with_capacity(self.map.len() + edits.len() * 2);
        let mut at = 0usize;
        let push_kept = |out: &mut String, map: &mut Vec<(usize, usize)>, this: &Buf, a: usize, b: usize| {
            if a >= b {
                return;
            }
            let n = out.len();
            map.push((n, this.src_at(a)));
            let k = this.map.partition_point(|&(t, _)| t <= a);
            for &(t, s) in &this.map[k..] {
                if t >= b {
                    break;
                }
                map.push((n + t - a, s));
            }
            out.push_str(&this.text[a..b]);
        };
        for (a, b, r) in edits {
            push_kept(&mut out, &mut map, self, at, *a);
            if !r.is_empty() {
                map.push((out.len(), self.src_at(*a)));
                out.push_str(r);
            }
            at = *b;
        }
        let end = self.text.len();
        push_kept(&mut out, &mut map, self, at, end);
        if map.is_empty() {
            map.push((0, self.src_at(0)));
        }
        self.text = out;
        self.map = map;
    }
}

type Edits = Vec<(usize, usize, Cow<'static, str>)>;

fn crlf_edits(text: &str) -> Edits {
    let b = text.as_bytes();
    let mut e = Vec::new();
    for (i, &c) in b.iter().enumerate() {
        if c == b'\r' {
            if b.get(i + 1) == Some(&b'\n') {
                e.push((i, i + 1, Cow::Borrowed("")));
            } else {
                e.push((i, i + 1, Cow::Borrowed("\n")));
            }
        }
    }
    e
}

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

fn directive_edits(text: &str) -> Edits {
    let mut e = Vec::new();
    if !text.contains("%%{") {
        return e;
    }
    let mut i = 0;
    while let Some(p) = text[i..].find("%%{") {
        let at = i + p;
        match directive_end(text, at) {
            None => i = at + 3,
            Some(end) => {
                e.push((at, end.min(text.len()), Cow::Borrowed("")));
                i = end.min(text.len());
            }
        }
    }
    e
}

/// `^\s*%%(?!{)[^\n]+\n?` on every line, removed
fn comment_edits(text: &str) -> Edits {
    let mut e = Vec::new();
    if !text.contains("%%") {
        return e;
    }
    let b = text.as_bytes();
    let mut i = 0; // start of a line
    loop {
        let j = spaces(text, i);
        if b.get(j) == Some(&b'%') && b.get(j + 1) == Some(&b'%') && b.get(j + 2) != Some(&b'{') {
            let k = b[j + 2..].iter().position(|&c| c == b'\n').map_or(b.len(), |p| j + 2 + p);
            if k > j + 2 {
                let done = if k < b.len() { k + 1 } else { k };
                e.push((i, done, Cow::Borrowed("")));
                i = done;
                if i >= b.len() {
                    break;
                }
                continue;
            }
        }
        match text[j.max(i)..].find(['\n', '\r', '\u{2028}', '\u{2029}']) {
            Some(p) => {
                let at = j.max(i) + p;
                i = at + char_at(text, at).unwrap().len_utf8();
            }
            None => break,
        }
    }
    e
}

fn style_edits(text: &str) -> Edits {
    let mut e = Vec::new();
    if !text.contains(';') || !(text.contains("style") || text.contains("classDef")) {
        return e;
    }
    let mut ls = 0;
    loop {
        let le = text[ls..].find(['\n', '\r', '\u{2028}', '\u{2029}']).map_or(text.len(), |p| ls + p);
        let line = &text[ls..le];
        if line.contains(';') && (line.contains("style") || line.contains("classDef")) {
            let chars: Vec<char> = line.chars().collect();
            let mut drops: Vec<usize> = Vec::new();
            // both words are tried on the line as it was after the first drop
            let mut cur = chars.clone();
            let mut idx: Vec<usize> = (0..chars.len()).collect();
            for word in ["style", "classDef"] {
                if let Some(m) = style_semicolon(&cur, word) {
                    drops.push(idx[m]);
                    cur.remove(m);
                    idx.remove(m);
                }
            }
            drops.sort_unstable();
            for d in drops {
                let off: usize = chars[..d].iter().map(|c| c.len_utf8()).sum();
                e.push((ls + off, ls + off + chars[d].len_utf8(), Cow::Borrowed("")));
            }
        }
        if le >= text.len() {
            break;
        }
        ls = le + char_at(text, le).unwrap().len_utf8();
    }
    e
}

pub(crate) fn prepare(src: &str) -> Result<Prepared, PrepError> {
    let (body_start, title, _fm, _fence) = front_matter(src)?;
    let body = &src[body_start..];
    let mut buf = Buf { text: body.to_string(), map: vec![(0, body_start)] };
    // 1. CRLF and CR read as LF; `="x"` inside a tag becomes `='x'`
    if body.contains('\r') {
        let e = crlf_edits(&buf.text);
        buf.apply(&e);
    }
    if let Cow::Owned(t) = tag_quotes(&buf.text) {
        buf.text = t;
    }
    // 2. directives, then whole-line comments
    let e = directive_edits(&buf.text);
    buf.apply(&e);
    let e = comment_edits(&buf.text);
    buf.apply(&e);
    // 3. `style …:…#…;` loses its last `;`, then entities become placeholders
    let e = style_edits(&buf.text);
    buf.apply(&e);
    // 4. leading blanks trimmed, a line break appended
    let lead = spaces(&buf.text, 0);
    if lead > 0 {
        buf.apply(&[(0, lead, Cow::Borrowed(""))]);
    }
    let len = buf.text.len();
    buf.text.push('\n');
    Ok(Prepared { text: buf.text, title, map: buf.map, len, body_start, src_len: src.len() })
}

/// Whether Mermaid's detector sees a Wardley map: v12's `detectType` took the text after the
/// front matter, removed directives (`%%{name…}%%`) and then every `\s*%%.*\n`, and tested
/// `/^\s*wardley-beta/i`.
pub(crate) fn detects(src: &str, body_start: usize) -> bool {
    let body = &src[body_start..];
    let mut buf = Buf { text: body.to_string(), map: vec![(0, 0)] };
    if body.contains('\r') {
        let e = crlf_edits(&buf.text);
        buf.apply(&e);
    }
    let e = directive_edits(&buf.text);
    buf.apply(&e);
    let t = &buf.text;
    if !t.contains("%%") {
        return starts_wardley(t);
    }
    // `\s*%%.*\n`, globally: a comment to the end of its line, with the blanks before it
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    let mut from = 0;
    while let Some(p) = t[i..].find("%%") {
        let at = i + p;
        // the end of the line: `.` stops at a line or paragraph separator, which then fails
        let eol = t[at..].find(['\n', '\r', '\u{2028}', '\u{2029}']).map(|x| x + at);
        match eol {
            Some(e) if t.as_bytes()[e] == b'\n' => {
                // the whitespace run before the `%%`
                let mut start = at;
                for (k, c) in t[from..at].char_indices().rev() {
                    if super::yaml::is_js_space(c) {
                        start = from + k;
                    } else {
                        break;
                    }
                }
                out.push_str(&t[from..start]);
                from = e + 1;
                i = from;
            }
            _ => i = at + 2,
        }
    }
    out.push_str(&t[from..]);
    starts_wardley(&out)
}

fn starts_wardley(t: &str) -> bool {
    let i = spaces(t, 0);
    t.as_bytes().get(i..i + 12).is_some_and(|h| h.eq_ignore_ascii_case(b"wardley-beta"))
}
