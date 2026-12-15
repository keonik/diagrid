//! Value conversion as Mermaid ran it: `#name;` codes, Langium's string converter and the
//! converters of `title`, `accTitle` and `accDescr`.

use super::yaml::is_js_space;

const PH_OPEN: &str = "ﬂ°";
const PH_OPEN_DIGITS: &str = "ﬂ°°";
const PH_CLOSE: &str = "¶ß";

pub(crate) const ENTITIES: [(&str, &str); 70] = [
    ("amp", "&"),
    ("lt", "<"),
    ("gt", ">"),
    ("quot", "\""),
    ("nbsp", "\u{a0}"),
    ("shy", "\u{ad}"),
    ("copy", "©"),
    ("reg", "®"),
    ("deg", "°"),
    ("plusmn", "±"),
    ("times", "×"),
    ("divide", "÷"),
    ("middot", "·"),
    ("sect", "§"),
    ("para", "¶"),
    ("pound", "£"),
    ("yen", "¥"),
    ("cent", "¢"),
    ("laquo", "«"),
    ("raquo", "»"),
    ("apos", "\'"),
    ("trade", "™"),
    ("bull", "•"),
    ("hellip", "…"),
    ("ndash", "–"),
    ("mdash", "—"),
    ("lsquo", "‘"),
    ("rsquo", "’"),
    ("ldquo", "“"),
    ("rdquo", "”"),
    ("euro", "€"),
    ("larr", "←"),
    ("rarr", "→"),
    ("uarr", "↑"),
    ("darr", "↓"),
    ("harr", "↔"),
    ("rArr", "⇒"),
    ("lArr", "⇐"),
    ("hArr", "⇔"),
    ("ne", "≠"),
    ("le", "≤"),
    ("ge", "≥"),
    ("infin", "∞"),
    ("check", "✓"),
    ("hearts", "♥"),
    ("colon", ":"),
    ("semi", ";"),
    ("vert", "|"),
    ("verbar", "|"),
    ("lpar", "("),
    ("rpar", ")"),
    ("lsqb", "["),
    ("rsqb", "]"),
    ("lcub", "{"),
    ("rcub", "}"),
    ("num", "#"),
    ("excl", "!"),
    ("quest", "?"),
    ("commat", "@"),
    ("equals", "="),
    ("plus", "+"),
    ("comma", ","),
    ("period", "."),
    ("sol", "/"),
    ("bsol", "\\"),
    ("grave", "`"),
    ("lowbar", "_"),
    ("percnt", "%"),
    ("dollar", "$"),
    ("ast", "*"),
];

fn named(name: &str) -> Option<&'static str> {
    ENTITIES.iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

/// the names HTML also reads without a `;`
fn legacy(name: &str) -> Option<&'static str> {
    ENTITIES[..20].iter().find(|(n, _)| *n == name).map(|(_, v)| *v)
}

fn numeric(code: Option<u64>) -> char {
    match code {
        Some(c) if c > 0 && c <= 0x10ffff && !(0xd800..=0xdfff).contains(&c) => char::from_u32(c as u32).unwrap_or('\u{fffd}'),
        _ => '\u{fffd}',
    }
}

/// core's `entityAt` on the reference at the start of `s`: the text and the length it replaces
fn entity_at(s: &str) -> Option<(String, usize)> {
    let b = s.as_bytes();
    if b.first() != Some(&b'&') {
        return None;
    }
    let mut j = 1;
    if b.get(j) == Some(&b'#') {
        j += 1;
        let hex = matches!(b.get(j), Some(b'x' | b'X'));
        let start = if hex { j + 1 } else { j };
        let mut e = start;
        while e < b.len() && (if hex { b[e].is_ascii_hexdigit() } else { b[e].is_ascii_digit() }) {
            e += 1;
        }
        if e == start {
            return None;
        }
        let code = u64::from_str_radix(&s[start..e], if hex { 16 } else { 10 }).ok();
        if b.get(e) == Some(&b';') {
            e += 1;
        }
        return Some((numeric(code).to_string(), e));
    }
    if !b.get(j).is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut e = j;
    while e < b.len() && b[e].is_ascii_alphanumeric() {
        e += 1;
    }
    let name = &s[j..e];
    let semi = b.get(e) == Some(&b';');
    let len = e - 0 + semi as usize;
    if semi {
        if let Some(v) = named(name) {
            return Some((v.to_string(), len));
        }
    }
    for n in (2..=name.len()).rev() {
        if let Some(v) = legacy(&name[..n]) {
            return Some((v.to_string(), n + 1));
        }
    }
    None
}

/// `#name;` as Mermaid drew it: `&#123;` or `&name;`, or `#name;` where the name cannot be decoded
fn entity_ref(name: &str) -> String {
    let numeric = !name.is_empty() && name.bytes().all(|c| c.is_ascii_digit());
    let r = if numeric { format!("&#{name};") } else { format!("&{name};") };
    if numeric || entity_at(&r).is_some() { r } else { format!("#{name};") }
}

/// one placeholder at the start of `s`: the name (or digits), whether numeric, and its length
fn placeholder(s: &str) -> Option<(&str, bool, usize)> {
    let (rest, numeric, open) = if let Some(r) = s.strip_prefix(PH_OPEN_DIGITS) { (r, true, PH_OPEN_DIGITS.len()) } else if let Some(r) = s.strip_prefix(PH_OPEN) { (r, false, PH_OPEN.len()) } else { return None };
    let mut j = 0;
    let b = rest.as_bytes();
    while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_') {
        j += 1;
    }
    if j == 0 || !rest[j..].starts_with(PH_CLOSE) {
        return None;
    }
    Some((&rest[..j], numeric, open + j + PH_CLOSE.len()))
}

