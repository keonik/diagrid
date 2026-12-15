//! The object of a `json Id@{ … }` statement as Mermaid reads it: `JSON.parse` gives the value
//! (a repeated key keeps its last value, at its first place), a walk of the text gives each
//! object's key order by JSON Pointer, and the rows of the table are the scalars of the value.

use std::collections::BTreeMap;

use serde_json::{Map, Number, Value};

use super::model::JsonRow;

pub(crate) enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

pub(crate) fn parse(text: &str) -> Result<J, String> {
    let mut p = W { t: text.as_bytes(), s: text, o: 0, depth: 0 };
    p.blanks();
    let v = p.value()?;
    p.blanks();
    if p.o != p.t.len() {
        return Err("Invalid JSON: expected the end of the object".into());
    }
    Ok(v)
}

struct W<'a> {
    t: &'a [u8],
    s: &'a str,
    o: usize,
    depth: usize,
}

const MAX_DEPTH: usize = 2000;

impl W<'_> {
    fn blanks(&mut self) {
        while self.o < self.t.len() && matches!(self.t[self.o], b' ' | b'\t' | b'\n' | b'\r') {
            self.o += 1;
        }
    }
    fn at(&self) -> Option<u8> {
        self.t.get(self.o).copied()
    }
    fn bad<T>(&self, what: &str) -> Result<T, String> {
        Err(format!("Invalid JSON: expected {what} at offset {}", self.o))
    }

    fn value(&mut self) -> Result<J, String> {
        self.blanks();
        match self.at() {
            Some(b'{') => {
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    return self.bad("less nesting");
                }
                let r = self.object();
                self.depth -= 1;
                r
            }
            Some(b'[') => {
                self.depth += 1;
                if self.depth > MAX_DEPTH {
                    return self.bad("less nesting");
                }
                let r = self.array();
                self.depth -= 1;
                r
            }
            Some(b'"') => Ok(J::Str(self.string()?)),
            Some(b't') => self.literal("true", J::Bool(true)),
            Some(b'f') => self.literal("false", J::Bool(false)),
            Some(b'n') => self.literal("null", J::Null),
            Some(b'-' | b'0'..=b'9') => self.number(),
            _ => self.bad("a value"),
        }
    }

    fn object(&mut self) -> Result<J, String> {
        self.o += 1;
        let mut items: Vec<(String, J)> = Vec::new();
        let mut index: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
        self.blanks();
        if self.at() == Some(b'}') {
            self.o += 1;
            return Ok(J::Obj(items));
        }
        while self.o < self.t.len() {
            if self.at() != Some(b'"') {
                return self.bad("a key in double quotes");
            }
            let key = self.string()?;
            self.blanks();
            if self.at() != Some(b':') {
                return self.bad("`:` after the key");
            }
            self.o += 1;
            let v = self.value()?;
            match index.get(&key) {
                Some(&i) => items[i].1 = v,
                None => {
                    index.insert(key.clone(), items.len());
                    items.push((key, v));
                }
            }
            self.blanks();
            match self.at() {
                Some(b'}') => {
                    self.o += 1;
                    return Ok(J::Obj(items));
                }
                Some(b',') => {
                    self.o += 1;
                    self.blanks();
                }
                _ => return self.bad("`,` or `}`"),
            }
        }
        self.bad("a key in double quotes")
    }

    fn array(&mut self) -> Result<J, String> {
        self.o += 1;
        let mut items = Vec::new();
        self.blanks();
        if self.at() == Some(b']') {
            self.o += 1;
            return Ok(J::Arr(items));
        }
        while self.o < self.t.len() {
            items.push(self.value()?);
            self.blanks();
            match self.at() {
                Some(b']') => {
                    self.o += 1;
                    return Ok(J::Arr(items));
                }
                Some(b',') => {
                    self.o += 1;
                    self.blanks();
                }
                _ => return self.bad("`,` or `]`"),
            }
        }
        self.bad("a value")
    }

    fn string(&mut self) -> Result<String, String> {
        self.o += 1;
        let mut out = String::new();
        let mut from = self.o;
        while self.o < self.t.len() {
            let c = self.t[self.o];
            if c == b'"' {
                out.push_str(&self.s[from..self.o]);
                self.o += 1;
                return Ok(out);
            }
            if c < 0x20 {
                return self.bad("no line break or control character");
            }
            if c != b'\\' {
                self.o += 1;
                continue;
            }
            out.push_str(&self.s[from..self.o]);
            self.o += 1;
            let e = self.at();
            self.o += 1;
            match e {
                Some(b'"') => out.push('"'),
                Some(b'\\') => out.push('\\'),
                Some(b'/') => out.push('/'),
                Some(b'b') => out.push('\u{8}'),
                Some(b'f') => out.push('\u{c}'),
                Some(b'n') => out.push('\n'),
                Some(b'r') => out.push('\r'),
                Some(b't') => out.push('\t'),
                Some(b'u') => {
                    let unit = self.s.get(self.o..self.o + 4).filter(|u| u.bytes().all(|d| d.is_ascii_hexdigit()));
                    let Some(unit) = unit else {
                        return self.bad("four hex digits");
                    };
                    let mut code = u32::from_str_radix(unit, 16).unwrap();
                    self.o += 4;
                    // a surrogate pair is one character; a lone surrogate is U+FFFD
                    if (0xd800..0xdc00).contains(&code) && self.t[self.o..].starts_with(b"\\u") {
                        if let Some(lo) = self.s.get(self.o + 2..self.o + 6).and_then(|u| u32::from_str_radix(u, 16).ok()).filter(|l| (0xdc00..0xe000).contains(l)) {
                            code = 0x10000 + ((code - 0xd800) << 10) + (lo - 0xdc00);
                            self.o += 6;
                        }
                    }
                    out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                }
                _ => return self.bad("an escape such as `\\n` or `\\\"`"),
            }
            from = self.o;
        }
        self.bad("the closing `\"`")
    }

    fn literal(&mut self, word: &str, v: J) -> Result<J, String> {
        if self.t[self.o..].starts_with(word.as_bytes()) {
            self.o += word.len();
            Ok(v)
        } else {
            self.bad(word)
        }
    }

    fn number(&mut self) -> Result<J, String> {
        let start = self.o;
        let digit = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_digit());
        if self.at() == Some(b'-') {
            self.o += 1;
        }
        if self.at() == Some(b'0') {
            self.o += 1;
        } else if digit(self.at()) {
            while digit(self.at()) {
                self.o += 1;
            }
        } else {
            return self.bad("a digit");
        }
        if self.at() == Some(b'.') {
            self.o += 1;
            if !digit(self.at()) {
                return self.bad("a digit");
            }
            while digit(self.at()) {
                self.o += 1;
            }
        }
        if matches!(self.at(), Some(b'e' | b'E')) {
            self.o += 1;
            if matches!(self.at(), Some(b'+' | b'-')) {
                self.o += 1;
            }
            if !digit(self.at()) {
                return self.bad("a digit");
            }
            while digit(self.at()) {
                self.o += 1;
            }
        }
        Ok(J::Num(self.s[start..self.o].parse::<f64>().unwrap_or(f64::NAN)))
    }
}

