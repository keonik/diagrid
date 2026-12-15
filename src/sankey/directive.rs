//! `%%{name: args}%%` directives as Mermaid 13 finds and reads them (`core/src/preprocess`): each
//! one ends at the first `}%%` after it, a bare word is a string argument and anything else is
//! JSON (with `'` and `"` the same quote). Scanning goes on after a directive's end, so a
//! directive nested in another one's text is not read. The diagram's config is the front matter's
//! `config` and then each `init` directive's argument.

use serde_json::{Map, Value};

use super::json;
use crate::shared::prep::front_matter;
use super::util::merge;
use crate::shared::yaml::is_js_space;

pub(crate) struct Directive {
    pub start: usize,
    pub end: usize,
    /// `init` or `initialize`
    pub init: bool,
    pub args: Option<Value>,
}

fn spaces(s: &str, mut i: usize) -> usize {
    while let Some(c) = s[i..].chars().next() {
        if !is_js_space(c) {
            break;
        }
        i += c.len_utf8();
    }
    i
}

fn word_end(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
        i += 1;
    }
    i
}

fn read(src: &str, open: usize, close: Option<usize>) -> Option<Directive> {
    let name_start = spaces(src, open + 3);
    let name_end = word_end(src, name_start);
    if name_end == name_start {
        return None;
    }
    let mut a = spaces(src, name_end);
    if src.as_bytes().get(a) == Some(&b':') {
        a = spaces(src, a + 1);
    }
    let (mut b, end) = match close {
        Some(c) => (c, c + 3),
        None => {
            let mut b = word_end(src, a);
            if b == a {
                b = src[b..].find(['\u{2028}', '\u{2029}']).map_or(src.len(), |x| b + x);
            }
            (b, spaces(src, b))
        }
    };
    let name = &src[name_start..name_end];
    let mut d = Directive { start: open, end, init: matches!(name, "init" | "initialize"), args: None };
    while b > a && src[..b].chars().next_back().is_some_and(is_js_space) {
        b -= src[..b].chars().next_back().map_or(1, char::len_utf8);
    }
    if b <= a {
        return Some(d);
    }
    if word_end(src, a) == b {
        d.args = Some(Value::String(src[a..b].to_string()));
    } else {
        d.args = json::read(&src[a..b]);
    }
    Some(d)
}

/// every directive in `src` from `from` on
pub(crate) fn scan(src: &str, from: usize, out: &mut Vec<Directive>) {
    let mut close: Option<usize> = Some(0);
    let mut closed_search_failed = false;
    let mut at = src[from..].find("%%{").map(|x| from + x);
    while let Some(open) = at {
        if !closed_search_failed && close.is_none_or(|c| c < open + 3) {
            close = src[open + 3..].find("}%%").map(|x| open + 3 + x);
            if close.is_none() {
                closed_search_failed = true;
            }
        }
        let d = read(src, open, if closed_search_failed { None } else { close });
        let next = match &d {
            Some(d) => d.end,
            None => open + 3,
        };
        if let Some(d) = d {
            out.push(d);
        }
        at = src.get(next..).and_then(|r| r.find("%%{")).map(|x| next + x);
    }
}

/// every directive above the front matter and in the body, in source order, and the front
/// matter (its value, and where the body starts)
pub(crate) fn directives(src: &str) -> (Vec<Directive>, Option<Value>, usize) {
    let Ok((body_start, _, fm, fence_start)) = front_matter(src) else { return (Vec::new(), None, 0) };
    let mut out = Vec::new();
    // directives above the fence: whole lines `^\s*%%\{.*`
    let region = &src[..fence_start];
    let mut idx = 0;
    while idx < region.len() {
        // the next line start from `idx` where blanks lead to `%%{`
        let mut ls = idx;
        let mut found = None;
        loop {
            let j = spaces(region, ls);
            if region[j..].starts_with("%%{") {
                found = Some((ls, j));
                break;
            }
            match region[ls..].find(['\n', '\r', '\u{2028}', '\u{2029}']) {
                Some(p) => ls += p + region[ls + p..].chars().next().map_or(1, char::len_utf8),
                None => break,
            }
        }
        let Some((at, j)) = found else { break };
        let line_end = region[j..].find(['\n', '\r', '\u{2028}', '\u{2029}']).map_or(region.len(), |p| j + p);
        scan(&src[..line_end], at, &mut out);
        idx = line_end;
    }
    scan(src, body_start, &mut out);
    (out, fm, body_start)
}

