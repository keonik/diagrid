//! Value conversion of the shared terminals (`packages/shared/src/parser/common-values.ts`):
//! a quoted string's text, and the values of `title`, `accTitle` and `accDescr`.

use super::yaml::is_js_space;

pub(crate) fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// the text between the quotes of `image`, each `\x` read as a control escape or as `x`
pub(crate) fn string_value(image: &str) -> String {
    let body = &image[1..image.len() - 1];
    if !body.contains('\\') {
        return body.to_string();
    }
    let mut out = String::with_capacity(body.len());
    let mut it = body.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            None => {}
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('v') => out.push('\u{b}'),
            Some('0') => out.push('\0'),
            Some(e) => out.push(e),
        }
    }
    out
}

/// a string as written, quotes included, whose text is in backticks (a markdown string)
pub(crate) fn is_markdown_string(image: &str) -> bool {
    let b = image.as_bytes();
    if b.len() < 4 || !(b[0] == b'"' || b[0] == b'\'') || b[b.len() - 1] != b[0] {
        return false;
    }
    let inner = &image[1..image.len() - 1];
    inner.len() >= 2 && inner.starts_with('`') && inner.ends_with('`') && !inner[1..inner.len() - 1].contains('`')
}

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

/// `t.trim()` then runs of two or more blanks as one space
pub(crate) fn one_line(text: &str) -> String {
    let t = text.trim_matches(is_js_space);
    collapse_blanks(t)
}

fn collapse_blanks(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut run = 0;
    let mut first = ' ';
    for c in t.chars() {
        if is_blank(c) {
            if run == 0 {
                first = c;
            }
            run += 1;
            continue;
        }
        flush(&mut out, run, first);
        run = 0;
        out.push(c);
    }
    flush(&mut out, run, first);
    out
}

fn flush(out: &mut String, run: usize, first: char) {
    match run {
        0 => {}
        1 => out.push(first),
        _ => out.push(' '),
    }
}

/// `title …`: the text after the keyword
pub(crate) fn title_value(image: &str) -> String {
    let i = image.find("title").unwrap_or(0) + 5;
    one_line(&image[i..])
}

pub(crate) fn acc_title_value(image: &str) -> String {
    let a = image.find("accTitle").unwrap_or(0);
    let i = image[a..].find(':').map_or(image.len() - 1, |c| a + c) + 1;
    one_line(&image[i..])
}

/// `accDescr: …` as a title, or `accDescr { … }`: each line trimmed, blank lines dropped
pub(crate) fn acc_descr_value(image: &str) -> String {
    let mut j = image.find("accDescr").unwrap_or(0) + 8;
    let b = image.as_bytes();
    while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
        j += 1;
    }
    if b.get(j) == Some(&b':') {
        return one_line(&image[j + 1..]);
    }
    let open = image[j..].find('{').map_or(j, |p| j + p) + 1;
    let close = image.rfind('}').unwrap_or(image.len());
    let body = if open <= close { &image[open..close] } else { "" };
    let s = drop_line_ends(&drop_line_starts(body));
    let s = collapse_blanks(&s);
    // `[\n\r]{2,}` as one `\n`
    let mut out = String::with_capacity(s.len());
    let mut run = 0;
    let mut first = '\n';
    for c in s.chars() {
        if c == '\n' || c == '\r' {
            if run == 0 {
                first = c;
            }
            run += 1;
            continue;
        }
        match run {
            0 => {}
            1 => out.push(first),
            _ => out.push('\n'),
        }
        run = 0;
        out.push(c);
    }
    match run {
        0 => {}
        1 => out.push(first),
        _ => out.push('\n'),
    }
    out
}

/// `.replace(/^\s*/gm, '')`
fn drop_line_starts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut it = text.char_indices().peekable();
    let n = text.len();
    let mut i = 0;
    loop {
        while let Some(&(k, c)) = it.peek() {
            if is_js_space(c) {
                it.next();
                i = k + c.len_utf8();
            } else {
                break;
            }
        }
        let from = i;
        let mut hit = None;
        while let Some(&(k, c)) = it.peek() {
            it.next();
            i = k + c.len_utf8();
            if is_line_end(c) {
                hit = Some(i);
                break;
            }
        }
        match hit {
            Some(e) => out.push_str(&text[from..e]),
            None => {
                out.push_str(&text[from.min(n)..]);
                return out;
            }
        }
    }
}

/// `.replace(/\s+$/gm, '')`
fn drop_line_ends(text: &str) -> String {
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    let n = cs.len();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < n {
        let from = i;
        while i < n && !is_js_space(cs[i].1) {
            i += 1;
        }
        out.push_str(&text[cs[from].0..cs.get(i).map_or(text.len(), |c| c.0)]);
        let a = i;
        while i < n && is_js_space(cs[i].1) {
            i += 1;
        }
        if i == n && a < n {
            break;
        }
        if a >= n {
            break;
        }
        // keep the run from its last line end after the first character
        let mut keep = a;
        let mut k = i;
        while k > a + 1 {
            k -= 1;
            if is_line_end(cs[k].1) {
                keep = k;
                break;
            }
        }
        out.push_str(&text[cs[keep].0..cs.get(i).map_or(text.len(), |c| c.0)]);
    }
    out
}

