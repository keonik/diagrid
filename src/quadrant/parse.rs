//! The quadrant parser (`packages/diagram-quadrant/src/parser/parser.ts`) and the model builder
//! (v12's `quadrantDb`).

use super::lex::*;
use super::model::*;
use crate::chartkit::prep::Prepared;
use crate::chartkit::scan::{EOF, ERROR, NEWLINE, Tok};
use crate::chartkit::text::decode_placeholders;
use crate::chartkit::yaml::is_js_space;

type R<T> = Result<T, String>;

fn is_text_start(k: u16) -> bool {
    matches!(k, PUNCTUATION | AMP | NUM | ALPHA | COMMA | PLUS | EQUALS | MULT | DOT | BRKT | UNDERSCORE | UNICODE_TEXT)
}
fn is_label_start(k: u16) -> bool {
    is_text_start(k) || k == STR || k == MD_STR
}
fn is_text_more(k: u16) -> bool {
    is_text_start(k) || k == SPACE || k == MINUS
}
fn is_class_name(k: u16) -> bool {
    matches!(k, ALPHA | NUM | MINUS | COMMA | COLON | AMP | BRKT | MULT | UNICODE_TEXT)
}
fn is_style_part(k: u16) -> bool {
    matches!(k, ALPHA | NUM | COLON | SPACE | BRKT | MINUS)
}
fn is_eol(k: u16) -> bool {
    matches!(k, NEWLINE | SEMI | T_EOF)
}
fn is_glue(k: u16) -> bool {
    matches!(k, STRING_START | STRING_END | MD_STRING_START | MD_STRING_END | ACC_DESCR_MULTILINE | ACC_DESCR_MULTILINE_END | CLASS_MARKER | POINT_COMMA | POINT_END)
}

struct P<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    pos: usize,
}

impl P<'_> {
    fn kind(&self) -> u16 {
        self.toks[self.pos].kind
    }
    fn next(&mut self) {
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        while self.pos + 1 < self.toks.len() && is_glue(self.toks[self.pos].kind) {
            self.pos += 1;
        }
    }
    fn raw_at(&self, i: usize) -> &str {
        let t = self.toks[i];
        let end = t.e.min(self.text.len() - 1).max(t.s.min(self.text.len() - 1));
        &self.text[t.s.min(end)..end]
    }
    /// the current token's text with its placeholders decoded, consumed
    fn take(&mut self) -> String {
        let v = decode_placeholders(self.raw_at(self.pos)).into_owned();
        self.next();
        v
    }
    fn raw(&mut self) -> String {
        let v = self.raw_at(self.pos).to_string();
        self.next();
        v
    }
    fn kind_after(&self, i: usize) -> u16 {
        self.toks.get(i + 1).map_or(EOF, |t| t.kind)
    }
    fn fail<T>(&self, what: &str) -> R<T> {
        let t = self.toks[self.pos];
        let line = self.text[..t.s.min(self.text.len())].matches('\n').count() + 1;
        let found = if is_eol(t.kind) { "the end of the line".to_string() } else { format!("`{}`", self.raw_at(self.pos).trim().chars().take(24).collect::<String>()) };
        Err(format!("Line {line}: expected {what}, found {found}"))
    }
    fn expect(&mut self, ok: impl Fn(u16) -> bool, what: &str) -> R<String> {
        if !ok(self.kind()) {
            return self.fail(what);
        }
        Ok(self.take())
    }
    fn eol(&self) -> R<()> {
        if is_eol(self.kind()) { Ok(()) } else { self.fail("a line break or `;`") }
    }

    /// jison's `text`: a word, a string or a markdown string, then words, blanks and `-`
    fn text(&mut self) -> R<Text> {
        let k = self.kind();
        if !is_label_start(k) {
            return self.fail("a label");
        }
        if k == STR || k == MD_STR {
            let close = if k == STR { STRING_END } else { MD_STRING_END };
            if self.kind_after(self.pos) != close {
                return Err(format!("Unclosed string at line {}", self.text[..self.toks[self.pos].s].matches('\n').count() + 1));
            }
        }
        let mut text = self.raw();
        while is_text_more(self.kind()) {
            text.push_str(&self.raw());
        }
        Ok(Text { text: decode_placeholders(&text).into_owned(), markdown: k == MD_STR })
    }

    fn style(&mut self) -> R<String> {
        let mut raw = self.expect(is_style_part, "a style such as `radius: 10`")?;
        while is_style_part(self.kind()) {
            raw.push_str(&self.take());
        }
        let text = raw.trim_matches(is_js_space).to_string();
        if self.kind() == COMMA || is_eol(self.kind()) {
            apply_style(&text, &mut Styles::default())?;
        }
        Ok(text)
    }

    fn styles(&mut self) -> R<Vec<String>> {
        let mut out = vec![self.style()?];
        while self.kind() == COMMA {
            self.next();
            out.push(self.style()?);
        }
        Ok(out)
    }
}

