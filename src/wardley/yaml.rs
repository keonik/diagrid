//! The YAML Mermaid reads in front matter and in flowchart shape data (`A@{ shape: hex }`): a
//! port of Mermaid 13's small YAML reader (`core/src/preprocess/yaml.ts`), which follows
//! js-yaml's JSON schema: block and flow collections, quoted and plain scalars, block scalars.
//! Tags, anchors, aliases, duplicate keys and tabs in indentation are errors, as in js-yaml.
//! Only the first error is reported (it rejects the diagram). Offsets are in `char`s.
//! (A copy of `class/yaml.rs` that also says on which line the reader gave up.)

use serde_json::{Map, Number, Value};

pub type YamlMap = Map<String, Value>;
type R<T> = Result<T, String>;

const MAX_DEPTH: usize = 64;

/// JavaScript `\s` (and `String.prototype.trim`).
pub(crate) fn is_js_space(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\u{b}' | '\u{c}' | '\r' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2028}' | '\u{2029}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}') || ('\u{2000}'..='\u{200a}').contains(&c)
}

fn is_sob(c: Option<char>) -> bool {
    matches!(c, Some(' ' | '\t' | '\n' | '\r'))
}

fn is_seq_item(l: &[char]) -> bool {
    l == ['-'] || (l.len() >= 2 && l[0] == '-' && l[1] == ' ')
}

fn leading(s: &[char]) -> usize {
    s.iter().take_while(|c| is_js_space(**c)).count()
}

fn trim(s: &[char]) -> &[char] {
    let a = leading(s);
    let mut b = s.len();
    while b > a && is_js_space(s[b - 1]) {
        b -= 1;
    }
    &s[a..b]
}

fn trim_end(s: &[char]) -> &[char] {
    let mut b = s.len();
    while b > 0 && is_js_space(s[b - 1]) {
        b -= 1;
    }
    &s[..b]
}

fn string(s: &[char]) -> String {
    s.iter().collect()
}

fn lf(text: &[char]) -> Vec<char> {
    let mut out = Vec::with_capacity(text.len());
    let mut i = 0;
    while i < text.len() {
        if text[i] == '\r' {
            out.push('\n');
            if text.get(i + 1) == Some(&'\n') {
                i += 1;
            }
        } else {
            out.push(text[i]);
        }
        i += 1;
    }
    out
}

/// `key: rest` at the start of a line: the raw key length (in chars) and where the value starts.
fn split_key(line: &[char]) -> Option<(usize, usize)> {
    let first = *line.first()?;
    let (end, colon);
    if first == '"' || first == '\'' {
        let mut i = 1;
        loop {
            if i >= line.len() {
                return None;
            }
            let c = line[i];
            if first == '"' && c == '\\' {
                i += 2;
            } else if c == first {
                if first == '"' || line.get(i + 1) != Some(&'\'') {
                    break;
                }
                i += 2;
            } else {
                i += 1;
            }
        }
        end = i + 1;
        let mut co = end;
        while is_sob(line.get(co).copied()) {
            co += 1;
        }
        if line.get(co) != Some(&':') {
            return None;
        }
        colon = co;
    } else {
        let indicator = first == '-' || first == '?' || first == ':';
        if !indicator && (is_js_space(first) || "#:,[]{}&*!|>'\"%@`".contains(first)) {
            return None;
        }
        if indicator && (line.len() < 2 || is_sob(Some(line[1])) || line[1] == ':' || line[1] == '#') {
            return None;
        }
        let mut co = 1;
        while co < line.len() {
            let c = line[co];
            if c == ':' && (co + 1 >= line.len() || is_sob(Some(line[co + 1]))) {
                break;
            }
            if c == '#' && is_sob(Some(line[co - 1])) {
                return None;
            }
            co += 1;
        }
        if line.get(co) != Some(&':') {
            return None;
        }
        colon = co;
        let mut e = colon;
        while e > 0 && is_sob(Some(line[e - 1])) {
            e -= 1;
        }
        end = e;
    }
    let mut length = colon + 1;
    if length < line.len() && !is_sob(Some(line[length])) {
        return None;
    }
    while is_sob(line.get(length).copied()) {
        length += 1;
    }
    Some((end, length))
}

