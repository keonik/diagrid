//! Mermaid's `#name;` entity placeholders, put back as `&name;` (a copy of the class front end's).

use std::borrow::Cow;

const PH_OPEN: &str = "ﬂ°";
const PH_CLOSE: &str = "¶ß";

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


/// the named references Mermaid's label text decodes (`core/src/text/entities.ts`); the first 20
/// are the legacy names HTML reads without a `;`
const TABLE: &[(&str, char)] = &[
    ("amp", '&'), ("lt", '<'), ("gt", '>'), ("quot", '"'), ("nbsp", '\u{a0}'), ("shy", '\u{ad}'), ("copy", '©'), ("reg", '®'), ("deg", '°'), ("plusmn", '±'),
    ("times", '×'), ("divide", '÷'), ("middot", '·'), ("sect", '§'), ("para", '¶'), ("pound", '£'), ("yen", '¥'), ("cent", '¢'), ("laquo", '«'), ("raquo", '»'),
    ("apos", '\''), ("trade", '™'), ("bull", '•'), ("hellip", '…'), ("ndash", '–'), ("mdash", '—'), ("lsquo", '‘'), ("rsquo", '’'), ("ldquo", '“'), ("rdquo", '”'),
    ("euro", '€'), ("larr", '←'), ("rarr", '→'), ("uarr", '↑'), ("darr", '↓'), ("harr", '↔'), ("rArr", '⇒'), ("lArr", '⇐'), ("hArr", '⇔'), ("ne", '≠'),
    ("le", '≤'), ("ge", '≥'), ("infin", '∞'), ("check", '✓'), ("hearts", '♥'), ("colon", ':'), ("semi", ';'), ("vert", '|'), ("verbar", '|'), ("lpar", '('),
    ("rpar", ')'), ("lsqb", '['), ("rsqb", ']'), ("lcub", '{'), ("rcub", '}'), ("num", '#'), ("excl", '!'), ("quest", '?'), ("commat", '@'), ("equals", '='),
    ("plus", '+'), ("comma", ','), ("period", '.'), ("sol", '/'), ("bsol", '\\'), ("grave", '`'), ("lowbar", '_'), ("percnt", '%'), ("dollar", '$'), ("ast", '*'),
];

fn named(name: &str, semi: bool) -> Option<(char, usize)> {
    if semi {
        if let Some(&(_, c)) = TABLE.iter().find(|(n, _)| *n == name) {
            return Some((c, name.len() + 1));
        }
    }
    // else the longest legacy name it starts with, which needs no `;`
    (2..=name.len()).rev().filter(|&n| name.is_char_boundary(n)).find_map(|n| TABLE[..20].iter().find(|(l, _)| *l == &name[..n]).map(|&(l, c)| (c, l.len())))
}

/// `text` with every character reference decoded (`&amp;`, `&#35;`, `&#x23;`); one Mermaid does
/// not know stays as written
pub(crate) fn decode_entities(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        let b = after.as_bytes();
        let mut done = None;
        if b.first() == Some(&b'#') {
            let hex = matches!(b.get(1), Some(b'x' | b'X'));
            let from = if hex { 2 } else { 1 };
            let mut j = from;
            while j < b.len() && (if hex { b[j].is_ascii_hexdigit() } else { b[j].is_ascii_digit() }) {
                j += 1;
            }
            if j > from {
                let code = u32::from_str_radix(&after[from..j], if hex { 16 } else { 10 }).unwrap_or(0);
                let c = if code > 0 && code <= 0x10ffff { char::from_u32(code).unwrap_or('\u{fffd}') } else { '\u{fffd}' };
                let semi = usize::from(b.get(j) == Some(&b';'));
                done = Some((c, j + semi));
            }
        } else if b.first().is_some_and(u8::is_ascii_alphabetic) {
            let mut j = 1;
            while j < b.len() && b[j].is_ascii_alphanumeric() {
                j += 1;
            }
            let semi = b.get(j) == Some(&b';');
            done = named(&after[..j], semi);
        }
        match done {
            Some((c, used)) => {
                out.push(c);
                rest = &after[used..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}