/// the section `name` of the diagram's config: the front matter's `config` first, then each
/// `init` directive's, deeply merged (Mermaid's resolved config); empty when it sets none
pub(crate) fn config_section(src: &str, name: &str) -> Map<String, Value> {
    let mut out = Map::new();
    if !src.contains(name) {
        return out;
    }
    let (dirs, fm, _) = directives(src);
    if let Some(Value::Object(s)) = fm.as_ref().and_then(|v| v.get("config")).and_then(|c| c.get(name)) {
        merge(&mut out, s);
    }
    for d in &dirs {
        if d.init {
            if let Some(Value::Object(s)) = d.args.as_ref().and_then(|a| a.get(name)) {
                merge(&mut out, s);
            }
        }
    }
    out
}

/// the offset where the diagram text starts: after the front matter, the directives, `%%` comment
/// lines and blanks
fn diagram_start(src: &str, dirs: &[Directive], body_start: usize) -> usize {
    let skip = |mut i: usize| -> usize {
        loop {
            i = spaces(src, i);
            let at_directive = dirs.iter().any(|d| d.start == i);
            if !src[i..].starts_with("%%") || (src[i..].starts_with("%%{") && at_directive) {
                return i;
            }
            match src[i..].find('\n') {
                None => return src.len(),
                Some(p) => i += p,
            }
        }
    };
    let mut i = skip(body_start);
    for d in dirs {
        if d.end <= i {
            continue;
        }
        if d.start > i {
            break;
        }
        i = skip(d.end);
    }
    i
}

/// the text from `start` with the directives cut out and each `%%` comment cut from its line, as
/// Mermaid's detection sees it (a comment on the last line, with no line break after it, stays)
fn detect_text(src: &str, start: usize, dirs: &[Directive]) -> String {
    let mut text = String::with_capacity(src.len() - start);
    let mut at = start;
    for d in dirs {
        if d.end <= at {
            continue;
        }
        text.push_str(&src[at..d.start.max(at)]);
        at = d.end;
    }
    text.push_str(&src[at..]);
    let mut out = String::new();
    let mut from = 0;
    let mut c = text.find("%%");
    while let Some(ci) = c {
        let eol = text[ci..].find('\n').map(|x| ci + x);
        let Some(eol) = eol else { break };
        let line = text[..ci].rfind('\n').map_or(0, |x| x + 1);
        out.push_str(&text[from..line]);
        out.push_str(text[line..ci].trim_end_matches(is_js_space));
        from = eol;
        c = text[from..].find("%%").map(|x| from + x);
    }
    if from == 0 {
        return text;
    }
    out.push_str(&text[from..]);
    out
}

/// Mermaid's detection: `test` on the diagram's text from where it starts, and when that holds a
/// `%%`, on the same text with its comments cut
pub(crate) fn detect(src: &str, test: impl Fn(&str) -> bool) -> bool {
    let (dirs, _, body_start) = directives(src);
    let start = diagram_start(src, &dirs, body_start);
    let body = &src[start..];
    // Mermaid's pseudo-diagram for a `---` that front matter did not take: always an error
    if body.trim_start_matches(is_js_space).starts_with("---") {
        return false;
    }
    test(body) || (body.contains("%%") && test(&detect_text(src, start, &dirs)))
}

/// `/^\s*keyword/`
pub(crate) fn detect_plain(src: &str, keyword: &str) -> bool {
    detect(src, |t| t.trim_start_matches(is_js_space).starts_with(keyword))
}
