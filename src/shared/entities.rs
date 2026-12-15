//! `#name;` entities as Mermaid 13 hands them to a diagram: decoded to `&name;` when Mermaid can
//! decode the name, else left as `#name;`. (The text was given placeholders by `prep`.) One copy
//! for every front end that reads the placeholders back.

use std::borrow::Cow;

/// `#name;` is `ﬂ°name¶ß` and `#123;` is `ﬂ°°123¶ß` while the text is prepared
pub(crate) const PH_OPEN: &str = "ﬂ°";
pub(crate) const PH_OPEN_DIGITS: &str = "ﬂ°°";
pub(crate) const PH_CLOSE: &str = "¶ß";

/// the character references Mermaid decodes; the first 20 are the legacy ones HTML reads even
/// without a `;`
pub(crate) const LEGACY: [&str; 20] = ["amp", "lt", "gt", "quot", "nbsp", "shy", "copy", "reg", "deg", "plusmn", "times", "divide", "middot", "sect", "para", "pound", "yen", "cent", "laquo", "raquo"];
pub(crate) const NAMED: &[&str] = &[
    "apos", "trade", "bull", "hellip", "ndash", "mdash", "lsquo", "rsquo", "ldquo", "rdquo", "euro", "larr", "rarr", "uarr", "darr", "harr", "rArr", "lArr", "hArr", "ne", "le", "ge", "infin", "check", "hearts", "colon", "semi", "vert", "verbar", "lpar", "rpar", "lsqb", "rsqb", "lcub", "rcub", "num", "excl", "quest", "commat", "equals", "plus", "comma", "period", "sol", "bsol", "grave", "lowbar", "percnt", "dollar", "ast",
];

/// whether Mermaid decodes `&name;`: a known name, or a name that starts with a legacy one
pub(crate) fn known_entity(name: &str) -> bool {
    known_entity_in(name, NAMED)
}

/// [`known_entity`] with a front end's own table of the non-legacy names (gantt's is Mermaid 12's
/// shorter one)
pub(crate) fn known_entity_in(name: &str, named: &[&str]) -> bool {
    if LEGACY.contains(&name) || named.contains(&name) {
        return true;
    }
    (2..=name.len()).rev().any(|n| name.is_char_boundary(n) && LEGACY.contains(&&name[..n]))
}

/// `ﬂ°name¶ß` back to `&name;` (`#name;` where Mermaid cannot decode the name)
pub(crate) fn decode_placeholders(text: &str) -> Cow<'_, str> {
    decode_placeholders_in(text, NAMED)
}

/// [`decode_placeholders`] with a front end's own table of the non-legacy names
pub(crate) fn decode_placeholders_in<'a>(text: &'a str, named: &[&str]) -> Cow<'a, str> {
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
        if !after.starts_with('°') && j > 0 && after[j..].starts_with(PH_CLOSE) && !known_entity_in(&after[..j], named) {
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