/// Mermaid's named character references; the first 20 are HTML's legacy names
const NAMED: &[&str] = &[
    "amp", "lt", "gt", "quot", "nbsp", "shy", "copy", "reg", "deg", "plusmn", "times", "divide", "middot", "sect", "para", "pound", "yen", "cent", "laquo", "raquo", "apos", "trade", "bull", "hellip", "ndash", "mdash", "lsquo", "rsquo", "ldquo", "rdquo", "euro", "larr", "rarr", "uarr", "darr", "harr", "rArr", "lArr", "hArr", "ne", "le", "ge", "infin", "check", "hearts", "colon", "semi", "vert", "verbar", "lpar", "rpar", "lsqb", "rsqb", "lcub", "rcub", "num", "excl", "quest", "commat", "equals", "plus", "comma", "period", "sol", "bsol", "grave", "lowbar", "percnt", "dollar", "ast",
];

fn known_entity(name: &str) -> bool {
    if NAMED[..].contains(&name) {
        return true;
    }
    (2..name.len()).rev().chain(std::iter::once(name.len())).any(|n| n >= 2 && NAMED[..20].contains(&&name[..n]))
}

/// A label as Mermaid's parser sees it: `#name;` is `&name;` when the name is a known
/// reference (`#123;` is always `&#123;`), else it stays as written.
pub(crate) fn cook(s: &str) -> std::borrow::Cow<'_, str> {
    if !s.contains('#') {
        return std::borrow::Cow::Borrowed(s);
    }
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len() + 8);
    let mut done = 0;
    let mut i = 0;
    while let Some(p) = s[i..].find('#') {
        let at = i + p;
        let mut j = at + 1;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
            j += 1;
        }
        if j > at + 1 && b.get(j) == Some(&b';') {
            let name = &s[at + 1..j];
            out.push_str(&s[done..at]);
            if name.bytes().all(|c| c.is_ascii_digit()) {
                out.push_str("&#");
                out.push_str(name);
                out.push(';');
            } else if known_entity(name) {
                out.push('&');
                out.push_str(name);
                out.push(';');
            } else {
                out.push_str(&s[at..=j]);
            }
            done = j + 1;
            i = j + 1;
        } else {
            i = at + 1;
        }
    }
    out.push_str(&s[done..]);
    std::borrow::Cow::Owned(out)
}

/// Undo the entity placeholders: `ﬂ°name¶ß` is `&name;` when the name is a known reference and
/// `#name;` otherwise, `ﬂ°°123¶ß` is `&#123;`
pub(crate) fn decode_placeholders(text: &str) -> std::borrow::Cow<'_, str> {
    if !text.contains('ﬂ') && !text.contains("¶ß") {
        return std::borrow::Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(p) = rest.find("ﬂ°") {
        out.push_str(&rest[..p]);
        let after = &rest[p + "ﬂ°".len()..];
        if let Some(digits) = after.strip_prefix('°') {
            out.push_str("&#");
            rest = digits;
            continue;
        }
        // `ﬂ°(\w+)¶ß` with a name core knows stays a reference; with one it does not, `#name;`
        let n = after.bytes().take_while(|c| c.is_ascii_alphanumeric() || *c == b'_').count();
        if n > 0 && after[n..].starts_with("¶ß") {
            let name = &after[..n];
            if known_entity(name) {
                out.push('&');
                out.push_str(name);
                out.push(';');
            } else {
                out.push('#');
                out.push_str(name);
                out.push(';');
            }
            rest = &after[n + "¶ß".len()..];
        } else {
            out.push('&');
            rest = after;
        }
    }
    out.push_str(rest);
    std::borrow::Cow::Owned(out.replace("¶ß", ";"))
}

/// A number as JavaScript writes it (`String(n)`)
pub(crate) fn js_num(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if v == 0.0 {
        return "0".into();
    }
    // shortest round-trip digits and exponent
    let e = format!("{:e}", v.abs());
    let (mant, exp) = e.split_once('e').unwrap_or((&e, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exp + 1;
    let mut out = String::new();
    if v < 0.0 {
        out.push('-');
    }
    if k <= n && n <= 21 {
        out.push_str(&digits);
        out.extend(std::iter::repeat_n('0', (n - k) as usize));
    } else if 0 < n && n <= 21 {
        out.push_str(&digits[..n as usize]);
        out.push('.');
        out.push_str(&digits[n as usize..]);
    } else if -6 < n && n <= 0 {
        out.push_str("0.");
        out.extend(std::iter::repeat_n('0', (-n) as usize));
        out.push_str(&digits);
    } else {
        out.push_str(&digits[..1]);
        if k > 1 {
            out.push('.');
            out.push_str(&digits[1..]);
        }
        out.push('e');
        out.push(if n - 1 >= 0 { '+' } else { '-' });
        out.push_str(&(n - 1).abs().to_string());
    }
    out
}