fn fold(raw: &[char]) -> Vec<char> {
    let text = lf(raw);
    if !text.contains(&'\n') {
        return text;
    }
    let lines: Vec<&[char]> = text.split(|c| *c == '\n').collect();
    let last = lines.len() - 1;
    let mut parts: Vec<Vec<char>> = vec![];
    for (i, line) in lines.iter().enumerate() {
        let mut from = 0;
        let mut to = line.len();
        if i > 0 {
            while from < to && (line[from] == ' ' || line[from] == '\t') {
                from += 1;
            }
        }
        if i < last {
            while to > from && (line[to - 1] == ' ' || line[to - 1] == '\t') {
                to -= 1;
            }
        }
        parts.push(line[from..to].to_vec());
    }
    // join with \n, then runs of \n: one becomes a space, n become n-1 line feeds
    let mut joined: Vec<char> = vec![];
    for (i, p) in parts.iter().enumerate() {
        if i > 0 {
            joined.push('\n');
        }
        joined.extend(p);
    }
    let mut out = vec![];
    let mut i = 0;
    while i < joined.len() {
        if joined[i] == '\n' {
            let mut j = i;
            while j < joined.len() && joined[j] == '\n' {
                j += 1;
            }
            if j - i == 1 {
                out.push(' ');
            } else {
                out.extend(std::iter::repeat_n('\n', j - i - 1));
            }
            i = j;
        } else {
            out.push(joined[i]);
            i += 1;
        }
    }
    out
}

fn strip_comment(s: &[char]) -> &[char] {
    let mut quote = None;
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        if let Some(q) = quote {
            if c == '\\' && q == '"' {
                i += 1;
            } else if c == q {
                quote = None;
            }
        } else if c == '"' || c == '\'' {
            quote = Some(c);
        } else if c == '#' && (i == 0 || s[i - 1] == ' ' || s[i - 1] == '\t') {
            return &s[..i];
        }
        i += 1;
    }
    s
}

fn mapping_indicator(s: &[char], value: bool) -> Option<usize> {
    let first = s.first().copied();
    if value && matches!(first, Some('"' | '\'' | '{' | '[')) {
        return None;
    }
    (0..s.len()).find(|&i| s[i] == ':' && (i + 1 == s.len() || is_sob(Some(s[i + 1]))))
}

