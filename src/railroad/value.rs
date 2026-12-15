//! Value conversion as Mermaid ran it: text as the lexer read it with `#name;` entity codes as
//! `&name;` references (`cook`), the drawn text of names and strings (`display`: the codes
//! decoded, an `&` the author typed kept), and the `title`, `accTitle` and `accDescr` values.

use super::lex::is_space;
use crate::shared::yaml::is_js_space;

pub(crate) const PH_OPEN: char = '\u{FDD1}';
pub(crate) const PH_CLOSE: char = '\u{FDD2}';
/// an `&` the author wrote, held back while the codes are decoded
const TYPED_AMP: char = '\u{FDD0}';

const NAMED: &[(&str, char)] = &[
    ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("nbsp", '\u{a0}'), ("shy", '\u{ad}'),
    ("copy", '©'), ("reg", '®'), ("deg", '°'), ("plusmn", '±'), ("times", '×'), ("divide", '÷'),
    ("middot", '·'), ("sect", '§'), ("para", '¶'), ("pound", '£'), ("yen", '¥'), ("cent", '¢'),
    ("laquo", '«'), ("raquo", '»'),
    ("apos", '\''), ("trade", '™'), ("bull", '•'), ("hellip", '…'), ("ndash", '–'), ("mdash", '—'),
    ("lsquo", '‘'), ("rsquo", '’'), ("ldquo", '“'), ("rdquo", '”'), ("euro", '€'), ("larr", '←'),
    ("rarr", '→'), ("uarr", '↑'), ("darr", '↓'), ("harr", '↔'), ("rArr", '⇒'), ("lArr", '⇐'),
    ("hArr", '⇔'), ("ne", '≠'), ("le", '≤'), ("ge", '≥'), ("infin", '∞'), ("check", '✓'),
    ("hearts", '♥'), ("colon", ':'), ("semi", ';'), ("vert", '|'), ("verbar", '|'), ("lpar", '('),
    ("rpar", ')'), ("lsqb", '['), ("rsqb", ']'), ("lcub", '{'), ("rcub", '}'), ("num", '#'),
    ("excl", '!'), ("quest", '?'), ("commat", '@'), ("equals", '='), ("plus", '+'), ("comma", ','),
    ("period", '.'), ("sol", '/'), ("bsol", '\\'), ("grave", '`'), ("lowbar", '_'), ("percnt", '%'),
    ("dollar", '$'), ("ast", '*'),
];

fn named(name: &str) -> Option<char> {
    NAMED.iter().find(|(n, _)| *n == name).map(|x| x.1)
}

fn legacy(name: &str) -> Option<char> {
    NAMED.iter().take(20).find(|(n, _)| *n == name).map(|x| x.1)
}

fn numeric(digits: &str) -> char {
    let t = digits.trim_start_matches('0');
    let code = if t.len() > 8 { u64::MAX } else { t.parse::<u64>().unwrap_or(0) };
    if code > 0 && code <= 0x10ffff && !(0xd800..=0xdfff).contains(&code) {
        char::from_u32(code as u32).unwrap_or('\u{fffd}')
    } else {
        '\u{fffd}'
    }
}

