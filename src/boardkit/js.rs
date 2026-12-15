//! JavaScript regular-expression and string semantics the lexers and builders need, over UTF-8
//! text addressed by byte offset.

use crate::shared::yaml::is_js_space;

/// the char at byte `i` (must be a char boundary below `s.len()`)
#[inline]
pub(crate) fn char_at(s: &str, i: usize) -> Option<char> {
    s.get(i..).and_then(|r| r.chars().next())
}

/// the byte length of the JS whitespace char (`\s`) at `i`, or 0
#[inline]
pub(crate) fn space_len(s: &str, i: usize) -> usize {
    let b = s.as_bytes();
    match b.get(i) {
        None => 0,
        Some(&c) if c < 0x80 => usize::from(matches!(c, b' ' | 9..=13)),
        Some(_) => match char_at(s, i) {
            Some(c) if is_js_space(c) => c.len_utf8(),
            _ => 0,
        },
    }
}

/// end of the run of `\s` from `i`
pub(crate) fn spaces(s: &str, mut i: usize) -> usize {
    loop {
        let n = space_len(s, i);
        if n == 0 {
            return i;
        }
        i += n;
    }
}

/// the end of the run of blanks (space, tab) from `i` (`[ \t]*`)
pub(crate) fn blanks(s: &str, mut i: usize) -> usize {
    let b = s.as_bytes();
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    i
}

/// the index of the next `\n` at or after `i`, or the text's end (`[^\n]*`)
#[inline]
pub(crate) fn line_end(s: &str, i: usize) -> usize {
    s.as_bytes()[i..].iter().position(|&c| c == b'\n').map_or(s.len(), |p| i + p)
}

/// the end of a regex `.*` from `i`: stops at LF, CR, U+2028, U+2029
pub(crate) fn dot_end(s: &str, i: usize) -> usize {
    let b = s.as_bytes();
    let mut j = i;
    while j < b.len() {
        match b[j] {
            b'\n' | b'\r' => return j,
            0xE2 if b.get(j + 1) == Some(&0x80) && matches!(b.get(j + 2), Some(0xA8 | 0xA9)) => return j,
            _ => j += 1,
        }
    }
    j
}

/// `s[i..]` starts with the ASCII `word`, ignoring ASCII case
#[inline]
pub(crate) fn lit_ci(s: &str, i: usize, word: &str) -> bool {
    s.as_bytes().get(i..i + word.len()).is_some_and(|b| b.eq_ignore_ascii_case(word.as_bytes()))
}

#[inline]
pub(crate) fn is_word_byte(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

/// `String.prototype.trim`
pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// `.replace(/\n\s+/g, "\n")`
pub(crate) fn collapse_indents(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s.as_bytes()[i] == b'\n' {
            let e = spaces(s, i + 1);
            if e > i + 1 {
                out.push('\n');
                i = e;
                continue;
            }
        }
        let c = char_at(s, i).unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

/// compare by UTF-16 code units, as JavaScript's default `sort()` does
pub(crate) fn cmp_utf16(a: &str, b: &str) -> std::cmp::Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// `s.substr(n)` for a text that starts with `n - 1` ASCII bytes and one more character (a
/// keyword and the one `\s` after it): that character is one UTF-16 unit, at any width in UTF-8
pub(crate) fn skip_keyword(s: &str, ascii: usize) -> &str {
    let w = char_at(s, ascii).map_or(0, char::len_utf8);
    &s[(ascii + w).min(s.len())..]
}