fn is_hex(v: &str) -> bool {
    let h = v.strip_prefix('#').unwrap_or(v);
    (h.len() == 6 || h.len() == 3) && h.bytes().all(|c| c.is_ascii_hexdigit())
}

/// one style, checked as v12's `parseStyles`: split at the first `:` with its blanks
fn apply_style(style: &str, out: &mut Styles) -> R<()> {
    let t = style.trim_matches(is_js_space);
    let (key, v) = match t.find(':') {
        None => (t, ""),
        Some(i) => {
            let key = t[..i].trim_end_matches(is_js_space);
            let rest = t[i + 1..].trim_start_matches(is_js_space);
            // the value runs to the next `\s*:\s*`
            let v = match rest.find(':') {
                Some(j) => rest[..j].trim_end_matches(is_js_space),
                None => rest,
            };
            (key, v)
        }
    };
    match key {
        "radius" | "stroke-width" => {
            let digits = if key == "radius" { v } else { v.strip_suffix("px").unwrap_or("\u{0}") };
            if digits.is_empty() || !digits.bytes().all(|c| c.is_ascii_digit()) {
                return Err(format!("`{key}` is not valid: `{v}`"));
            }
            let n: f64 = digits.parse().unwrap_or(f64::INFINITY);
            if key == "radius" { out.radius = Some(n) } else { out.stroke_width = Some(n) }
        }
        "color" | "stroke-color" => {
            if !is_hex(v) {
                return Err(format!("`{key}` takes a hex colour; `{v}` is not valid"));
            }
            if key == "color" { out.color = Some(v.to_string()) } else { out.stroke_color = Some(v.to_string()) }
        }
        _ => return Err(format!("`{key}` is not a point style")),
    }
    Ok(())
}

