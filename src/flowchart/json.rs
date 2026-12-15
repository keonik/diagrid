//! A directive's argument (`%%{init: {"flowchart": {"inheritDir": true}}}%%`): strict JSON,
//! except that `'` and `"` are the same quote character, so a string may open with one and close
//! with the other. A port of Mermaid 13's reader (`core/src/preprocess/directives.ts`).

use serde_json::{Map, Value};

use crate::shared::yaml::number_value;

pub(crate) struct Reader<'a> {
    s: &'a [u8],
    text: &'a str,
}

/// the value `text` spells, or None when it is no JSON
pub(crate) fn read(text: &str) -> Option<Value> {
    let r = Reader { s: text.as_bytes(), text };
    let (v, end) = r.value(0, 1)?;
    (r.skip(end) == r.s.len()).then_some(v)
}

impl Reader<'_> {
    fn skip(&self, mut i: usize) -> usize {
        while matches!(self.s.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            i += 1;
        }
        i
    }

    fn value(&self, at: usize, depth: usize) -> Option<(Value, usize)> {
        let i = self.skip(at);
        match *self.s.get(i)? {
            c @ (b'{' | b'[') => {
                if depth > 64 {
                    return None;
                }
                let mut at = self.skip(i + 1);
                if c == b'[' {
                    let mut out = vec![];
                    if self.s.get(at) == Some(&b']') {
                        return Some((Value::Array(out), at + 1));
                    }
                    loop {
                        let (v, next) = self.value(at, depth + 1)?;
                        out.push(v);
                        at = self.skip(next);
                        match self.s.get(at)? {
                            b']' => return Some((Value::Array(out), at + 1)),
                            b',' => at += 1,
                            _ => return None,
                        }
                    }
                }
                let mut out = Map::new();
                if self.s.get(at) == Some(&b'}') {
                    return Some((Value::Object(out), at + 1));
                }
                loop {
                    at = self.skip(at);
                    let (key, next) = self.string(at)?;
                    at = self.skip(next);
                    if self.s.get(at) != Some(&b':') {
                        return None;
                    }
                    let (v, next) = self.value(at + 1, depth + 1)?;
                    if !matches!(key.as_str(), "__proto__" | "constructor" | "prototype") {
                        out.insert(key, v);
                    }
                    at = self.skip(next);
                    match self.s.get(at)? {
                        b'}' => return Some((Value::Object(out), at + 1)),
                        b',' => at += 1,
                        _ => return None,
                    }
                }
            }
            b'"' | b'\'' => self.string(i).map(|(s, e)| (Value::String(s), e)),
            _ => {
                let rest = &self.text[i..];
                for (w, v) in [("true", Value::Bool(true)), ("false", Value::Bool(false)), ("null", Value::Null)] {
                    if rest.starts_with(w) {
                        return Some((v, i + w.len()));
                    }
                }
                self.number(i)
            }
        }
    }

    /// `-?(0|[1-9]\d*)(\.\d+)?([eE][+-]?\d+)?`
    fn number(&self, i: usize) -> Option<(Value, usize)> {
        let b = self.s;
        let digits = |mut j: usize| {
            while b.get(j).is_some_and(u8::is_ascii_digit) {
                j += 1;
            }
            j
        };
        let mut j = i;
        if b.get(j) == Some(&b'-') {
            j += 1;
        }
        let int = j;
        j = if b.get(j) == Some(&b'0') { j + 1 } else { digits(j) };
        if j == int {
            return None;
        }
        if b.get(j) == Some(&b'.') {
            let f = digits(j + 1);
            if f == j + 1 {
                return None;
            }
            j = f;
        }
        if matches!(b.get(j), Some(b'e' | b'E')) {
            let mut f = j + 1;
            if matches!(b.get(f), Some(b'+' | b'-')) {
                f += 1;
            }
            let e = digits(f);
            if e == f {
                return None;
            }
            j = e;
        }
        self.text[i..j].parse::<f64>().ok().map(|f| (number_value(f), j))
    }

    fn string(&self, open: usize) -> Option<(String, usize)> {
        if !matches!(self.s.get(open), Some(b'"' | b'\'')) {
            return None;
        }
        let mut out = String::new();
        let mut i = open + 1;
        loop {
            match *self.s.get(i)? {
                b'"' | b'\'' => return Some((out, i + 1)),
                b'\n' | b'\r' | 0..=0x1f => return None,
                b'\\' => {
                    let e = *self.s.get(i + 1)?;
                    if e == b'u' {
                        let hex = self.text.get(i + 2..i + 6)?;
                        if !hex.bytes().all(|h| h.is_ascii_hexdigit()) {
                            return None;
                        }
                        out.push(char::from_u32(u32::from_str_radix(hex, 16).ok()?).unwrap_or('\u{fffd}'));
                        i += 6;
                    } else {
                        out.push(match e {
                            b'"' | b'\'' => '"',
                            b'\\' => '\\',
                            b'/' => '/',
                            b'b' => '\x08',
                            b'f' => '\x0c',
                            b'n' => '\n',
                            b'r' => '\r',
                            b't' => '\t',
                            _ => return None,
                        });
                        i += 2;
                    }
                }
                _ => {
                    let ch = self.text[i..].chars().next()?;
                    out.push(ch);
                    i += ch.len_utf8();
                }
            }
        }
    }
}