/// the character reference at the start of `s` (which starts with `&`), as HTML text has it:
/// what it decodes to and how many bytes it takes
fn entity_at(s: &str) -> Option<(char, usize)> {
    let b = s.as_bytes();
    if b.first() != Some(&b'&') {
        return None;
    }
    if b.get(1) == Some(&b'#') {
        let d = b[2..].iter().take_while(|c| c.is_ascii_digit()).count();
        if d > 0 {
            let mut end = 2 + d;
            if b.get(end) == Some(&b';') {
                end += 1;
            }
            return Some((numeric(&s[2..2 + d]), end));
        }
        // `#[xX]` then hex digits
        if matches!(b.get(2), Some(b'x' | b'X')) {
            let h = b[3..].iter().take_while(|c| c.is_ascii_hexdigit()).count();
            if h > 0 {
                let mut end = 3 + h;
                if b.get(end) == Some(&b';') {
                    end += 1;
                }
                let t = s[3..3 + h].trim_start_matches('0');
                let code = if t.len() > 8 { u64::MAX } else { u64::from_str_radix(if t.is_empty() { "0" } else { t }, 16).unwrap_or(0) };
                let c = if code > 0 && code <= 0x10ffff && !(0xd800..=0xdfff).contains(&code) {
                    char::from_u32(code as u32).unwrap_or('\u{fffd}')
                } else {
                    '\u{fffd}'
                };
                return Some((c, end));
            }
        }
        return None;
    }
    if !b.get(1).is_some_and(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let len = b[1..].iter().take_while(|c| c.is_ascii_alphanumeric()).count();
    let name = &s[1..1 + len];
    let semi = b.get(1 + len) == Some(&b';');
    let all = 1 + len + semi as usize;
    if semi {
        if let Some(c) = named(name) {
            return Some((c, all));
        }
    }
    for n in (2..=name.len()).rev() {
        if let Some(c) = legacy(&name[..n]) {
            return Some((c, n + 1));
        }
    }
    None
}

/// every character reference in `text`, decoded; one that is not known stays as written
pub(crate) fn decode_entities(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    let b = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'&' {
            let n = text[i..].chars().next().map_or(1, char::len_utf8);
            out.push_str(&text[i..i + n]);
            i += n;
            continue;
        }
        // `&[#\w]+;?`
        let mut j = i + 1;
        while j < b.len() && (b[j] == b'#' || b[j].is_ascii_alphanumeric() || b[j] == b'_') {
            j += 1;
        }
        if j == i + 1 {
            out.push('&');
            i += 1;
            continue;
        }
        if b.get(j) == Some(&b';') {
            j += 1;
        }
        let all = &text[i..j];
        match entity_at(all) {
            Some((c, n)) => {
                out.push(c);
                out.push_str(&all[n..]);
            }
            None => out.push_str(all),
        }
        i = j;
    }
    out
}

/// `#name;` as it was drawn: `&#123;` or `&name;`, or `#name;` when the name is not one we decode
fn entity_ref(name: &str) -> String {
    if name.bytes().all(|c| c.is_ascii_digit()) {
        return format!("&#{name};");
    }
    let r = format!("&{name};");
    if entity_at(&r).is_some() { r } else { format!("#{name};") }
}