fn pointer_escape(k: &str) -> String {
    k.replace('~', "~0").replace('/', "~1")
}

/// the value as `JSON.parse` then `JSON.stringify` would give it
pub(crate) fn to_value(j: &J) -> Value {
    match j {
        J::Null => Value::Null,
        J::Bool(b) => Value::Bool(*b),
        J::Num(f) => {
            if !f.is_finite() {
                Value::Null
            } else if f.fract() == 0.0 && f.abs() < 1.8e19 {
                if *f >= 0.0 {
                    if *f == 0.0 { Value::Number(0.into()) } else { Value::Number(Number::from(*f as u64)) }
                } else if *f >= -9.2e18 {
                    Value::Number(Number::from(*f as i64))
                } else {
                    Number::from_f64(*f).map_or(Value::Null, Value::Number)
                }
            } else {
                Number::from_f64(*f).map_or(Value::Null, Value::Number)
            }
        }
        J::Str(s) => Value::String(s.clone()),
        J::Arr(a) => Value::Array(a.iter().map(to_value).collect()),
        J::Obj(o) => Value::Object(o.iter().map(|(k, v)| (k.clone(), to_value(v))).collect::<Map<_, _>>()),
    }
}

/// every object's keys in order, by JSON Pointer
pub(crate) fn property_order(j: &J) -> BTreeMap<String, Vec<String>> {
    let mut out = BTreeMap::new();
    fn walk(j: &J, pointer: String, out: &mut BTreeMap<String, Vec<String>>) {
        match j {
            J::Obj(o) => {
                out.insert(pointer.clone(), o.iter().map(|(k, _)| k.clone()).collect());
                for (k, v) in o {
                    walk(v, format!("{pointer}/{}", pointer_escape(k)), out);
                }
            }
            J::Arr(a) => {
                for (i, v) in a.iter().enumerate() {
                    walk(v, format!("{pointer}/{i}"), out);
                }
            }
            _ => {}
        }
    }
    walk(j, String::new(), &mut out);
    out
}

