//! The XY chart parser (`packages/diagram-xychart/src/parser/{parser,build}.ts`) and the model
//! builder (v12's `xychartDb`).

use super::lex::*;
use super::model::*;
use crate::chartkit::prep::Prepared;
use crate::chartkit::scan::{EOF, Tok};
use crate::chartkit::text::{decode_placeholders, js_num};
use crate::chartkit::yaml::is_js_space;

type R<T> = Result<T, String>;

fn is_alpha_num(k: u16) -> bool {
    matches!(k, AMP | NUM | ALPHA | PLUS | EQUALS | MULT | DOT | BRKT | MINUS | UNDERSCORE)
}
fn is_text_start(k: u16) -> bool {
    is_alpha_num(k) || k == STR
}
fn is_eol(k: u16) -> bool {
    matches!(k, crate::chartkit::scan::NEWLINE | SEMI | T_EOF)
}
fn is_statement_start(k: u16) -> bool {
    matches!(k, TITLE | X_AXIS | Y_AXIS | LINE | BAR | ACC_TITLE | ACC_DESCR | ACC_DESCR_MULTILINE_VALUE)
}
fn is_after_statement(k: u16) -> bool {
    is_eol(k) || is_statement_start(k) || k == EOF
}
fn is_glue(k: u16) -> bool {
    matches!(k, STRING_START | STRING_END | ACC_DESCR_MULTILINE | ACC_DESCR_MULTILINE_END | DEAD_MD | BLANKS)
}

struct P<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    pos: usize,
    last: usize,
    points: usize,
    max_nodes: usize,
}

impl P<'_> {
    fn kind(&self) -> u16 {
        self.toks[self.pos].kind
    }
    fn skip(&mut self) {
        while self.pos + 1 < self.toks.len() && is_glue(self.toks[self.pos].kind) {
            self.pos += 1;
        }
    }
    fn next(&mut self) {
        self.last = self.pos;
        if self.pos + 1 < self.toks.len() {
            self.pos += 1;
        }
        self.skip();
    }
    fn raw_at(&self, i: usize) -> &str {
        let t = self.toks[i];
        let end = t.e.min(self.text.len() - 1).max(t.s.min(self.text.len() - 1));
        &self.text[t.s.min(end)..end]
    }
    fn take(&mut self) -> String {
        let v = decode_placeholders(self.raw_at(self.pos)).into_owned();
        self.next();
        v
    }
    fn kind_after(&self, i: usize) -> u16 {
        self.toks.get(i + 1).map_or(EOF, |t| t.kind)
    }
    fn fail<T>(&self, what: &str) -> R<T> {
        let t = self.toks[self.pos];
        let line = self.text[..t.s.min(self.text.len())].matches('\n').count() + 1;
        let found = if is_eol(t.kind) || t.kind == EOF { "the end of the line".to_string() } else { format!("`{}`", self.raw_at(self.pos).trim().chars().take(24).collect::<String>()) };
        Err(format!("Line {line}: expected {what}, found {found}"))
    }
    fn expect(&mut self, k: u16, what: &str) -> R<String> {
        if self.kind() != k {
            return self.fail(what);
        }
        Ok(self.take())
    }
    fn end(&self, what: &str) -> R<()> {
        if is_after_statement(self.kind()) { Ok(()) } else { self.fail(what) }
    }
    fn closed(&self) -> R<()> {
        if self.kind_after(self.pos) == STRING_END {
            Ok(())
        } else {
            Err(format!("Unclosed string at line {}", self.text[..self.toks[self.pos].s].matches('\n').count() + 1))
        }
    }
    fn blanks_before(&self, i: usize) -> bool {
        (self.last + 1..i).any(|j| self.toks[j].kind == BLANKS)
    }
    /// jison's `text`: a run of `alphaNumToken`s, or a string
    fn text(&mut self, what: &str) -> R<(String, bool)> {
        if !is_text_start(self.kind()) {
            return self.fail(what);
        }
        if self.kind() == STR {
            self.closed()?;
            return Ok((self.take(), true));
        }
        let mut text = self.take();
        while is_alpha_num(self.kind()) {
            let gap = self.blanks_before(self.pos);
            if gap {
                text.push(' ');
            }
            text.push_str(&self.take());
        }
        Ok((text, false))
    }
}

struct PlotNode {
    kind: &'static str,
    name: String,
    points: Vec<(f64, String)>,
}

enum AxisData {
    Band(Vec<String>),
    Range(f64, f64),
}

/// v12's DB, statement by statement
struct Builder {
    x: XAxis,
    y_title: String,
    y_min: f64,
    y_max: f64,
    has_x: bool,
    has_y: bool,
    plots: Vec<Plot>,
}

