//! The kanban parser: the rules of Mermaid 13's shared indentation-tree parser (`start`,
//! `statement`, `stop`) over the lexer's tokens, and the model `kanbanDb` built (items, columns,
//! `@{ … }` data, decorations). It stops at the first problem: Mermaid rejects the same texts.

use serde::Serialize;
use serde_json::Value;

use super::lex::{K, Tok, lex};
use crate::boardkit::entities::decode_placeholders;
use crate::boardkit::js::{char_at, is_word_byte, js_trim, spaces};
use crate::boardkit::yaml::{self, is_js_space, js_string, js_truthy};

type R<T> = Result<T, String>;

/// One item of the board: a column or a card.
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Item {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    /// the indent width as written (tabs count 1)
    pub level: usize,
    #[serde(rename = "isColumn")]
    pub is_column: bool,
    /// index into `columns` of its column: its own for a column
    pub column: usize,
    #[serde(rename = "parentId", skip_serializing_if = "Option::is_none")]
    pub parent_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assigned: Option<String>,
    /// `text` for a string, `other` for any other YAML value (then `priority` is its source text)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(rename = "priorityKind", skip_serializing_if = "Option::is_none")]
    pub priority_kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub classes: Vec<String>,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Column {
    /// index into `items` of the column item
    pub item: usize,
    /// indexes into `items` of its cards, in source order
    pub cards: Vec<usize>,
}

/// What Mermaid's parser builds for a kanban board (its `KanbanModel`, minus AST ids and
/// warnings).
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Document {
    pub items: Vec<Item>,
    pub columns: Vec<Column>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
}

fn is_blank(c: char) -> bool {
    c == ' ' || c == '\t'
}

fn is_line_end(c: char) -> bool {
    matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

/// `match.trim().replace(/[\t ]{2,}/g, ' ')`
fn one_line(text: &str) -> String {
    let t = js_trim(text);
    let mut out = String::with_capacity(t.len());
    let mut run = 0;
    for c in t.chars() {
        if is_blank(c) {
            run += 1;
            if run == 1 {
                out.push(c);
            } else if run == 2 {
                out.pop();
                out.push(' ');
            }
        } else {
            run = 0;
            out.push(c);
        }
    }
    out
}

/// `.replace(/^\s*/gm, '')`: the whitespace at each line start goes, and a run of it takes the
/// empty lines after it along
fn drop_line_starts(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let n = text.len();
    loop {
        i = spaces(text, i);
        let from = i;
        while i < n && !is_line_end(char_at(text, i).unwrap()) {
            i += char_at(text, i).unwrap().len_utf8();
        }
        if i >= n {
            out.push_str(&text[from..]);
            return out;
        }
        i += char_at(text, i).unwrap().len_utf8();
        out.push_str(&text[from..i]);
    }
}

/// `.replace(/\s+$/gm, '')`: in each whitespace run, the part before its last line end goes (all
/// of it at the end of the text). A run with no line end after its first character stays.
fn drop_line_ends(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    let n = text.len();
    while i < n {
        let from = i;
        while i < n && crate::boardkit::js::space_len(text, i) == 0 {
            i += char_at(text, i).unwrap().len_utf8();
        }
        out.push_str(&text[from..i]);
        let a = i;
        i = spaces(text, i);
        if i == n {
            break;
        }
        // the last line end of the run after its first character, or `a`
        let first = char_at(text, a).map_or(1, char::len_utf8);
        let mut cut = a;
        let mut j = i;
        while j > a + first {
            let prev = text[..j].chars().next_back().unwrap();
            if is_line_end(prev) {
                cut = j - prev.len_utf8();
                break;
            }
            j -= prev.len_utf8();
        }
        out.push_str(&text[cut..i]);
    }
    out
}

fn acc_title_value(image: &str) -> String {
    let k = image.find("accTitle").unwrap_or(0);
    let c = image[k..].find(':').map_or(0, |x| k + x);
    one_line(&image[c + 1..])
}

fn acc_descr_value(image: &str) -> String {
    let mut j = image.find("accDescr").unwrap_or(0) + 8;
    while image[j..].starts_with(|c: char| is_blank(c)) {
        j += 1;
    }
    if image[j..].starts_with(':') {
        return one_line(&image[j + 1..]);
    }
    let open = image[j..].find('{').map_or(0, |x| j + x + 1);
    let close = image.rfind('}').unwrap_or(image.len());
    let body = if open <= close { &image[open..close] } else { "" };
    let s = drop_line_ends(&drop_line_starts(body));
    // `[\t ]{2,}` as one space, then `[\n\r]{2,}` as one line break
    let mut out = String::with_capacity(s.len());
    let mut run_blank = 0;
    let mut run_nl = 0;
    for c in s.chars() {
        if is_blank(c) {
            run_nl = 0;
            run_blank += 1;
            if run_blank == 1 {
                out.push(c);
            } else if run_blank == 2 {
                out.pop();
                out.push(' ');
            }
        } else if c == '\n' || c == '\r' {
            run_blank = 0;
            run_nl += 1;
            if run_nl == 1 {
                out.push(c);
            } else if run_nl == 2 {
                out.pop();
                out.push('\n');
            }
        } else {
            run_blank = 0;
            run_nl = 0;
            out.push(c);
        }
    }
    out
}

fn entities_back(s: &str) -> String {
    s.replace("ﬂ°°", "&#").replace("ﬂ°", "&").replace("¶ß", ";")
}

fn from_placeholders(v: Value) -> Value {
    match v {
        Value::String(s) => Value::String(entities_back(&s)),
        Value::Array(a) => Value::Array(a.into_iter().map(from_placeholders).collect()),
        Value::Object(m) => Value::Object(m.into_iter().map(|(k, v)| (entities_back(&k), from_placeholders(v))).collect()),
        other => other,
    }
}

/// `&name;` / `&#123;` as v12's `encodeEntities` wrote them: `ﬂ°name¶ß` / `ﬂ°°123¶ß`
fn encode_entities(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = String::with_capacity(s.len());
    let mut i = 0;
    let mut done = 0;
    while i < b.len() {
        if b[i] == b'&' {
            let mut j = i + 1;
            let num = b.get(j) == Some(&b'#');
            if num {
                j += 1;
            }
            let w = j;
            while j < b.len() && is_word_byte(b[j]) {
                j += 1;
            }
            if j > w && b.get(j) == Some(&b';') {
                out.push_str(&s[done..i]);
                out.push_str(if num { "ﬂ°°" } else { "ﬂ°" });
                out.push_str(&s[w..j]);
                out.push_str("¶ß");
                done = j + 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    out.push_str(&s[done..]);
    out
}

/// the end of the flow collection that starts at `from` (`[` or `{`) in `text`, past its closer
/// (or the text's end when it is never closed)
fn flow_end(text: &str, from: usize) -> usize {
    let (mut depth, mut quote) = (0i32, None::<char>);
    for (i, c) in text[from..].char_indices() {
        match quote {
            Some(q) => {
                if c == q {
                    quote = None;
                }
            }
            None => match c {
                '"' | '\'' => quote = Some(c),
                '[' | '{' => depth += 1,
                ']' | '}' => {
                    depth -= 1;
                    if depth <= 0 {
                        return from + i + 1;
                    }
                }
                _ => {}
            },
        }
    }
    text.len()
}

/// where the value of `key` is in the YAML data `text` (`start`, `end` offsets)
fn value_range(text: &str, multiline: bool, key: &str) -> Option<(usize, usize)> {
    let unquote = |k: &str| -> String {
        let k = k.trim();
        if k.len() >= 2 && ((k.starts_with('"') && k.ends_with('"')) || (k.starts_with('\'') && k.ends_with('\''))) { k[1..k.len() - 1].to_string() } else { k.to_string() }
    };
    if !multiline {
        // a flow mapping's body: split at top-level commas
        let (mut depth, mut quote) = (0i32, None::<char>);
        let mut start = 0;
        let mut segs: Vec<(usize, usize)> = vec![];
        for (i, c) in text.char_indices() {
            match quote {
                Some(q) => {
                    if c == q {
                        quote = None;
                    }
                }
                None => match c {
                    '"' | '\'' => quote = Some(c),
                    '[' | '{' => depth += 1,
                    ']' | '}' => depth -= 1,
                    ',' if depth == 0 => {
                        segs.push((start, i));
                        start = i + 1;
                    }
                    _ => {}
                },
            }
        }
        segs.push((start, text.len()));
        for (s, e) in segs {
            let seg = &text[s..e];
            let (mut d, mut q, mut at) = (0i32, None::<char>, None);
            for (i, c) in seg.char_indices() {
                match q {
                    Some(qq) => {
                        if c == qq {
                            q = None;
                        }
                    }
                    None => match c {
                        '"' | '\'' => q = Some(c),
                        '[' | '{' => d += 1,
                        ']' | '}' => d -= 1,
                        ':' if d == 0 => {
                            at = Some(i);
                            break;
                        }
                        _ => {}
                    },
                }
            }
            if let Some(i) = at {
                if unquote(&seg[..i]) == key {
                    let v = &seg[i + 1..];
                    let lead = v.len() - v.trim_start_matches(is_js_space).len();
                    let vs = s + i + 1 + lead;
                    let ve = s + i + 1 + v.trim_end_matches(is_js_space).len();
                    return Some((vs, ve.max(vs)));
                }
            }
        }
        return None;
    }
    let indent = |l: &str| l.chars().take_while(|c| *c == ' ').count();
    let mut off = 0;
    let lines: Vec<(usize, &str)> = text.split('\n').map(|l| { let o = off; off += l.len() + 1; (o, l) }).collect();
    let base = lines.iter().find(|(_, l)| !l.trim().is_empty() && !l.trim_start().starts_with('#')).map_or(0, |(_, l)| indent(l));
    for (li, (lo, line)) in lines.iter().enumerate() {
        if indent(line) != base {
            continue;
        }
        let rest = line.trim_start();
        let Some(ci) = rest.find(':') else { continue };
        if unquote(&rest[..ci]) != key {
            continue;
        }
        let after = lo + indent(line) + ci + 1;
        let v = &text[after..lo + line.len()];
        let lead = v.len() - v.trim_start_matches(' ').len();
        let vs = after + lead;
        let mut vline = &text[vs..lo + line.len()];
        if let Some(h) = vline.find(" #") {
            vline = &vline[..h];
        }
        let vline = vline.trim_end_matches(is_js_space);
        if !vline.is_empty() {
            let end = if vline.starts_with(['[', '{']) { flow_end(text, vs) } else { vs + vline.len() };
            let end = text[vs..end].trim_end_matches(is_js_space).len() + vs;
            return Some((vs, end));
        }
        // the value is on the lines below, indented deeper
        let mut first: Option<usize> = None;
        let mut last_end = 0;
        for (o, l) in &lines[li + 1..] {
            if l.trim().is_empty() {
                continue;
            }
            let ind = indent(l);
            if ind > base || (ind == base && l.trim_start().starts_with("- ")) {
                first.get_or_insert(o + ind);
                last_end = o + l.trim_end_matches(is_js_space).len();
            } else {
                break;
            }
        }
        return first.map(|f| (f, last_end.max(f)));
    }
    None
}

/// the YAML text of the value of `key` in the data `text` (which follows `prefix` columns on its
/// first line when it was read in place), as the author wrote it: `valueText`, the
/// value's lines, the first one padded to its column, each losing the indent they share
fn value_text(text: &str, multiline: bool, key: &str, prefix: usize) -> String {
    let Some((s, e)) = value_range(text, multiline, key) else { return String::new() };
    let line_start = text[..s].rfind('\n').map_or(0, |x| x + 1);
    // read in place, the first line of the data sits after its `@{` in the source line
    let column = s - line_start + if line_start == 0 { prefix } else { 0 };
    let padded = format!("{}{}", " ".repeat(column), &text[s..e]);
    let lines: Vec<&str> = padded.split('\n').collect();
    let cut = lines.iter().filter(|l| !l.trim().is_empty()).map(|l| l.chars().take_while(|c| is_js_space(*c)).count()).min().unwrap_or(0);
    lines.iter().map(|l| { let n = l.chars().take_while(|c| is_js_space(*c)).count().min(cut); &l[l.char_indices().nth(n).map_or(l.len(), |(i, _)| i)..] }).collect::<Vec<_>>().join("\n")
}

struct Parser<'a> {
    t: &'a str,
    toks: Vec<Tok>,
    /// index of the current significant token
    i: usize,
    max_nodes: usize,
    items: Vec<Item>,
    columns: Vec<Column>,
    by_id: std::collections::HashMap<String, usize>,
    active: Option<usize>,
    count: usize,
    base: usize,
    shallow: bool,
    last: Option<usize>,
    acc_title: String,
    acc_descr: String,
    after_blank: bool,
    header_seen: bool,
}

fn cook(t: &str, tok: Tok) -> String {
    decode_placeholders(&t[tok.s..tok.e]).into_owned()
}

impl<'a> Parser<'a> {
    fn skip(&mut self) {
        while self.i < self.toks.len() && self.toks[self.i].k.skipped() {
            self.i += 1;
        }
    }
    /// the kind at the cursor; None at the end of the tokens
    fn kind(&self) -> Option<K> {
        self.toks.get(self.i).map(|t| t.k)
    }
    fn next(&mut self) -> usize {
        let j = self.i;
        self.i += 1;
        self.skip();
        j
    }
    fn raw(&self, j: usize) -> String {
        cook(self.t, self.toks[j])
    }
    fn describe(&self) -> String {
        match self.toks.get(self.i) {
            None | Some(Tok { k: K::Eof, .. }) => "the end of the text".into(),
            Some(tok) if tok.k == K::Newline => "a line break".into(),
            Some(tok) => format!("`{}`", js_trim(&self.t[tok.s..tok.e]).chars().take(24).collect::<String>()),
        }
    }
    fn fail<T>(&self, expected: &str) -> R<T> {
        Err(format!("Expected {expected}, got {}.", self.describe()))
    }
    fn is_stop(&self) -> bool {
        matches!(self.kind(), Some(K::Newline | K::Eof | K::SpaceLine))
    }
    fn at_end(&self) -> bool {
        self.i >= self.toks.len()
    }

    fn start(&mut self) -> R<()> {
        self.skip();
        if self.kind() == Some(K::SpaceLine) {
            self.next();
            while matches!(self.kind(), Some(K::SpaceLine | K::Newline)) {
                self.next();
            }
        }
        if self.kind() != Some(K::Kanban) {
            return self.fail("`kanban`: a kanban board starts with `kanban`");
        }
        self.header_seen = true;
        self.next();
        if self.kind() == Some(K::Newline) {
            self.next();
        }
        Ok(())
    }

    fn document(&mut self) -> R<()> {
        loop {
            if self.at_end() {
                return Ok(());
            }
            self.statement()?;
            self.stop()?;
        }
    }

    fn separator(&mut self) {
        if self.at_end() {
            return;
        }
        self.next();
        while matches!(self.kind(), Some(K::Newline | K::Eof)) {
            self.next();
        }
    }

    fn stop(&mut self) -> R<()> {
        if self.is_stop() {
            self.separator();
            return Ok(());
        }
        if self.at_end() {
            return Err("The text ends inside an icon, a shape, a string or shape data.".into());
        }
        // a bare `:::` took the line break
        let bare_class = self.i > 0 && self.toks[self.i - 1].k == K::ClassEnd;
        if self.after_blank || bare_class {
            return Err(format!("Expected a line break, got {}: a line may not follow two blank or comment lines in a row, one right after `kanban`, or a bare `:::`.", self.describe()));
        }
        self.fail("a line break")
    }

    fn statement(&mut self) -> R<()> {
        let Some(kind) = self.kind() else { return Ok(()) };
        self.after_blank = false;
        if kind == K::SpaceList {
            let j = self.next();
            let tok = self.toks[j];
            let indent = self.t[tok.s..tok.e].encode_utf16().count();
            let Some(n) = self.kind() else { return Ok(()) };
            if self.content(n, indent)? {
                return Ok(());
            }
            if n == K::SpaceList && self.i > 0 && self.toks[self.i - 1].k == K::ClassEnd {
                return Err("Expected a line break after a bare `:::`.".into());
            }
            if !self.is_stop() {
                return self.fail("an item such as `todo` or `id[text]`, or a `::icon(…)` or `:::class` line");
            }
            return Ok(());
        }
        if kind == K::SpaceLine {
            self.next();
            self.after_blank = true;
            return Ok(());
        }
        if !self.content(kind, 0)? {
            return self.fail("an item such as `todo` or `id[text]`, or a `::icon(…)` or `:::class` line");
        }
        Ok(())
    }

    fn content(&mut self, kind: K, indent: usize) -> R<bool> {
        match kind {
            K::NodeId | K::NodeDStart => self.node(indent)?,
            K::Icon | K::Class => self.decoration()?,
            K::AccTitle | K::AccDescr => self.accessibility()?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn node(&mut self, indent: usize) -> R<()> {
        let mut node_id: Option<String> = None;
        if self.kind() == Some(K::NodeId) {
            let j = self.next();
            node_id = Some(self.raw(j));
        }
        let mut text = node_id.clone().unwrap_or_default();
        let mut has_shape = false;
        let mut markdown = false;
        if self.kind() == Some(K::NodeDStart) {
            self.next();
            if self.kind() != Some(K::NodeDescr) {
                if self.at_end() {
                    return Err("The text ends inside a shape.".into());
                }
                return self.fail("the text of the item");
            }
            let at = self.i;
            let j = self.next();
            text = self.raw(j);
            has_shape = true;
            markdown = at > 0 && self.toks[at - 1].k == K::MdStringStart;
            if self.kind() != Some(K::NodeDEnd) {
                if self.at_end() {
                    return Err("The text ends inside a shape.".into());
                }
                return self.fail("the closer of the shape");
            }
            self.next();
        }
        let mut data: Option<(Value, bool, String, usize)> = None;
        if self.kind().is_some_and(K::is_data) {
            data = self.shape_data()?;
        }
        self.add_item(node_id, text, has_shape, markdown, indent, data)
    }

    /// `shapeData`: the `SHAPE_DATA` tokens joined, then read as YAML as `addNode` did. The map,
    /// whether the data was written over lines, and the YAML text read
    fn shape_data(&mut self) -> R<Option<(Value, bool, String, usize)>> {
        let mut text = String::new();
        let mut closed = false;
        let mut placed = false;
        let mut starts = 0;
        let mut breaks = false;
        let mut prefix = 0;
        while let Some(k) = self.kind().filter(|k| k.is_data()) {
            let j = self.i;
            let tok = self.toks[j];
            let raw = &self.t[tok.s..tok.e];
            if raw.contains("ﬂ°") {
                placed = true;
            }
            match k {
                K::ShapeDataStart => {
                    starts += 1;
                    prefix = tok.s - self.t[..tok.s].rfind('\n').map_or(0, |x| x + 1) + 2;
                }
                K::ShapeDataStr => {
                    // a line break in a quoted value reads as `<br/>`: /\n\s*/g
                    let c = decode_placeholders(raw);
                    let mut i = 0;
                    let b = c.as_bytes();
                    let mut seg = 0;
                    while i < b.len() {
                        if b[i] == b'\n' {
                            breaks = true;
                            text.push_str(&c[seg..i]);
                            text.push_str("<br/>");
                            i = spaces(&c, i + 1);
                            seg = i;
                        } else {
                            i += 1;
                        }
                    }
                    text.push_str(&c[seg..]);
                }
                _ => text.push_str(&decode_placeholders(raw)),
            }
            self.next();
            closed = self.i > 0 && self.toks[self.i - 1].k == K::ShapeDataEnd;
        }
        if !closed {
            if self.at_end() {
                return Err("The text ends inside shape data.".into());
            }
            return self.fail("`}`");
        }
        let multiline = text.contains('\n') || text.contains('\r');
        let data = if placed { encode_entities(&text) } else { text.clone() };
        let wrapped = if multiline { format!("{data}\n") } else { format!("{{\n{data}\n}}") };
        // read where it stands (not as `{\n…\n}`) when the data is the source's own text
        let prefix = if starts == 1 && !breaks && !placed && !text.contains('#') { prefix } else { 0 };
        let value = yaml::parse(&wrapped, "").map_err(|e| format!("Invalid YAML: {e}"))?;
        let value = if placed { from_placeholders(value) } else { value };
        if value.is_null() {
            return Err("The `@{ … }` data is empty or `null`.".into());
        }
        let Value::Object(map) = &value else { return Ok(None) };
        if let Some(shape) = map.get("shape") {
            if js_truthy(shape) {
                let ok = matches!(shape, Value::String(s) if *s == s.to_lowercase() && !s.contains('_') && yaml::nonfinite(shape).is_none());
                if !ok {
                    return Err(format!("No such shape: {}. Shape names are lower case, with no `_`.", js_string(shape)));
                }
            }
        }
        Ok(Some((value, multiline, data, prefix)))
    }

    fn apply_data(item: &mut Item, data: &Option<(Value, bool, String, usize)>) {
        let Some((Value::Object(m), multiline, text, prefix)) = data else { return };
        let get = |k: &str| m.get(k).filter(|v| js_truthy(v));
        if let Some(v) = get("label") {
            item.label = js_string(v);
            item.markdown = false;
        }
        if let Some(v) = get("icon") {
            item.icon = Some(js_string(v));
        }
        if let Some(v) = get("assigned") {
            item.assigned = Some(js_string(v));
        }
        if let Some(v) = get("ticket") {
            item.ticket = Some(js_string(v));
        }
        if let Some(v) = get("priority") {
            if let Value::String(s) = v {
                item.priority = Some(s.clone());
                item.priority_kind = Some("text");
            } else {
                item.priority = Some(entities_back(&value_text(text, *multiline, "priority", *prefix)));
                item.priority_kind = Some("other");
            }
        }
    }

    fn add_item(&mut self, node_id: Option<String>, text: String, has_shape: bool, markdown: bool, indent: usize, data: Option<(Value, bool, String, usize)>) -> R<()> {
        let id = node_id.unwrap_or_else(|| text.clone());
        let first = self.count == 0;
        if first {
            self.base = indent;
        }
        // v12's `getSection` throws at any item after one indented less than the first
        if self.shallow {
            return Err("Items without section detected: an item is indented less than the first column.".into());
        }
        self.count += 1;
        if self.count > self.max_nodes {
            return Err(format!("The board has more than {} items (columns and cards), the limit.", self.max_nodes));
        }
        let is_column = first || indent == self.base;
        let existing = if is_column { self.by_id.get(&id).copied() } else { None };
        if let Some(ci) = existing {
            let idx = self.columns[ci].item;
            let item = &mut self.items[idx];
            if has_shape {
                item.label = text;
                item.markdown = markdown;
            }
            Self::apply_data(item, &data);
            self.last = Some(idx);
            self.active = Some(ci);
            return Ok(());
        }
        let col = if is_column { self.columns.len() } else { self.active.unwrap_or(0) };
        let mut item = Item { id: id.clone(), label: text, markdown, level: indent, is_column, column: col, parent_id: None, ticket: None, assigned: None, priority: None, priority_kind: None, icon: None, classes: vec![] };
        Self::apply_data(&mut item, &data);
        if indent < self.base {
            self.shallow = true;
        }
        let index = self.items.len();
        if is_column {
            self.by_id.insert(id, col);
            self.columns.push(Column { item: index, cards: vec![] });
            self.active = Some(col);
        } else if let Some(c) = self.columns.get_mut(col) {
            item.parent_id = Some(self.items[c.item].id.clone());
            c.cards.push(index);
        }
        self.items.push(item);
        self.last = Some(index);
        Ok(())
    }

    fn accessibility(&mut self) -> R<()> {
        let title = self.kind() == Some(K::AccTitle);
        let j = self.next();
        let kind = if title { "accTitle" } else { "accDescr" };
        let raw = self.raw(j);
        let image = format!("{kind}{}", raw.get(kind.len()..).unwrap_or(""));
        if !title && !image.ends_with('}') && image.get(8..).is_some_and(|r| r.trim_start_matches(is_blank).starts_with('{')) {
            return Err("Unclosed description: `accDescr {` has no closing `}`.".into());
        }
        if title {
            self.acc_title = acc_title_value(&image);
        } else {
            self.acc_descr = acc_descr_value(&image);
        }
        Ok(())
    }

    fn decoration(&mut self) -> R<()> {
        let icon = self.kind() == Some(K::Icon);
        let j = self.next();
        let text = self.raw(j);
        let Some(last) = self.last else {
            return Err(format!("{} line decorates the item before it, and there is none here.", if icon { "An `::icon(…)`" } else { "A `:::class`" }));
        };
        if icon {
            self.items[last].icon = Some(text);
        } else {
            self.items[last].classes = text.split(['\t', '\n', '\u{c}', '\r', ' ']).filter(|w| !w.is_empty()).map(str::to_string).collect();
        }
        Ok(())
    }
}

pub(crate) fn parse_prepared(t: &str, max_nodes: usize) -> R<Document> {
    let toks = lex(t)?;
    let mut p = Parser {
        t,
        toks,
        i: 0,
        max_nodes,
        items: vec![],
        columns: vec![],
        by_id: Default::default(),
        active: None,
        count: 0,
        base: 0,
        shallow: false,
        last: None,
        acc_title: String::new(),
        acc_descr: String::new(),
        after_blank: false,
        header_seen: false,
    };
    p.start()?;
    p.document()?;
    let _ = (is_js_space, p.header_seen);
    Ok(Document { items: p.items, columns: p.columns, acc_title: p.acc_title, acc_descr: p.acc_descr })
}