/// the text with each placeholder written as its `&name;` reference (`typed_amp`: and each `&`
/// the author wrote as a marker)
fn cooked(raw: &str, typed_amp: bool) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(p) = rest.find([PH_OPEN, '&']) {
        out.push_str(&rest[..p]);
        let c = rest[p..].chars().next().unwrap();
        if c == '&' {
            out.push(if typed_amp { TYPED_AMP } else { '&' });
            rest = &rest[p + 1..];
            continue;
        }
        let after = &rest[p + c.len_utf8()..];
        match after.find(PH_CLOSE) {
            Some(q) => {
                out.push_str(&entity_ref(&after[..q]));
                rest = &after[q + PH_CLOSE.len_utf8()..];
            }
            None => {
                out.push(c);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// the token's text as the lexer read it, entity codes as references
pub(crate) fn cook(raw: &str) -> String {
    if raw.contains(PH_OPEN) { cooked(raw, false) } else { raw.to_string() }
}

/// the text of a name or string as it is drawn: its codes decoded, converted by `convert`
pub(crate) fn display(raw: &str, convert: impl Fn(&str) -> String) -> String {
    if !raw.contains(PH_OPEN) {
        return convert(raw);
    }
    let out = convert(&cooked(raw, true));
    decode_entities(&out).replace(TYPED_AMP, "&")
}

pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// the text between the quotes of `image`, with `\n`, `\r` and `\t` decoded and any other `\c`
/// read as `c`; a `\` that is the last character stays
pub(crate) fn decode_escaped(image: &str) -> String {
    let body = inner(image);
    if !body.contains('\\') {
        return body.to_string();
    }
    let cs: Vec<char> = body.chars().collect();
    let mut out = String::with_capacity(body.len());
    let mut i = 0;
    while i < cs.len() {
        let c = cs[i];
        if c != '\\' || i + 1 >= cs.len() {
            out.push(c);
            i += 1;
            continue;
        }
        i += 1;
        out.push(match cs[i] {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            o => o,
        });
        i += 1;
    }
    out
}

/// `image.slice(1, -1)`
fn inner(image: &str) -> &str {
    let mut it = image.char_indices();
    it.next();
    match (it.next(), image.char_indices().next_back()) {
        (Some((a, _)), Some((z, _))) if z >= a => &image[a..z],
        _ => "",
    }
}

pub(crate) fn string_value(abnf: bool, image: &str) -> String {
    if abnf { inner(image).to_string() } else { decode_escaped(image) }
}

/// `text.trim()` with blank runs of two or more as one space
pub(crate) fn one_line(text: &str) -> String {
    let t = js_trim(text);
    let b = t.as_bytes();
    if !b.windows(2).any(|w| matches!(w[0], b' ' | b'\t') && matches!(w[1], b' ' | b'\t')) {
        return t.to_string();
    }
    collapse_blanks(t)
}

fn collapse_blanks(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let cs: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == ' ' || cs[i] == '\t' {
            let mut j = i;
            while j < cs.len() && (cs[j] == ' ' || cs[j] == '\t') {
                j += 1;
            }
            if j - i >= 2 {
                out.push(' ');
            } else {
                out.push(cs[i]);
            }
            i = j;
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    out
}

pub(crate) fn title_value(abnf: bool, image: &str) -> String {
    let at = image.find("title").map_or(0, |p| p + 5);
    let v = one_line(&image[at..]);
    let q = v.chars().next();
    if matches!(q, Some('"' | '\'')) && v.ends_with(q.unwrap()) {
        return string_value(abnf, &v);
    }
    v
}

pub(crate) fn acc_title_value(image: &str) -> String {
    let from = image.find("accTitle").unwrap_or(0);
    let colon = image[from..].find(':').map_or(0, |p| from + p);
    one_line(&image[(colon + 1).min(image.len())..])
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

pub(crate) fn acc_descr_value(image: &str) -> String {
    let mut j = image.find("accDescr").map_or(0, |p| p + 8);
    while image[j..].starts_with([' ', '\t']) {
        j += 1;
    }
    if image[j..].starts_with(':') {
        return one_line(&image[j + 1..]);
    }
    let open = image[j..].find('{').map_or(image.len(), |p| j + p + 1);
    let close = image.rfind('}').unwrap_or(image.len());
    let body = if open <= close { &image[open..close] } else { "" };
    let t = drop_line_ends(&drop_line_starts(body));
    // `/[\t ]{2,}/g` to one space, `/[\n\r]{2,}/g` to one line feed
    let t = collapse_blanks(&t);
    let mut out = String::with_capacity(t.len());
    let mut prev_break = false;
    let cs: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < cs.len() {
        if cs[i] == '\n' || cs[i] == '\r' {
            let mut j = i;
            while j < cs.len() && (cs[j] == '\n' || cs[j] == '\r') {
                j += 1;
            }
            if j - i >= 2 {
                out.push('\n');
            } else {
                out.push(cs[i]);
            }
            i = j;
            prev_break = true;
        } else {
            out.push(cs[i]);
            i += 1;
        }
    }
    let _ = prev_break;
    out
}

/// `.replace(/^\s*/gm, '')`
fn drop_line_starts(text: &str) -> String {
    let cs: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let n = cs.len();
    loop {
        while i < n && is_space(cs[i]) {
            i += 1;
        }
        let from = i;
        while i < n && !is_line_end(cs[i]) {
            i += 1;
        }
        if i >= n {
            out.extend(&cs[from..]);
            return out;
        }
        i += 1;
        out.extend(&cs[from..i]);
    }
}

/// `.replace(/\s+$/gm, '')`
fn drop_line_ends(text: &str) -> String {
    let cs: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    let n = cs.len();
    while i < n {
        let from = i;
        while i < n && !is_space(cs[i]) {
            i += 1;
        }
        out.extend(&cs[from..i]);
        let a = i;
        while i < n && is_space(cs[i]) {
            i += 1;
        }
        if i == n {
            break;
        }
        let mut last = a;
        let mut k = i;
        while k > a + 1 {
            k -= 1;
            if is_line_end(cs[k]) {
                last = k;
                break;
            }
        }
        out.extend(&cs[last..i]);
    }
    out
}

/// ABNF's `parseRepeat`: `n*m` (an empty `n` is 0, an empty `m` unbounded), or exactly `n`
pub(crate) fn repeat_bounds(text: &str) -> (f64, f64) {
    let num = |s: &str| s.parse::<f64>().unwrap_or(f64::NAN);
    match text.find('*') {
        None => {
            let n = num(text);
            (n, n)
        }
        Some(star) => {
            let (lo, hi) = (&text[..star], &text[star + 1..]);
            (if lo.is_empty() { 0.0 } else { num(lo) }, if hi.is_empty() { f64::INFINITY } else { num(hi) })
        }
    }
}