impl Builder {
    fn new() -> Self {
        Builder { x: XAxis::Band { title: String::new(), categories: vec![] }, y_title: String::new(), y_min: f64::INFINITY, y_max: f64::NEG_INFINITY, has_x: false, has_y: false, plots: vec![] }
    }
    fn set_x_title(&mut self, t: &str) {
        let t = t.trim_matches(is_js_space).to_string();
        match &mut self.x {
            XAxis::Band { title, .. } | XAxis::Linear { title, .. } => *title = t,
        }
    }
    fn set_x_range(&mut self, min: f64, max: f64) {
        self.x = XAxis::Linear { title: self.x.title().to_string(), min, max };
        self.has_x = true;
    }
    fn set_x_band(&mut self, cats: Vec<String>) {
        self.x = XAxis::Band { title: self.x.title().to_string(), categories: cats.iter().map(|c| c.trim_matches(is_js_space).to_string()).collect() };
        self.has_x = true;
    }
    fn set_y_range(&mut self, min: f64, max: f64) {
        self.y_min = min;
        self.y_max = max;
        self.has_y = true;
    }
    fn add_plot(&mut self, n: &PlotNode) {
        let values: Vec<f64> = n.points.iter().map(|p| p.0).collect();
        let data = self.transform(&values);
        let point_labels = if n.kind == "line" {
            let labels: Vec<String> = n.points.iter().map(|p| if p.1.is_empty() { String::new() } else { p.1.trim_matches(is_js_space).to_string() }).collect();
            labels.iter().any(|l| !l.is_empty()).then_some(labels)
        } else {
            None
        };
        let index = self.plots.len();
        self.plots.push(Plot { kind: n.kind, name: n.name.trim_matches(is_js_space).to_string(), index, values, data, point_labels });
    }
    fn transform(&mut self, values: &[f64]) -> Vec<Datum> {
        if values.is_empty() {
            return vec![];
        }
        if !self.has_x {
            let (pmin, pmax) = match &self.x {
                XAxis::Linear { min, max, .. } => (*min, *max),
                _ => (f64::INFINITY, f64::NEG_INFINITY),
            };
            self.set_x_range(pmin.min(1.0), pmax.max(values.len() as f64));
        }
        let data: &[f64] = match &self.x {
            XAxis::Band { categories, .. } if values.len() > categories.len() => &values[..categories.len()],
            _ => values,
        };
        if !self.has_y {
            for v in data {
                self.y_min = self.y_min.min(*v);
                self.y_max = self.y_max.max(*v);
            }
        }
        match &self.x {
            XAxis::Band { categories, .. } => categories.iter().enumerate().map(|(i, c)| Datum { x: c.clone(), y: data.get(i).copied() }).collect(),
            XAxis::Linear { min, max, .. } => {
                if data.len() == 1 {
                    return vec![Datum { x: js_num(*min), y: Some(data[0]) }];
                }
                let step = (max - min) / (data.len() as f64 - 1.0);
                data.iter().enumerate().map(|(i, y)| Datum { x: js_num(min + i as f64 * step), y: Some(*y) }).collect()
            }
        }
    }
}

fn is_markdown(t: &str) -> bool {
    t.len() >= 2 && t.starts_with('`') && t.ends_with('`') && !t[1..t.len() - 1].contains('`')
}

