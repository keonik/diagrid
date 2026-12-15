//! What Mermaid does to an agentflow's text before its lexer sees it (`source.ts`): front matter,
//! CRLF, tag quotes, `%%{}%%` directives, the `;` dropped from `style … #…;` lines and the blanks
//! between a `}` and its line break. Unlike the other diagrams' views it keeps `%%` comment lines
//! and the leading blanks (the lexer reads comments as tokens); only a text over `maxTextSize`
//! (50,000 characters) is read comment-free and trimmed, as Mermaid's `cleaned` text was.

use std::borrow::Cow;

use super::yaml::{self, is_js_space};

pub(crate) struct Prepared {
    /// the text to lex, with the appended line break
    pub text: String,
    /// the front matter's `title`
    pub title: Option<String>,
    /// `flowchart.inheritDir` from the front matter's `config` or an `init` directive
    pub inherit_dir: bool,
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

/// `}[^\S\n]*\n` → `}\n` (the appended line break ends the text), which Mermaid's agentflow
/// parser did before lexing: only the blanks on the `}`'s own line go
fn collapse_braces(text: String) -> String {
    let b = text.as_bytes();
    if !b.contains(&b'}') {
        return text;
    }
    let mut out: Option<String> = None;
    let mut done = 0;
    let mut i = 0;
    while let Some(p) = b[i..].iter().position(|&c| c == b'}') {
        let at = i + p;
        let end = hspace(&text, at + 1);
        i = at + 1;
        if end > at + 1 && (end >= b.len() || b[end] == b'\n') {
            let o = out.get_or_insert_with(|| String::with_capacity(text.len()));
            o.push_str(&text[done..at + 1]);
            done = end;
            i = end;
        }
    }
    match out {
        None => text,
        Some(mut o) => {
            o.push_str(&text[done..]);
            o
        }
    }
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

/// Mermaid's `maxTextSize`: past it the comment-free, trimmed text was lexed
const MAX_TEXT_SIZE: usize = 50_000;

pub(crate) fn prepare(src: &str) -> Result<Prepared, String> {
    let (body_start, title, fm, fence_start) = front_matter(src)?;
    let body = &src[body_start..];
    // 1. CRLF and CR read as LF; `="x"` inside a tag becomes `='x'`
    let mut text: Cow<str> = if body.contains('\r') { Cow::Owned(body.replace("\r\n", "\n").replace('\r', "\n")) } else { Cow::Borrowed(body) };
    text = step(text, tag_quotes);
    // 2. directives; comment lines stay
    text = step(text, remove_directives);
    let long = if text.len() > MAX_TEXT_SIZE { text.encode_utf16().count() > MAX_TEXT_SIZE } else { false };
    if long {
        text = step(text, remove_comments);
    }
    // 3. `style …:…#…;` loses its last `;`
    text = step(text, drop_style_semicolons);
    // 4. a line break appended (and, for a long text, the leading blanks trimmed)
    let lead = if long { spaces(&text, 0) } else { 0 };
    let mut s = String::with_capacity(text.len() - lead + 1);
    s.push_str(&text[lead..]);
    let s = collapse_braces(s);
    let mut s = s;
    s.push('\n');
    let inherit_dir = src.contains("inheritDir") && inherit_dir(src, body_start, fence_start, fm.as_ref());
    Ok(Prepared { text: s, title, inherit_dir })
}

/// every Mermaid config the diagram carries, in the order Mermaid applies them: the front
/// matter's `config`, then each `init` directive (above the front matter and in the body)
pub(crate) fn configs(src: &str) -> Vec<serde_json::Value> {
    let Ok((body_start, _, fm, fence_start)) = front_matter(src) else { return Vec::new() };
    let mut out: Vec<serde_json::Value> = fm.as_ref().and_then(|v| v.get("config")).cloned().into_iter().collect();
    for region in [&src[..fence_start], &src[body_start..]] {
        let mut i = 0;
        while let Some(p) = region[i..].find("%%{") {
            let at = i + p;
            i = at + 3;
            let name_start = spaces(region, at + 3);
            let name_end = word_end(region, name_start);
            if name_end == name_start || !matches!(&region[name_start..name_end], "init" | "initialize") {
                continue;
            }
            let mut a = spaces(region, name_end);
            if region.as_bytes().get(a) == Some(&b':') {
                a = spaces(region, a + 1);
            }
            let Some(close) = region[i..].find("}%%").map(|c| c + i) else { continue };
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

fn truthy_inherit(config: &serde_json::Value) -> Option<bool> {
    let v = config.get("flowchart")?.get("inheritDir")?;
    Some(yaml::js_truthy(v))
}

/// `flowchart.inheritDir`, from the front matter's `config` and then from `init` directives (the
/// ones above the front matter and in the body, in source order; the last one that sets it wins)
fn inherit_dir(src: &str, body_start: usize, fence_start: usize, fm: Option<&serde_json::Value>) -> bool {
    let mut on = fm.and_then(|v| v.get("config")).and_then(truthy_inherit).unwrap_or(false);
    for region in [&src[..fence_start], &src[body_start..]] {
        let mut i = 0;
        while let Some(p) = region[i..].find("%%{") {
            let at = i + p;
            i = at + 3;
            let name_start = spaces(region, at + 3);
            let name_end = word_end(region, name_start);
            if name_end == name_start || !matches!(&region[name_start..name_end], "init" | "initialize") {
                continue;
            }
            let mut a = spaces(region, name_end);
            if region.as_bytes().get(a) == Some(&b':') {
                a = spaces(region, a + 1);
            }
            let Some(close) = region[i..].find("}%%").map(|c| c + i) else { continue };
            if close <= a {
                continue;
            }
            if let Some(v) = super::json::read(region[a..close].trim_matches(is_js_space)) {
                if let Some(b) = truthy_inherit(&v) {
                    on = b;
                }
            }
        }
    }
    on
}

/// Mermaid's detector (`afDetector.ts`) on the text it is handed (front matter, directives and
/// `%%` comment lines removed): `agentflow` or `agentflow-beta`, then a blank, `;` or the end. A
/// diagram that starts with `---` is no diagram at all.
pub(crate) fn detected(text: &str) -> Result<(), String> {
    let mut i = 0;
    loop {
        i = spaces(text, i);
        if text[i..].starts_with("%%") && !text[i..].starts_with("%%{") {
            match text[i..].find('\n') {
                Some(p) => i += p,
                None => {
                    i = text.len();
                    break;
                }
            }
        } else {
            break;
        }
    }
    let rest = &text[i..];
    if rest.starts_with("---") {
        return Err("Diagrams beginning with --- are not valid.".into());
    }
    let after = rest.strip_prefix("agentflow").map(|r| r.strip_prefix("-beta").unwrap_or(r));
    let ok = match after {
        None => false,
        Some(r) => r.is_empty() || r.starts_with(';') || spaces(r, 0) > 0,
    };
    if ok { Ok(()) } else { Err("No diagram type detected: an agentflow starts with `agentflow` or `agentflow-beta`.".into()) }
}