/// the text as Mermaid's lexer read it: `#name;` codes as character references
pub(crate) fn cook(raw: &str) -> String {
    if !raw.contains('ﬂ') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i..].starts_with('ﬂ') {
            if let Some((name, numeric, len)) = placeholder(&raw[i..]) {
                out.push_str(&if numeric { format!("&#{name};") } else { entity_ref(name) });
                i += len;
                continue;
            }
        }
        let c = raw[i..].chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// the text as Mermaid drew it: the codes written as their characters (an `&name;` the author
/// wrote stays as written)
pub(crate) fn display(raw: &str) -> String {
    if !raw.contains('ﬂ') {
        return raw.to_string();
    }
    let mut out = String::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        if raw[i..].starts_with('ﬂ') {
            if let Some((name, numeric, len)) = placeholder(&raw[i..]) {
                let r = if numeric { format!("&#{name};") } else { entity_ref(name) };
                match entity_at(&r) {
                    Some((v, used)) => {
                        out.push_str(&v);
                        out.push_str(&r[used..]);
                    }
                    None => out.push_str(&r),
                }
                i += len;
                continue;
            }
        }
        let c = raw[i..].chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(|c: char| is_js_space(c))
}

const fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// the text between the quotes of `image`, with each `\x` read as Langium's converter does
pub(crate) fn unquote(image: &str) -> String {
    let mut chars = image.chars();
    chars.next();
    chars.next_back();
    let body = chars.as_str();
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
            Some('b') => out.push('\u{8}'),
            Some('f') => out.push('\u{c}'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some('v') => out.push('\u{b}'),
            Some('0') => out.push('\0'),
            Some(e) => out.push(e),
            None => {}
        }
    }
    out
}

fn collapse_blanks(s: &str, min: usize) -> String {
    let mut out = String::with_capacity(s.len());
    let mut run = String::new();
    for c in s.chars() {
        if c == ' ' || c == '\t' {
            run.push(c);
        } else {
            flush(&mut out, &mut run, min);
            out.push(c);
        }
    }
    flush(&mut out, &mut run, min);
    out
}

fn flush(out: &mut String, run: &mut String, min: usize) {
    if run.chars().count() >= min {
        out.push(' ');
    } else {
        out.push_str(run);
    }
    run.clear();
}

fn one_line(text: &str) -> String {
    collapse_blanks(js_trim(text), 2)
}

pub(crate) fn title_value(image: &str) -> String {
    let at = image.find("title").map_or(0, |i| i + 5);
    one_line(&image[at..])
}

pub(crate) fn acc_title_value(image: &str) -> String {
    let from = image.find("accTitle").unwrap_or(0);
    let at = image[from..].find(':').map_or(image.len(), |i| from + i + 1);
    one_line(&image[at..])
}

pub(crate) fn acc_descr_value(image: &str) -> String {
    let mut j = image.find("accDescr").map_or(0, |i| i + 8);
    let b = image.as_bytes();
    while j < b.len() && (b[j] == b' ' || b[j] == b'\t') {
        j += 1;
    }
    if b.get(j) == Some(&b':') {
        return one_line(&image[j + 1..]);
    }
    let open = image[j..].find('{').map_or(j, |i| j + i + 1);
    let close = image.rfind('}').unwrap_or(image.len());
    let body = if close >= open { &image[open..close] } else { "" };
    let s = drop_line_ends(&drop_line_starts(body));
    let s = collapse_blanks(&s, 2);
    // `[\n\r]{2,}` as one line break
    let mut out = String::with_capacity(s.len());
    let mut run = 0;
    for c in s.chars() {
        if c == '\n' || c == '\r' {
            if run == 0 {
                out.push(c);
            } else if run == 1 {
                out.pop();
                out.push('\n');
            }
            run += 1;
        } else {
            run = 0;
            out.push(c);
        }
    }
    out
}

/// `.replace(/^\s*\/gm, '')`
fn drop_line_starts(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        let t = rest.trim_start_matches(is_js_space);
        match t.find(is_line_end) {
            None => {
                out.push_str(t);
                return out;
            }
            Some(p) => {
                let l = t[p..].chars().next().map_or(1, |c| c.len_utf8());
                out.push_str(&t[..p + l]);
                rest = &t[p + l..];
            }
        }
    }
}

/// `.replace(/\s+$/gm, '')`: in each whitespace run, the part before its last line end goes
fn drop_line_ends(text: &str) -> String {
    let mut out = String::new();
    let cs: Vec<(usize, char)> = text.char_indices().collect();
    let n = cs.len();
    let mut i = 0;
    while i < n {
        let from = i;
        while i < n && !is_js_space(cs[i].1) {
            i += 1;
        }
        out.extend(cs[from..i].iter().map(|x| x.1));
        let a = i;
        while i < n && is_js_space(cs[i].1) {
            i += 1;
        }
        if i == n {
            break;
        }
        // last line end after the run's first character
        let mut last = a;
        let mut k = i;
        while k > a + 1 {
            k -= 1;
            if is_line_end(cs[k].1) {
                last = k;
                break;
            }
        }
        out.extend(cs[last..i].iter().map(|x| x.1));
    }
    out
}

/// a number as JavaScript writes it
pub(crate) fn js_num(v: f64) -> String {
    if v.fract() == 0.0 && v.abs() < 1e21 {
        format!("{}", v as i128)
    } else {
        format!("{v}")
    }
}