pub(super) fn parse(prep: &Prepared, max_nodes: usize) -> R<Document> {
    let start = crate::chartkit::detect_start(&prep.text);
    // `/^\s*xychart/`
    if !start.starts_with("xychart") {
        return Err("not an XY chart".into());
    }
    let toks = lex(&prep.text);
    let mut p = P { text: &prep.text, toks, pos: 0, last: 0, points: 0, max_nodes };
    p.skip();

    // header: `{ eol | Header }`
    let mut orientation: Option<&'static str> = None;
    loop {
        let k = p.kind();
        if is_eol(k) {
            p.next();
        } else if k == XYCHART {
            p.next();
            if p.kind() == ORIENTATION {
                let w = p.take();
                orientation = Some(if w == "horizontal" { "horizontal" } else { "vertical" });
            } else if !is_after_statement(p.kind()) && p.kind() != XYCHART {
                return p.fail("`vertical` or `horizontal`, or a statement");
            }
        } else {
            break;
        }
    }

    let mut b = Builder::new();
    let mut title: Option<String> = None;
    let (mut acc_title, mut acc_descr) = (String::new(), String::new());
    loop {
        let k = p.kind();
        if k == EOF {
            break;
        }
        if is_eol(k) {
            p.next();
            continue;
        }
        match k {
            TITLE => {
                p.next();
                let (t, _) = p.text("a title such as `Sales` or `\"Sales 2024\"`")?;
                p.end("a line break or `;`")?;
                title = Some(t.trim_matches(is_js_space).to_string());
            }
            ACC_TITLE | ACC_DESCR => {
                p.next();
                let v = p.take().trim_matches(is_js_space).to_string();
                p.end("a line break or `;`")?;
                if k == ACC_TITLE { acc_title = v } else { acc_descr = collapse_indent(&v) }
            }
            ACC_DESCR_MULTILINE_VALUE => {
                let v = p.take().trim_matches(is_js_space).to_string();
                p.end("a line break or `;`")?;
                acc_descr = collapse_indent(&v);
            }
            X_AXIS | Y_AXIS => {
                let x = k == X_AXIS;
                p.next();
                let mut ttl: Option<String> = None;
                let mut data: Option<AxisData> = None;
                if is_text_start(p.kind()) {
                    ttl = Some(p.text("")?.0);
                }
                if x && p.kind() == SQ_START {
                    p.next();
                    let mut cats = vec![p.text("a category such as `jan` or `\"Q1 2024\"`")?.0];
                    while p.kind() == COMMA {
                        p.next();
                        cats.push(p.text("a category such as `jan` or `\"Q1 2024\"`")?.0);
                    }
                    p.expect(SQ_END, "`,` and a category, or `]`")?;
                    data = Some(AxisData::Band(cats));
                } else if p.kind() == NUMBER {
                    let min = p.take();
                    p.expect(ARROW, "`-->` and the end of the range")?;
                    let max = p.expect(NUMBER, "a number such as `12`, `-3.5` or `.25`")?;
                    data = Some(AxisData::Range(min.parse().unwrap_or(f64::NAN), max.parse().unwrap_or(f64::NAN)));
                } else if ttl.is_none() {
                    return p.fail("an axis title, categories or a range");
                }
                p.end("a line break or `;`")?;
                let t = ttl.unwrap_or_default();
                if x {
                    match data {
                        Some(AxisData::Band(c)) => b.set_x_band(c),
                        Some(AxisData::Range(a, z)) => b.set_x_range(a, z),
                        None => {}
                    }
                    b.set_x_title(&t);
                } else {
                    if let Some(AxisData::Range(a, z)) = data {
                        b.set_y_range(a, z);
                    }
                    b.y_title = t.trim_matches(is_js_space).to_string();
                }
            }
            LINE | BAR => {
                p.next();
                let name = if is_text_start(p.kind()) { p.text("")?.0 } else { String::new() };
                p.expect(SQ_START, "`[` and the values, such as `[1, 2, 3]`")?;
                let mut points = vec![];
                loop {
                    let v = p.expect(NUMBER, "a number such as `12`, `-3.5` or `.25`")?;
                    let mut label = String::new();
                    if p.kind() == STR {
                        p.closed()?;
                        label = p.take();
                    }
                    p.points += 1;
                    if p.points > p.max_nodes {
                        return Err(format!("The chart has more than {} data points.", p.max_nodes));
                    }
                    points.push((v.parse().unwrap_or(f64::NAN), label));
                    if p.kind() == COMMA {
                        p.next();
                    } else {
                        break;
                    }
                }
                p.expect(SQ_END, "a point label, `,` and a value, or `]`")?;
                p.end("a line break or `;`")?;
                b.add_plot(&PlotNode { kind: if k == LINE { "line" } else { "bar" }, name, points });
            }
            _ => return p.fail("a statement such as `title`, `x-axis`, `y-axis`, `bar`, `line`, `accTitle:` or `accDescr`"),
        }
    }
    if b.plots.is_empty() {
        return Err("No Plot to render, please provide a plot with some data".into());
    }
    let empty = b.y_min > b.y_max && !b.has_y;
    let y_axis = YAxis { kind: "linear", title: b.y_title.clone(), min: if empty { 0.0 } else { b.y_min }, max: if empty { 0.0 } else { b.y_max }, explicit: b.has_y };
    let in_text = title.clone().unwrap_or_default();
    let title = match title {
        Some(t) => Some(t),
        None => prep.title.clone(),
    };
    let mut markdown: Vec<String> = Vec::new();
    let mut texts: Vec<String> = vec![in_text, b.x.title().to_string(), y_axis.title.clone()];
    if let XAxis::Band { categories, .. } = &b.x {
        texts.extend(categories.iter().cloned());
    }
    for pl in &b.plots {
        texts.push(pl.name.clone());
        if let Some(l) = &pl.point_labels {
            texts.extend(l.iter().cloned());
        }
    }
    for t in texts {
        if is_markdown(&t) && !markdown.contains(&t) {
            markdown.push(t);
        }
    }
    Ok(Document { orientation, title, acc_title, acc_descr, x_axis: b.x, y_axis, plots: b.plots, markdown_strings: (!markdown.is_empty()).then_some(markdown) })
}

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