/// `String(number)` as JavaScript writes it
pub(crate) fn js_number(f: f64) -> String {
    if f.is_nan() {
        return "NaN".into();
    }
    if f.is_infinite() {
        return if f > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if f == 0.0 {
        return "0".into();
    }
    let neg = f < 0.0;
    let e = format!("{:e}", f.abs());
    let (mant, exp) = e.split_once('e').unwrap();
    let exp: i32 = exp.parse().unwrap();
    let digits: String = mant.chars().filter(|c| *c != '.').collect();
    let k = digits.len() as i32;
    let n = exp + 1;
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat((n - k) as usize))
    } else if 0 < n && n <= 21 {
        format!("{}.{}", &digits[..n as usize], &digits[n as usize..])
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat((-n) as usize))
    } else {
        let sign = if n - 1 < 0 { '-' } else { '+' };
        let ex = (n - 1).abs();
        if k == 1 { format!("{digits}e{sign}{ex}") } else { format!("{}.{}e{sign}{ex}", &digits[..1], &digits[1..]) }
    };
    if neg { format!("-{body}") } else { body }
}

fn scalar(j: &J) -> String {
    match j {
        J::Str(s) => s.clone(),
        J::Null => "null".into(),
        J::Bool(b) => b.to_string(),
        J::Num(f) => js_number(*f),
        _ => String::new(),
    }
}

fn is_scalar(j: &J) -> bool {
    matches!(j, J::Null | J::Bool(_) | J::Num(_) | J::Str(_))
}

/// the table rows of a JSON object: one per scalar, keyed by its dotted path; a scalar array
/// is one row per item, the key on the first only; an empty array or object is one row
pub(crate) fn rows(j: &J) -> Vec<JsonRow> {
    let mut out = Vec::new();
    fn visit(j: &J, path: &str, out: &mut Vec<JsonRow>) {
        let add = |out: &mut Vec<JsonRow>, key: &str, acc: &str, v: String| out.push(JsonRow { key: key.to_string(), accessible_key: acc.to_string(), value: v });
        match j {
            J::Arr(a) => {
                if a.is_empty() {
                    add(out, path, path, "[]".into());
                    return;
                }
                let scalars = a.iter().all(is_scalar);
                for (i, item) in a.iter().enumerate() {
                    if scalars {
                        add(out, if i == 0 { path } else { "" }, path, scalar(item));
                    } else {
                        visit(item, &format!("{path}[{i}]"), out);
                    }
                }
            }
            J::Obj(o) => {
                if o.is_empty() {
                    add(out, path, path, "{}".into());
                    return;
                }
                for (k, v) in o {
                    let p = if path.is_empty() { k.clone() } else { format!("{path}.{k}") };
                    visit(v, &p, out);
                }
            }
            s => add(out, path, path, scalar(s)),
        }
    }
    visit(j, "", &mut out);
    out
}
