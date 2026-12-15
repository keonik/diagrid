//! What Mermaid does to a diagram's text before its lexer sees it: front matter, CRLF, tag
//! quotes, `%%{}%%` directives, `%%` comment lines, the `;` dropped from `style … #…;` lines,
//! `#name;` entities turned into placeholders, the leading blanks and the line break appended. A port of Mermaid 13's `preprocess` and
//! `source-view` (the text its lexer reads is the source with the removed spans cut out).

use std::borrow::Cow;

use super::yaml::{self, is_js_space};

pub(crate) struct Prepared {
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

fn remove_directives(text: &str) -> Cow<'_, str> {
    if !text.contains("%%{") {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while let Some(p) = text[i..].find("%%{") {
        let at = i + p;
        out.push_str(&text[i..at]);
        match directive_end(text, at) {
            None => {
                out.push_str("%%{");
                i = at + 3;
            }
            Some(end) => i = end,
        }
    }
    out.push_str(&text[i.min(text.len())..]);
    Cow::Owned(out)
}

/// `^\s*%%(?!{)[^\n]+\n?` on every line, removed
fn remove_comments(text: &str) -> Cow<'_, str> {
    if !text.contains("%%") {
        return Cow::Borrowed(text);
    }
    let b = text.as_bytes();
    let mut out = String::new();
    let mut done = 0;
    let mut changed = false;
    let mut i = 0; // start of a line
    loop {
        // `^\s*%%`: the blank run may include line breaks
        let j = spaces(text, i);
        if b.get(j) == Some(&b'%') && b.get(j + 1) == Some(&b'%') && b.get(j + 2) != Some(&b'{') {
            let k = b[j + 2..].iter().position(|&c| c == b'\n').map_or(b.len(), |p| j + 2 + p);
            if k > j + 2 {
                out.push_str(&text[done..i]);
                done = if k < b.len() { k + 1 } else { k };
                changed = true;
                i = done;
                if i >= b.len() {
                    break;
                }
                continue;
            }
        }
        // the next line start after the blank run (the lines inside it reach the same place)
        match text[j.max(i)..].find(['\n', '\r', '\u{2028}', '\u{2029}']) {
            Some(p) => {
                let at = j.max(i) + p;
                i = at + char_at(text, at).unwrap().len_utf8();
            }
            None => break,
        }
    }
    if !changed {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[done..]);
    Cow::Owned(out)
}

/// on a line with `style…:<non-blanks>#…;` (and then `classDef…`), the last `;` goes
fn drop_style_semicolons(text: &str) -> Cow<'_, str> {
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
                    chars.remove(m);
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

pub(crate) fn prepare(src: &str) -> Result<Prepared, String> {
    let (body_start, title, _fm, _fence) = front_matter(src)?;
    let body = &src[body_start..];
    // 1. CRLF and CR read as LF; `="x"` inside a tag becomes `='x'`
    let mut text: Cow<str> = if body.contains('\r') { Cow::Owned(body.replace("\r\n", "\n").replace('\r', "\n")) } else { Cow::Borrowed(body) };
    text = step(text, tag_quotes);
    // 2. directives, then whole-line comments
    text = step(text, remove_directives);
    text = step(text, remove_comments);
    // 3. `style …:…#…;` loses its last `;`, then entities become placeholders
    text = step(text, drop_style_semicolons);
    text = step(text, entities_to_placeholders);
    // 4. leading blanks trimmed, a line break appended
    let lead = spaces(&text, 0);
    let mut s = String::with_capacity(text.len() - lead + 1);
    s.push_str(&text[lead..]);
    s.push('\n');
    Ok(Prepared { text: s, title })
}

/// What a diagram's own `config` (front matter, then each `%%{init}%%`) says that this diagram
/// draws with: its theme's name and the `ishikawa` section, later settings over earlier ones.
pub(crate) struct Settings {
    pub theme: Option<String>,
    pub ishikawa: serde_json::Map<String, serde_json::Value>,
}

pub(crate) fn settings(src: &str) -> Settings {
    let mut s = Settings { theme: None, ishikawa: Default::default() };
    if !src.contains("theme") && !src.contains("ishikawa") {
        return s;
    }
    let mut take = |v: &serde_json::Value| {
        if let Some(t) = v.get("theme").and_then(|t| t.as_str()) {
            s.theme = Some(t.to_string());
        }
        if let Some(r) = v.get("ishikawa").and_then(|r| r.as_object()) {
            for (k, x) in r {
                s.ishikawa.insert(k.clone(), x.clone());
            }
        }
    };
    let mut body_start = 0;
    if let Ok((start, _, Some(v), _)) = front_matter(src) {
        body_start = start;
        if let Some(c) = v.get("config") {
            take(c);
        }
    }
    // `%%{init: {...}}%%`, `%%{initialize: ...}%%`
    let mut rest = &src[body_start.min(src.len())..];
    while let Some(p) = rest.find("%%{") {
        rest = &rest[p + 3..];
        let Some(end) = rest.find("}%%") else { break };
        let body = rest[..end + 1].trim();
        if let Some(c) = body.find(':') {
            let name = body[..c].trim();
            if name == "init" || name == "initialize" {
                let json = body[c + 1..].trim();
                let parsed = serde_json::from_str::<serde_json::Value>(json).or_else(|_| serde_json::from_str::<serde_json::Value>(&json.replace('\'', "\"")));
                if let Ok(v) = parsed {
                    take(&v);
                }
            }
        }
        rest = &rest[end..];
    }
    s
}

/// Whether Mermaid's detector sees this diagram type: v12's `detectType` took the text after the
/// front matter, removed directives (`%%{name…}%%`) and then every `\s*%%.*\n`, and tested the
/// type's pattern (`test`, which gets that text).
pub(crate) fn detects(src: &str, test: fn(&str) -> bool) -> bool {
    let Ok((body_start, ..)) = front_matter(src) else { return false };
    let body = &src[body_start..];
    if test(&src[diagram_start(src, body_start)..]) {
        return true;
    }
    let mut text: Cow<str> = if body.contains('\r') { Cow::Owned(body.replace("\r\n", "\n").replace('\r', "\n")) } else { Cow::Borrowed(body) };
    text = step(text, remove_directives);
    let t = &text;
    if !t.contains("%%") {
        return test(t);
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
                let mut start = at;
                for (k, c) in t[from..at].char_indices().rev() {
                    if is_js_space(c) {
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
    test(&out)
}

/// Where the diagram text starts as core's `diagramStart` sees it: after blanks and `%%` comment
/// lines (a `%%{` that starts a directive is skipped whole).
fn diagram_start(src: &str, from: usize) -> usize {
    let mut i = from;
    loop {
        i = spaces(src, i);
        if !src[i..].starts_with("%%") {
            return i;
        }
        if src.as_bytes().get(i + 2) == Some(&b'{') {
            if let Some(e) = directive_end(src, i) {
                i = e;
                continue;
            }
        }
        match src[i..].find('\n') {
            Some(p) => i += p,
            None => return src.len(),
        }
    }
}