fn non_printable(src: &[char], start: usize, end: usize) -> Option<usize> {
    let mut i = start;
    while i < end {
        let c = src[i] as u32;
        if c < 0x20 {
            if c != 9 && c != 10 && c != 13 {
                return Some(i);
            }
        } else if (0x7f..=0x9f).contains(&c) {
            if c != 0x85 {
                return Some(i);
            }
        } else if c == 0xfffe || c == 0xffff {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// the offset after the quoted value opening at `at`, or None when it is not closed before `limit`
fn quoted_end(s: &[char], at: usize, limit: usize) -> Option<usize> {
    let q = s[at];
    let mut i = at + 1;
    while i < limit {
        if q == '"' && s[i] == '\\' {
            i += 1;
        } else if s[i] == q && q == '\'' && s.get(i + 1) == Some(&q) {
            i += 1;
        } else if s[i] == q {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn plain_number(s: &str) -> Option<f64> {
    let b = s.as_bytes();
    let unsigned = if matches!(b.first(), Some(b'-' | b'+')) { &s[1..] } else { s };
    let neg = s.starts_with('-');
    let ub = unsigned.as_bytes();
    if ub.is_empty() {
        return None;
    }
    // int
    let is_int = unsigned == "0" || (ub[0] != b'0' && ub.iter().all(|c| c.is_ascii_digit()));
    // float: (digits+ (. digits*)? | . digits+) ([eE][-+]?digits+)?
    let is_float = {
        let mut i = 0;
        let mut ok = false;
        if i < ub.len() && ub[i].is_ascii_digit() {
            while i < ub.len() && ub[i].is_ascii_digit() {
                i += 1;
            }
            if i < ub.len() && ub[i] == b'.' {
                i += 1;
                while i < ub.len() && ub[i].is_ascii_digit() {
                    i += 1;
                }
            }
            ok = true;
        } else if i + 1 < ub.len() && ub[i] == b'.' && ub[i + 1].is_ascii_digit() {
            i += 1;
            while i < ub.len() && ub[i].is_ascii_digit() {
                i += 1;
            }
            ok = true;
        }
        if ok && i < ub.len() && (ub[i] == b'e' || ub[i] == b'E') {
            i += 1;
            if i < ub.len() && (ub[i] == b'-' || ub[i] == b'+') {
                i += 1;
            }
            let d = i;
            while i < ub.len() && ub[i].is_ascii_digit() {
                i += 1;
            }
            ok = i > d;
        }
        ok && i == ub.len()
    };
    if is_int || is_float {
        return s.parse::<f64>().ok().or_else(|| unsigned.parse::<f64>().ok().map(|v| if neg { -v } else { v }));
    }
    for (prefix, radix) in [("0x", 16), ("0o", 8), ("0b", 2)] {
        if let Some(digits) = unsigned.strip_prefix(prefix) {
            if !digits.is_empty() && digits.chars().all(|c| c.is_digit(radix)) {
                let v = u128::from_str_radix(digits, radix).ok()? as f64;
                return Some(if neg { -v } else { v });
            }
        }
    }
    if matches!(unsigned, ".inf" | ".Inf" | ".INF") {
        return Some(if neg { f64::NEG_INFINITY } else { f64::INFINITY });
    }
    if matches!(s, ".nan" | ".NaN" | ".NAN") {
        return Some(f64::NAN);
    }
    None
}

/// While a YAML value is being used, a non-finite number (`.inf`, `.nan`) is a string that starts
/// with this character: `serde_json` has no such numbers, and JSON.stringify prints them as null.
const NONFINITE: char = '\u{1}';

pub(crate) fn nonfinite(v: &Value) -> Option<f64> {
    match v.as_str()?.strip_prefix(NONFINITE)? {
        "inf" => Some(f64::INFINITY),
        "-inf" => Some(f64::NEG_INFINITY),
        "nan" => Some(f64::NAN),
        _ => None,
    }
}

/// `value` as JSON prints it: non-finite numbers are null
#[allow(dead_code)]
pub(crate) fn sanitize(v: Value) -> Value {
    match v {
        Value::String(ref s) if s.starts_with(NONFINITE) && nonfinite(&v).is_some() => Value::Null,
        Value::Array(a) => Value::Array(a.into_iter().map(sanitize).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (k, sanitize(v))).collect()),
        other => other,
    }
}

/// a JS number as a YAML value
pub(crate) fn number_value(f: f64) -> Value {
    if !f.is_finite() {
        return Value::String(format!("{NONFINITE}{}", if f.is_nan() { "nan" } else if f > 0.0 { "inf" } else { "-inf" }));
    }
    if f == f.trunc() && f.abs() < 9.0e18 {
        return Value::Number(Number::from(f as i64));
    }
    Number::from_f64(f).map_or(Value::Null, Value::Number)
}

fn unescape_double(body: &[char]) -> R<String> {
    let has_bs = body.contains(&'\\');
    if !has_bs {
        return Ok(string(&fold(body)));
    }
    // `\` + line break: line continuation
    let l = lf(body);
    let mut tmp = vec![];
    let mut i = 0;
    while i < l.len() {
        if l[i] == '\\' && l.get(i + 1) == Some(&'\n') {
            i += 2;
            while i < l.len() && (l[i] == ' ' || l[i] == '\t') {
                i += 1;
            }
        } else {
            tmp.push(l[i]);
            i += 1;
        }
    }
    let s = fold(&tmp);
    let mut out = String::new();
    let mut i = 0;
    while i < s.len() {
        let ch = s[i];
        if ch != '\\' {
            out.push(ch);
            i += 1;
            continue;
        }
        i += 1;
        let e = s.get(i).copied().unwrap_or('\0');
        let hexlen = match e {
            'x' => 2,
            'u' => 4,
            'U' => 8,
            _ => 0,
        };
        if hexlen > 0 {
            let hex: String = s[(i + 1).min(s.len())..(i + 1 + hexlen).min(s.len())].iter().collect();
            let code = if hex.len() == hexlen && hex.chars().all(|c| c.is_ascii_hexdigit()) { u32::from_str_radix(&hex, 16).ok() } else { None };
            match code {
                Some(c) if c <= 0x10ffff => out.push(char::from_u32(c).unwrap_or('\u{fffd}')),
                _ => return Err("invalid escape sequence in a double quoted value".into()),
            }
            i += hexlen + 1;
        } else {
            out.push(match e {
                '0' => '\0',
                'a' => '\x07',
                'b' => '\x08',
                't' => '\t',
                'n' => '\n',
                'v' => '\x0b',
                'f' => '\x0c',
                'r' => '\r',
                'e' => '\x1b',
                ' ' => ' ',
                '"' => '"',
                '/' => '/',
                '\\' => '\\',
                'N' => '\u{85}',
                '_' => '\u{a0}',
                'L' => '\u{2028}',
                'P' => '\u{2029}',
                _ => return Err("unknown escape sequence in a double quoted value".into()),
            });
            i += 1;
        }
    }
    Ok(out)
}

fn is_flow_indicator(c: char) -> bool {
    matches!(c, ',' | '[' | ']' | '{' | '}')
}

struct Reader {
    src: Vec<char>,
    start: usize,
    end: usize,
    lines: Vec<Vec<char>>,
    at: Vec<usize>,
    raw: Vec<usize>,
    i: usize,
}

impl Reader {
    fn new(text: &str, indent: &str) -> Reader {
        let src: Vec<char> = text.chars().collect();
        let end = src.len();
        let indent: Vec<char> = indent.chars().collect();
        let mut lines = vec![];
        let mut at = vec![];
        let mut raw = vec![];
        let mut pos = 0;
        loop {
            let mut e = pos;
            while e < end && src[e] != '\n' && src[e] != '\r' {
                e += 1;
            }
            let mut line: Vec<char> = src[pos..e].to_vec();
            let mut off = pos;
            if !indent.is_empty() && line.starts_with(&indent) {
                line.drain(..indent.len());
                off += indent.len();
            }
            lines.push(line);
            at.push(off);
            raw.push(pos);
            if e >= end {
                break;
            }
            pos = e + if src[e] == '\r' && src.get(e + 1) == Some(&'\n') { 2 } else { 1 };
        }
        Reader { src, start: 0, end, lines, at, raw, i: 0 }
    }

    fn line(&self, i: usize) -> &[char] {
        self.lines.get(i).map_or(&[], |l| l.as_slice())
    }

    fn skip_blank(&mut self) {
        while self.i < self.lines.len() {
            let l = &self.lines[self.i];
            let t = trim(l);
            if !t.is_empty() && t[0] != '#' && trim_end(l) != ['-', '-', '-'] {
                break;
            }
            self.i += 1;
        }
    }

    fn indent(&self, root: bool) -> R<usize> {
        let line = self.line(self.i);
        let mut k = 0;
        while line.get(k) == Some(&' ') {
            k += 1;
        }
        if line.get(k) == Some(&'\t') {
            let text = &line[leading(line)..];
            if root && !is_seq_item(text) && split_key(text).is_none() && !is_block_header(text) {
                return Ok(leading(line));
            }
            return Err("tabs are not allowed for indentation".into());
        }
        Ok(k)
    }

    fn assign(&self, target: &mut YamlMap, key: &str, value: Value) -> R<()> {
        if matches!(key, "__proto__" | "constructor" | "prototype") {
            return Ok(());
        }
        if target.contains_key(key) {
            return Err(format!("duplicated mapping key `{key}`"));
        }
        target.insert(key.to_string(), value);
        Ok(())
    }

    fn scalar(&self, raw: &[char]) -> R<Value> {
        let t = trim(raw);
        let s = string(t);
        let s = s.as_str();
        match s {
            "" | "~" | "null" | "Null" | "NULL" => return Ok(Value::Null),
            "true" | "True" | "TRUE" => return Ok(Value::Bool(true)),
            "false" | "False" | "FALSE" => return Ok(Value::Bool(false)),
            _ => {}
        }
        let c = s.chars().next().unwrap();
        if matches!(c, '!' | '&' | '*') {
            return Err("tags, anchors and aliases (`!`, `&`, `*`) are not supported".into());
        }
        if c == '@' || c == '`' {
            return Err(format!("`{c}` is reserved and cannot start a plain value"));
        }
        if c != '-' && c != '+' && c != '.' && !c.is_ascii_digit() {
            return Ok(Value::String(s.to_string()));
        }
        Ok(match plain_number(s) {
            Some(f) => number_value(f),
            None => Value::String(s.to_string()),
        })
    }

    fn plain_start(&self, text: &[char], after_key: bool) -> R<()> {
        let Some(&c) = text.first() else { return Ok(()) };
        if c == '|' || c == '>' {
            return Err("a line break is expected".into());
        }
        if "]{},%".contains(c) {
            return Err("bad indentation of a mapping entry".into());
        }
        if (c == '-' || c == '?') && (is_sob(text.get(1).copied()) || ((c == '-' || after_key) && text.len() == 1)) {
            return Err("bad indentation of a mapping entry".into());
        }
        Ok(())
    }

    fn printable(&self, start: usize, end: usize) -> R<()> {
        match non_printable(&self.src, start, end) {
            Some(_) => Err("the stream contains non-printable characters".into()),
            None => Ok(()),
        }
    }

    fn printable_quoted(&self, start: usize, end: usize) -> R<()> {
        for i in start..end {
            let c = self.src[i] as u32;
            if c < 0x20 && c != 9 && c != 10 && c != 13 {
                return Err("expected valid JSON character".into());
            }
        }
        Ok(())
    }

    fn skip(&self, mut pos: usize, limit: usize) -> usize {
        let s = &self.src;
        while pos < limit {
            let c = s[pos];
            if is_sob(Some(c)) {
                pos += 1;
            } else if c == '#' && (pos == self.start || is_js_space(s[pos - 1])) {
                let mut e = pos;
                while e < s.len() && s[e] != '\n' && s[e] != '\r' {
                    e += 1;
                }
                pos = e.min(limit);
            } else {
                break;
            }
        }
        pos
    }

    fn flow_entry(&self, is_map: bool, map: &mut YamlMap, list: &mut Vec<Value>, mut pos: usize, limit: usize, depth: usize, separated: bool) -> R<usize> {
        let s = &self.src;
        if !separated {
            return Err("missed comma between flow collection entries".into());
        }
        if s.get(pos) == Some(&',') {
            return Err("expected the node content, but found ','".into());
        }
        if !is_map {
            let (v, p) = self.flow(pos, limit, ",]", depth + 1)?;
            list.push(v);
            return Ok(p);
        }
        let (key, p) = self.flow(pos, limit, ":,}", depth + 1)?;
        pos = self.skip(p, limit);
        let name = key_name(&key);
        let mut value = Value::Null;
        if s.get(pos) == Some(&':') {
            let (v, p) = self.flow(pos + 1, limit, ",}", depth + 1)?;
            value = v;
            pos = p;
        }
        self.assign(map, &name, value)?;
        Ok(pos)
    }

    fn flow(&self, pos: usize, limit: usize, stops: &str, depth: usize) -> R<(Value, usize)> {
        let s = &self.src;
        let mut pos = self.skip(pos, limit);
        let ch = s.get(pos).copied();
        if pos < limit && (ch == Some('{') || ch == Some('[')) {
            if depth + 1 > MAX_DEPTH {
                return Err(format!("nesting is deeper than {MAX_DEPTH} levels"));
            }
            let is_map = ch == Some('{');
            let close = if is_map { '}' } else { ']' };
            let mut map = YamlMap::new();
            let mut list = vec![];
            pos += 1;
            let mut separated = true;
            loop {
                pos = self.skip(pos, limit);
                if pos >= limit {
                    return Err(format!("this `{}` is never closed with `{close}`", ch.unwrap()));
                }
                if s[pos] == close {
                    let v = if is_map { Value::Object(map) } else { Value::Array(list) };
                    return Ok((v, pos + 1));
                }
                pos = self.flow_entry(is_map, &mut map, &mut list, pos, limit, depth, separated)?;
                pos = self.skip(pos, limit);
                separated = s.get(pos) == Some(&',');
                if separated {
                    pos += 1;
                }
            }
        }
        if ch == Some('"') || ch == Some('\'') {
            let Some(next) = quoted_end(s, pos, limit) else {
                return Err(format!("this {} quoted value is never closed", if ch == Some('"') { "double" } else { "single" }));
            };
            let raw = &s[pos + 1..next - 1];
            self.printable_quoted(pos + 1, next - 1)?;
            let value = if ch == Some('"') { unescape_double(raw)? } else { string(&fold(raw)).replace("''", "'") };
            return Ok((Value::String(value), next));
        }
        let mut end = pos;
        let in_flow = !stops.is_empty();
        if in_flow && matches!(ch, Some('>' | '|' | '%')) {
            return Err(format!("`{}` cannot start a plain value inside `{{…}}` or `[…]`", ch.unwrap()));
        }
        if in_flow && (ch == Some('-') || ch == Some('?')) {
            let next = s.get(pos + 1).copied();
            if pos + 1 >= limit || next.is_some_and(is_flow_indicator) || (ch == Some('-') && is_sob(next)) {
                return Err("missed comma between flow collection entries".into());
            }
        }
        while end < limit {
            let c = s[end];
            let hit = stops.contains(c) || (in_flow && ((c == ':' && stops.contains('}')) || is_flow_indicator(c)));
            if hit && (c != ':' || end + 1 >= limit || s.get(end + 1).is_none_or(|n| is_js_space(*n) || is_flow_indicator(*n))) {
                break;
            }
            if c == '#' && end > pos && is_js_space(s[end - 1]) {
                self.printable(pos, end)?;
                let value = self.scalar(&fold(trim(&s[pos..end])))?;
                let mut e = end;
                while e < s.len() && s[e] != '\n' && s[e] != '\r' {
                    e += 1;
                }
                return Ok((value, e.min(limit)));
            }
            end += 1;
        }
        self.printable(pos, end)?;
        let value = self.scalar(&fold(trim(&s[pos..end])))?;
        Ok((value, end))
    }

    fn block_scalar(&mut self, header: &[char], parent_indent: isize) -> R<String> {
        let folded = header.first() == Some(&'>');
        let mut chomp = ' ';
        if header.contains(&'-') {
            chomp = '-';
        } else if header.contains(&'+') {
            chomp = '+';
        }
        let mut indent: isize = match header.iter().find(|c| ('1'..='9').contains(c)) {
            Some(d) => parent_indent + d.to_digit(10).unwrap() as isize,
            None => -1,
        };
        let mut out: Vec<Vec<char>> = vec![];
        while self.i < self.lines.len() {
            let line = self.lines[self.i].clone();
            if trim(&line).is_empty() {
                out.push(vec![]);
                self.i += 1;
                continue;
            }
            let k = leading(&line) as isize;
            if indent == -1 {
                if k <= parent_indent {
                    break;
                }
                indent = k;
            }
            if k < indent {
                break;
            }
            let at = self.at[self.i];
            self.printable(at, at + line.len())?;
            out.push(line[(indent as usize).min(line.len())..].to_vec());
            self.i += 1;
        }
        let mut trailing = 0;
        while out.last().is_some_and(|l| l.is_empty()) {
            out.pop();
            trailing += 1;
        }
        let text: String;
        if folded {
            let mut t = String::new();
            for i in 0..out.len() {
                let cur = &out[i];
                if i > 0 {
                    let prev = &out[i - 1];
                    if cur.is_empty() {
                        t.push('\n');
                    } else if !prev.is_empty() {
                        let lb = |l: &Vec<char>| matches!(l.first(), Some(' ' | '\t'));
                        t.push(if lb(prev) || lb(cur) { '\n' } else { ' ' });
                    }
                }
                t.push_str(&string(cur));
            }
            text = t;
        } else {
            text = out.iter().map(|l| string(l)).collect::<Vec<_>>().join("\n");
        }
        if out.is_empty() {
            return Ok(if chomp == '+' { "\n".repeat(trailing) } else { String::new() });
        }
        Ok(match chomp {
            '-' => text,
            '+' => text + &"\n".repeat(trailing + 1),
            _ => text + "\n",
        })
    }

    fn anchors_mapping(&self, text: &[char], indent: isize) -> bool {
        // `&a` alone
        if !(text.first() == Some(&'&') && text.len() > 1 && !text.iter().any(|c| is_js_space(*c))) {
            return false;
        }
        let mut j = self.i;
        while j < self.lines.len() && trim(&self.lines[j]).is_empty() {
            j += 1;
        }
        let line = self.line(j);
        leading(line) as isize > indent && split_key(trim(line)).is_some()
    }

    fn inline_value(&mut self, rest: &[char], at: usize, indent: isize, depth: usize, after_key: bool) -> R<Value> {
        let first = rest.first().copied();
        if (first == Some('|') || first == Some('>')) && is_block_header(rest) {
            return Ok(Value::String(self.block_scalar(rest, indent)?));
        }
        if matches!(first, Some('{' | '[' | '"' | '\'')) {
            let (value, end) = self.flow(at, self.end, "", depth)?;
            return self.end_flow(value, end);
        }
        let body = strip_comment(rest);
        let mut text: Vec<char> = trim(body).to_vec();
        self.printable(at, at + text.len())?;
        if self.anchors_mapping(&text, indent) {
            return Err("tags, anchors and aliases (`!`, `&`, `*`) are not supported".into());
        }
        self.plain_start(&text, after_key)?;
        if mapping_indicator(&text, true).is_some() {
            return Err("bad indentation of a mapping entry".into());
        }
        let mut commented = body.len() < rest.len();
        let mut broken = false;
        let tabs = indent < 0 && !self.line(self.i - 1).starts_with(&[' ']);
        while self.i < self.lines.len() {
            let line = self.lines[self.i].clone();
            if trim(&line).is_empty() {
                let mut j = self.i;
                while j < self.lines.len() && trim(&self.lines[j]).is_empty() {
                    j += 1;
                }
                if j >= self.lines.len() || leading(&self.lines[j]) as isize <= indent {
                    break;
                }
                text.extend(std::iter::repeat_n('\n', j - self.i));
                broken = true;
                self.i = j;
                continue;
            }
            if leading(&line) as isize <= indent {
                break;
            }
            let from = self.at[self.i] + leading(&line);
            if line[leading(&line)..].first() == Some(&'#') {
                commented = true;
                self.i += 1;
                continue;
            }
            if !tabs && line.first() == Some(&'\t') {
                return Err("tab characters must not be used in indentation".into());
            }
            if commented {
                return Err("bad indentation of a mapping entry".into());
            }
            let line_body = strip_comment(&line);
            let more = trim(line_body);
            if line_body.len() < line.len() {
                commented = true;
            }
            if mapping_indicator(more, false).is_some() {
                return Err("bad indentation of a mapping entry".into());
            }
            self.printable(from, from + more.len())?;
            if !broken {
                text.push(' ');
            }
            text.extend(more);
            broken = false;
            self.i += 1;
        }
        let mut cut = text.len();
        while cut > 0 && text[cut - 1] == '\n' {
            cut -= 1;
        }
        text.truncate(cut);
        self.scalar(&text)
    }

    fn end_flow(&mut self, value: Value, end: usize) -> R<Value> {
        // the line that holds `end`
        let mut line = self.i - 1;
        while line + 1 < self.raw.len() && self.raw[line + 1] <= end {
            line += 1;
        }
        let mut te = end;
        while te < self.end && self.src[te] != '\n' && self.src[te] != '\r' {
            te += 1;
        }
        let tail = strip_comment(&self.src[end..te.min(self.end)]);
        if !trim(tail).is_empty() {
            return Err("unexpected content after a value".into());
        }
        self.i = line + 1;
        Ok(value)
    }

    fn block(&mut self, min_indent: isize, depth: usize) -> R<Value> {
        self.skip_blank();
        if self.i >= self.lines.len() {
            return Ok(Value::Null);
        }
        let indent = self.indent(depth == 0)?;
        if (indent as isize) < min_indent {
            return Ok(Value::Null);
        }
        let line_at = self.at[self.i] + indent;
        if depth + 1 > MAX_DEPTH {
            return Err(format!("nesting is deeper than {MAX_DEPTH} levels"));
        }
        let raw = self.lines[self.i].clone();
        let line = raw[indent.min(raw.len())..].to_vec();

        if is_seq_item(&line) {
            let mut out = vec![];
            while self.i < self.lines.len() {
                self.skip_blank();
                if self.i >= self.lines.len() {
                    break;
                }
                if self.indent(false)? != indent {
                    break;
                }
                let cur = self.lines[self.i][indent.min(self.lines[self.i].len())..].to_vec();
                if !is_seq_item(&cur) {
                    break;
                }
                let rest = &cur[1..];
                let pad = leading(rest) + 1;
                let rest_at = self.at[self.i] + indent + pad;
                let body = trim(strip_comment(rest)).to_vec();
                if body.is_empty() {
                    self.i += 1;
                    out.push(self.block(indent as isize + 1, depth + 1)?);
                } else if split_key(&body).is_some() || is_seq_item(&body) {
                    let mut nl = vec![' '; indent + pad];
                    nl.extend(&rest[leading(rest)..]);
                    self.lines[self.i] = nl;
                    out.push(self.block((indent + pad) as isize, depth + 1)?);
                } else {
                    self.i += 1;
                    out.push(self.inline_value(trim(rest), rest_at, indent as isize, depth + 1, false)?);
                }
            }
            return Ok(Value::Array(out));
        }

        if split_key(&line).is_none() {
            self.i += 1;
            let tab = raw[..indent.min(raw.len())].iter().position(|c| *c == '\t').map_or(-1, |p| p as isize);
            let min = min_indent.max(tab);
            return self.inline_value(trim(&line), line_at, min - 1, depth, false);
        }

        let mut out = YamlMap::new();
        while self.i < self.lines.len() {
            self.skip_blank();
            if self.i >= self.lines.len() {
                break;
            }
            let k = self.indent(false)?;
            if k < indent {
                break;
            }
            if k > indent {
                return Err("bad indentation of a mapping entry".into());
            }
            let cur = self.lines[self.i][indent.min(self.lines[self.i].len())..].to_vec();
            let Some((key_len, length)) = split_key(&cur) else {
                return Err("can not read a block mapping entry".into());
            };
            let key_at = self.at[self.i] + indent;
            let key_end = key_at + key_len;
            let (kv, _) = self.flow(key_at, key_end, "", depth)?;
            let key = key_name(&kv);
            let rest = cur[length.min(cur.len())..].to_vec();
            let rest_at = key_at + length;
            self.i += 1;
            let mut value = Value::Null;
            if trim(strip_comment(&rest)).is_empty() {
                self.skip_blank();
                if self.i < self.lines.len() {
                    let next = self.indent(false)?;
                    let nl = &self.lines[self.i];
                    let seq = is_seq_item(&nl[next.min(nl.len())..]);
                    if next > indent || (seq && next == indent) {
                        value = self.block(if seq { indent as isize } else { indent as isize + 1 }, depth + 1)?;
                    }
                }
            } else {
                value = self.inline_value(trim(&rest), rest_at, indent as isize, depth + 1, true)?;
            }
            self.assign(&mut out, &key, value)?;
        }
        Ok(Value::Object(out))
    }

    fn read(&mut self) -> R<Value> {
        let mut from = self.skip(self.start, self.end);
        // a document-start marker
        let mut l = 0;
        while l + 1 < self.raw.len() && self.raw[l + 1] <= from {
            l += 1;
        }
        if from == self.at[l] && trim_end(self.line(l)) == ['-', '-', '-'] {
            from = self.skip(from + 3, self.end);
        }
        let ch = self.src.get(from).copied();
        if from < self.end && (ch == Some('{') || ch == Some('[')) {
            let (value, end) = self.flow(from, self.end, "", 0)?;
            let rest = self.skip(end, self.end);
            if rest >= self.end {
                return Ok(value);
            }
        }
        let value = self.block(0, 0)?;
        self.skip_blank();
        if self.i < self.lines.len() && trim(&self.lines[self.i]) != ['.', '.', '.'] {
            return Err("end of the stream or a document separator is expected".into());
        }
        Ok(value)
    }
}

fn is_block_header(s: &[char]) -> bool {
    // /^[|>][-+0-9]*\s*(?:#.*)?$/
    if !matches!(s.first(), Some('|' | '>')) {
        return false;
    }
    let mut i = 1;
    while i < s.len() && (s[i] == '-' || s[i] == '+' || s[i].is_ascii_digit()) {
        i += 1;
    }
    while i < s.len() && is_js_space(s[i]) {
        i += 1;
    }
    i >= s.len() || s[i] == '#'
}

fn key_name(v: &Value) -> String {
    if nonfinite(v).is_some() {
        return js_string(v);
    }
    match v {
        Value::String(s) => s.clone(),
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::Array(a) => a.iter().map(key_name).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// Read `text` as YAML (js-yaml JSON-schema semantics). `indent` is a fence indent removed from
/// every line. The first error is returned.
pub(crate) fn parse(text: &str, indent: &str) -> R<Value> {
    parse_at(text, indent).map_err(|(e, _)| e)
}

/// [`parse`], and with the error the byte offset in `text` of the start of the line the reader
/// had reached when it gave up
pub(crate) fn parse_at(text: &str, indent: &str) -> Result<Value, (String, usize)> {
    let mut r = Reader::new(text, indent);
    if r.src.contains(&'\0') {
        return Err(("null byte is not allowed in input".into(), 0));
    }
    r.read().map_err(|e| {
        let line = r.i.min(r.raw.len().saturating_sub(1));
        let chars = r.raw.get(line).copied().unwrap_or(0);
        let bytes: usize = text.chars().take(chars).map(char::len_utf8).sum();
        (e, bytes)
    })
}

/// JavaScript truthiness of a YAML value
pub(crate) fn js_truthy(v: &Value) -> bool {
    if let Some(f) = nonfinite(v) {
        return !f.is_nan();
    }
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|f| f != 0.0 && !f.is_nan()),
        Value::String(s) => !s.is_empty(),
        _ => true,
    }
}

/// JavaScript `String(value)` of a YAML value
pub(crate) fn js_string(v: &Value) -> String {
    if let Some(f) = nonfinite(v) {
        return if f.is_nan() { "NaN".into() } else if f > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    match v {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => n.to_string(),
        Value::String(s) => s.clone(),
        Value::Array(a) => a.iter().map(|x| if x.is_null() { String::new() } else { js_string(x) }).collect::<Vec<_>>().join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// JavaScript `Number(value)`; NaN is None
#[allow(dead_code)]
pub(crate) fn js_number(v: &Value) -> Option<f64> {
    if let Some(f) = nonfinite(v) {
        return Some(f);
    }
    match v {
        Value::Null => Some(0.0),
        Value::Bool(b) => Some(*b as u8 as f64),
        Value::Number(n) => n.as_f64(),
        Value::String(s) => {
            let t: String = s.chars().skip_while(|c| is_js_space(*c)).collect();
            let t = t.trim_end_matches(is_js_space);
            if t.is_empty() {
                return Some(0.0);
            }
            for (p, r) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
                if let Some(d) = t.strip_prefix(p) {
                    return if !d.is_empty() && d.chars().all(|c| c.is_digit(r)) { u128::from_str_radix(d, r).ok().map(|x| x as f64) } else { None };
                }
            }
            match t {
                "Infinity" | "+Infinity" => return Some(f64::INFINITY),
                "-Infinity" => return Some(f64::NEG_INFINITY),
                _ => {}
            }
            // decimal literal only (Rust also accepts `inf`, `nan`, `infinity`)
            if t.bytes().all(|c| c.is_ascii_digit() || matches!(c, b'.' | b'e' | b'E' | b'+' | b'-')) && t.bytes().any(|c| c.is_ascii_digit()) {
                t.parse::<f64>().ok()
            } else {
                None
            }
        }
        Value::Array(a) => match a.len() {
            0 => Some(0.0),
            1 => js_number(&Value::String(js_string(&a[0]))),
            _ => None,
        },
        Value::Object(_) => None,
    }
}