pub(super) fn parse(prep: &Prepared, max_nodes: usize) -> R<Document> {
    if !crate::chartkit::detect_start(&prep.text).starts_with("quadrantChart") {
        return Err("not a quadrant chart".into());
    }
    let toks = lex(&prep.text);
    let mut p = P { text: &prep.text, toks, pos: 0 };
    while p.pos + 1 < p.toks.len() && is_glue(p.toks[p.pos].kind) {
        p.pos += 1;
    }
    // header: `{ eol | SPACE } QUADRANT`
    while p.kind() == SPACE || is_eol(p.kind()) {
        if p.kind() == EOF {
            break;
        }
        p.next();
    }
    if p.kind() != QUADRANT {
        return p.fail("`quadrantChart`");
    }
    p.next();

    let mut doc = Document {
        title: None,
        acc_title: String::new(),
        acc_descr: String::new(),
        quadrants: [None, None, None, None],
        x_axis: None,
        y_axis: None,
        points: Vec::new(),
        classes: Vec::new(),
    };
    let mut title: Option<String> = None;
    loop {
        let k = p.kind();
        if k == EOF {
            break;
        }
        if k == SPACE || is_eol(k) {
            p.next();
            continue;
        }
        match k {
            TITLE | ACC_TITLE | ACC_DESCR => {
                p.next();
                let v = p.take().trim_matches(is_js_space).to_string();
                p.eol()?;
                match k {
                    TITLE => title = Some(v),
                    ACC_TITLE => doc.acc_title = v,
                    _ => doc.acc_descr = collapse_indent(&v),
                }
            }
            ACC_DESCR_MULTILINE_VALUE => {
                let first = p.pos;
                let v = p.take().trim_matches(is_js_space).to_string();
                if p.kind_after(first) != ACC_DESCR_MULTILINE_END {
                    return Err("Unclosed description: `accDescr {` has no closing `}`".into());
                }
                p.eol()?;
                doc.acc_descr = collapse_indent(&v);
            }
            X_AXIS | Y_AXIS => {
                p.next();
                let label = p.text()?;
                let mut end: Option<Text> = None;
                let mut arrow = false;
                if p.kind() == AXIS_DELIM {
                    arrow = true;
                    p.next();
                    if is_label_start(p.kind()) {
                        end = Some(p.text()?);
                    }
                }
                p.eol()?;
                let slot = if k == X_AXIS { &mut doc.x_axis } else { &mut doc.y_axis };
                let axis = slot.get_or_insert_with(Axis::default);
                let suffix = if arrow && end.is_none() { " \u{27f6} " } else { "" };
                axis.start = Some(Text { text: format!("{}{suffix}", label.text).trim_matches(is_js_space).to_string(), markdown: label.markdown });
                if let Some(e) = end {
                    axis.end = Some(Text { text: e.text.trim_matches(is_js_space).to_string(), markdown: e.markdown });
                }
            }
            k if (QUADRANT_1..QUADRANT_1 + 4).contains(&k) => {
                p.next();
                let label = p.text()?;
                p.eol()?;
                doc.quadrants[(k - QUADRANT_1) as usize] = Some(Text { text: label.text.trim_matches(is_js_space).to_string(), markdown: label.markdown });
            }
            CLASSDEF => {
                p.next();
                if p.kind() != SPACE {
                    return p.fail("a blank and a class name");
                }
                p.next();
                let mut name = p.expect(is_class_name, "a class name")?;
                while is_class_name(p.kind()) {
                    name.push_str(&p.take());
                }
                if p.kind() != SPACE {
                    return p.fail("a blank and styles");
                }
                p.next();
                let mut styles = Styles::default();
                for s in p.styles()? {
                    apply_style(&s, &mut styles)?;
                }
                p.eol()?;
                match doc.classes.iter_mut().find(|(n, _)| *n == name) {
                    Some((_, c)) => c.styles = styles,
                    None => doc.classes.push((name, Class { styles })),
                }
            }
            k if is_label_start(k) => {
                let label = p.text()?;
                let class_name = if p.kind() == CLASS_NAME { Some(p.take()) } else { None };
                if p.kind() != POINT_START {
                    return p.fail("`: [x, y]`");
                }
                p.next();
                let x = p.expect(|k| k == POINT_X, "a coordinate from 0 to 1")?;
                let y = p.expect(|k| k == POINT_Y, "a coordinate from 0 to 1")?;
                let mut styles = Styles::default();
                if is_style_part(p.kind()) {
                    for s in p.styles()? {
                        apply_style(&s, &mut styles)?;
                    }
                }
                p.eol()?;
                if doc.points.len() + 1 > max_nodes {
                    return Err(format!("The chart has more than {max_nodes} points."));
                }
                doc.points.push(Point { label: Text { text: label.text.trim_matches(is_js_space).to_string(), markdown: label.markdown }, class_name, x, y, styles });
            }
            _ => return p.fail("a statement such as `title`, `x-axis`, `quadrant-1` or `classDef`"),
        }
    }
    doc.title = match title {
        Some(t) => Some(t),
        None => prep.title.clone(),
    };
    let _ = ERROR;
    Ok(doc)
}

/// `.replace(/\n\s+/g, '\n')`
fn collapse_indent(s: &str) -> String {
    if !s.contains('\n') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        out.push(c);
        if c == '\n' {
            while it.peek().is_some_and(|c| is_js_space(*c)) {
                it.next();
            }
        }
    }
    out
}
