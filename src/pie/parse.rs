//! The pie lexer and parser: `packages/diagram-pie/src/parser/{lexer,parser}.ts`.

use std::collections::HashMap;

use super::model::{Document, Section};
use crate::chartkit::prep::Prepared;
use crate::chartkit::scan::{self, Lx, Tok, ACC_DESCR, ACC_TITLE, ERROR, EOF, NEWLINE, OWN, STRING, TITLE};
use crate::chartkit::text;

const PIE: u16 = OWN;
const SHOW_DATA: u16 = OWN + 1;
const COLON: u16 = OWN + 2;
const NUMBER: u16 = OWN + 3;

/// NUMBER_PIE: `-?[0-9]+\.[0-9]+(?!\.)` or `-?(0|[1-9][0-9]*)(?!\.)`, with the regex's backtracking
fn number(lx: &mut Lx, p: usize) -> Option<usize> {
    let s = if lx.at(p) == b'-' { p + 1 } else { p };
    if !lx.at(s).is_ascii_digit() {
        return None;
    }
    let d = lx.digits(s);
    if lx.at(d) == b'.' && lx.at(d + 1).is_ascii_digit() {
        let f = lx.digits(d + 1);
        if lx.at(f) != b'.' {
            return Some(f);
        }
        if f - (d + 1) >= 2 {
            return Some(f - 1);
        }
    }
    if lx.at(s) == b'0' {
        return if lx.at(s + 1) == b'.' { None } else { Some(s + 1) };
    }
    if lx.at(d) != b'.' {
        return Some(d);
    }
    if d - s >= 2 { Some(d - 1) } else { None }
}

fn lex(text: &str) -> Vec<Tok> {
    scan::run(text, &[scan::YAML, scan::DIRECTIVE, scan::COMMENT], |lx, p| {
        let c = lx.at(p);
        if let Some(e) = lx.keyword("showData", p) {
            return Some((SHOW_DATA, e));
        }
        if let Some(e) = lx.keyword("pie", p) {
            return Some((PIE, e));
        }
        if c == b':' {
            return Some((COLON, p + 1));
        }
        if c == b'-' || c.is_ascii_digit() {
            if let Some(e) = number(lx, p) {
                return Some((NUMBER, e));
            }
        }
        if let Some(r) = lx.accessibility(p) {
            return Some(r);
        }
        if c == b'"' || c == b'\'' {
            if let Some(e) = lx.string(p, c) {
                return Some((STRING, e));
            }
        }
        lx.common(p, true)
    })
}

struct P<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    i: usize,
}

impl P<'_> {
    fn kind(&self) -> u16 {
        self.toks[self.i].kind
    }
    fn raw(&self, j: usize) -> std::borrow::Cow<'_, str> {
        text::cook(&self.text[self.toks[j].s..self.toks[j].e])
    }
    fn expect(&mut self, kind: u16, what: &str) -> Result<usize, String> {
        if self.kind() == kind {
            self.i += 1;
            Ok(self.i - 1)
        } else {
            Err(self.unexpected(what))
        }
    }
    fn unexpected(&self, what: &str) -> String {
        let t = self.toks[self.i];
        let line = self.text[..t.s].matches('\n').count() + 1;
        let found = if t.kind == EOF || t.kind == NEWLINE { "the end of the line".to_string() } else { format!("`{}`", self.raw(self.i).chars().take(24).collect::<String>()) };
        format!("Line {line}: expected {what}, found {found}")
    }
    fn line_end(&mut self) -> Result<(), String> {
        match self.kind() {
            EOF => Ok(()),
            NEWLINE => {
                self.i += 1;
                Ok(())
            }
            _ => Err(self.unexpected("a line break")),
        }
    }
}

pub(super) fn parse(prep: &Prepared, max_nodes: usize) -> Result<Document, String> {
    let toks = lex(&prep.text);
    if !crate::chartkit::detect_start(&prep.text).starts_with("pie") {
        return Err("not a pie chart".into());
    }
    let mut p = P { text: &prep.text, toks, i: 0 };
    while p.kind() == NEWLINE {
        p.i += 1;
    }
    p.expect(PIE, "`pie`")?;
    let mut show_data = false;
    if p.kind() == SHOW_DATA {
        p.i += 1;
        show_data = true;
    }
    let (mut title, mut acc_title, mut acc_descr) = (String::new(), String::new(), String::new());
    let mut sections: Vec<Section> = Vec::new();
    let mut seen: HashMap<String, ()> = HashMap::new();
    let mut count = 0usize;
    loop {
        match p.kind() {
            EOF => break,
            NEWLINE => p.i += 1,
            TITLE | ACC_TITLE | ACC_DESCR => {
                let k = p.kind();
                let image = p.raw(p.i).into_owned();
                let v = match k {
                    TITLE => &mut title,
                    ACC_TITLE => &mut acc_title,
                    _ => &mut acc_descr,
                };
                *v = match k {
                    TITLE => text::title_value(&image),
                    ACC_TITLE => text::acc_title_value(&image),
                    _ => text::acc_descr_value(&image),
                };
                p.i += 1;
                p.line_end()?;
            }
            STRING => {
                let s = p.i;
                p.i += 1;
                p.expect(COLON, "`:` and a value")?;
                let v = p.expect(NUMBER, "a value such as `42` or `3.5`")?;
                let raw = p.raw(s).into_owned();
                let label = text::string_value(&raw);
                let markdown = text::is_markdown_string(&raw);
                let value: f64 = p.raw(v).parse().unwrap_or(f64::NAN);
                count += 1;
                if count > max_nodes {
                    return Err(format!("The chart has more than {max_nodes} sections."));
                }
                if value < 0.0 {
                    return Err(format!("\"{label}\" has invalid value: {value}. Negative values are not allowed in pie charts. All slice values must be >= 0."));
                }
                if value.is_finite() && seen.insert(label.clone(), ()).is_none() {
                    sections.push(Section { label, markdown, value });
                }
                p.line_end()?;
            }
            ERROR => return Err(p.unexpected("a section such as `\"Dogs\" : 42`")),
            _ => return Err(p.unexpected("a section, `title`, `accTitle:` or `accDescr`")),
        }
    }
    let title = if title.is_empty() { prep.title.clone().filter(|t| !t.is_empty()) } else { Some(title) };
    Ok(Document { show_data, sections, title, acc_title, acc_descr })
}
