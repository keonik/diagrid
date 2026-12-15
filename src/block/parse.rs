//! Mermaid's block grammar over its tokens, and the model builder it drives:
//!
//! ```text
//! diagram   = BLOCK statement { statement } EOF
//! statement = node { link node } | columns | space | composite | classDef | class | style
//! composite = ("block:" node [SIZE] { link node } | "block") statement { statement } "end"
//! ```
//!
//! A block written again merges into the first; `class` applies to a block declared later, `style`
//! after every statement.

use std::collections::HashMap;

use super::lex::{T, Tok, lex};
use super::model::{Block, ClassDef, Document, Edge};
use super::Limits;
use crate::sankey::util::cook;
use crate::shared::yaml::is_js_space;

const MAX_SPAN: f64 = 1_000.0;
const MAX_SPACE_CELLS: f64 = 100_000.0;
const MAX_DEPTH: usize = 100;

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

fn shape_type(s: &str) -> &'static str {
    match s {
        "[]" => "square",
        "()" => "round",
        "(())" => "circle",
        ">]" => "rect_left_inv_arrow",
        "{}" => "diamond",
        "{{}}" => "hexagon",
        "([])" => "stadium",
        "[[]]" => "subroutine",
        "[()]" => "cylinder",
        "((()))" => "doublecircle",
        "[//]" => "lean_right",
        "[\\\\]" => "lean_left",
        "[/\\]" => "trapezoid",
        "[\\/]" => "inv_trapezoid",
        "<[]>" => "block_arrow",
        _ => "na",
    }
}

fn arrow_end(c: Option<char>) -> &'static str {
    match c {
        Some('>') => "arrow_point",
        Some('x') => "arrow_cross",
        Some('o') => "arrow_circle",
        _ => "",
    }
}

fn arrow_start(c: Option<char>) -> &'static str {
    match c {
        Some('<') => "arrow_point",
        Some('x') => "arrow_cross",
        Some('o') => "arrow_circle",
        _ => "arrow_open",
    }
}

/// start arrow, end arrow, thickness and pattern of a link such as `-->`, `<==x` or `-.-`
fn decode_link(link: &str) -> (&'static str, &'static str, &'static str, &'static str) {
    let t = js_trim(link);
    if t == "-->" {
        return ("arrow_open", "arrow_point", "normal", "solid");
    }
    let b = t.as_bytes();
    let (mut thick, mut dotted) = (false, false);
    for w in b.windows(2) {
        if w == b"==" {
            thick = true;
        } else if w == b".-" {
            dotted = true;
        }
    }
    let start = if t.is_empty() { "arrow_open" } else { arrow_start(t.chars().next()) };
    let end = if t.is_empty() { "" } else { arrow_end(t.chars().next_back()) };
    (start, end, if thick { "thick" } else { "normal" }, if dotted { "dotted" } else { "solid" })
}

fn class_styles(css: &str) -> (Vec<String>, Vec<String>) {
    let (mut styles, mut text) = (Vec::new(), Vec::new());
    for attrib in css.split(',') {
        let fixed = match attrib.find(';') {
            Some(i) => format!("{}{}", &attrib[..i], &attrib[i + 1..]),
            None => attrib.to_string(),
        };
        let fixed = js_trim(&fixed).to_string();
        if attrib.contains("color") {
            text.push(fixed.replacen("fill", "bgFill", 1).replacen("color", "fill", 1));
        }
        styles.push(fixed);
    }
    (styles, text)
}

/// a block while the tree is built: children are indexes into the arena
struct Open {
    b: Block,
    kids: Vec<usize>,
}

struct Builder {
    arena: Vec<Open>,
    top: Vec<usize>,
    by_id: HashMap<String, usize>,
    pending_classes: HashMap<String, Vec<String>>,
    class_defs: Vec<ClassDef>,
    class_def_ix: HashMap<String, usize>,
    styles: Vec<(Vec<String>, String)>,
    edges: Vec<Edge>,
    edge_counts: HashMap<(String, String), usize>,
    columns: f64,
    generated: usize,
    next_color: usize,
}

struct Parts {
    name: String,
    typ: Option<String>,
    label: Option<String>,
    markdown: bool,
    directions: Option<Vec<String>>,
}

impl Builder {
    fn next_id(&mut self) -> String {
        self.generated += 1;
        format!("id-{}", self.generated)
    }

    fn span(v: f64) -> f64 {
        if v == 0.0 {
            1.0
        } else if v > MAX_SPAN {
            MAX_SPAN
        } else {
            v
        }
    }

    fn take_classes(&mut self, id: &str) -> Vec<String> {
        self.pending_classes.remove(id).unwrap_or_default()
    }

    fn register(&mut self, b: Block, into: Option<usize>, limits: &Limits) -> Result<usize, String> {
        let ix = self.arena.len();
        self.by_id.insert(b.id.clone(), ix);
        self.arena.push(Open { b, kids: Vec::new() });
        match into {
            Some(p) => self.arena[p].kids.push(ix),
            None => self.top.push(ix),
        }
        if self.arena.len() > limits.max_nodes {
            return Err(format!("The diagram has more than {} blocks, the limit.", limits.max_nodes));
        }
        Ok(ix)
    }

    fn blank(&mut self, id: String, typ: &'static str, label: String, span: f64) -> Block {
        let classes = self.take_classes(&id);
        Block { id, r#type: typ, label, markdown: false, span, columns: None, cells: None, directions: None, classes, styles: Vec::new(), anonymous: false, color_index: None, children: Vec::new() }
    }

    fn merge(&mut self, ix: usize, typ: &'static str, label: String, markdown: bool) {
        let b = &mut self.arena[ix].b;
        if typ != "na" {
            b.r#type = typ;
        }
        if label == b.id {
            return;
        }
        b.label = label;
        b.markdown = markdown;
    }

    fn mention(&mut self, p: &Parts, span: Option<f64>, into: Option<usize>, limits: &Limits) -> Result<(), String> {
        let typ = p.typ.as_deref().map_or("na", shape_type);
        let label = match &p.label {
            Some(l) if !l.is_empty() => l.clone(),
            _ => p.name.clone(),
        };
        if let Some(&ix) = self.by_id.get(&p.name) {
            self.merge(ix, typ, label, p.markdown);
            return Ok(());
        }
        let mut b = self.blank(p.name.clone(), typ, label, span.unwrap_or(1.0));
        b.directions = p.directions.as_ref().map(|d| d.iter().map(|s| js_trim(s).to_string()).collect());
        b.markdown = p.markdown;
        self.register(b, into, limits)?;
        Ok(())
    }

    fn header(&mut self, p: &Parts, span: Option<f64>, into: Option<usize>, limits: &Limits) -> Result<usize, String> {
        if let Some(&ix) = self.by_id.get(&p.name) {
            self.merge(ix, "composite", p.label.clone().unwrap_or_default(), p.markdown);
            if self.arena[ix].b.color_index.is_none() {
                self.arena[ix].b.color_index = Some(self.next_color);
                self.next_color += 1;
            }
            return Ok(ix);
        }
        let mut b = self.blank(p.name.clone(), "composite", p.label.clone().unwrap_or_default(), span.unwrap_or(1.0));
        b.directions = p.directions.as_ref().map(|d| d.iter().map(|s| js_trim(s).to_string()).collect());
        b.markdown = p.markdown;
        b.color_index = Some(self.next_color);
        self.next_color += 1;
        self.register(b, into, limits)
    }

    fn edge(&mut self, start: &str, end: &str, link: &str, label: Option<String>, markdown: bool, limits: &Limits) -> Result<(), String> {
        let n = {
            let c = self.edge_counts.entry((start.to_string(), end.to_string())).or_insert(0);
            *c += 1;
            *c
        };
        let (a, e, t, pat) = decode_link(link);
        self.edges.push(Edge { id: format!("{n}-{start}-{end}"), start: start.into(), end: end.into(), label: label.unwrap_or_default(), markdown, arrow_type_start: a, arrow_type_end: e, thickness: t, pattern: pat });
        if self.edges.len() > limits.max_edges {
            return Err(format!("The diagram has more than {} edges, the limit.", limits.max_edges));
        }
        Ok(())
    }

    fn add_class(&mut self, name: &str, class: &str) {
        match self.by_id.get(name) {
            Some(&ix) => self.arena[ix].b.classes.push(class.to_string()),
            None => self.pending_classes.entry(name.to_string()).or_default().push(class.to_string()),
        }
    }

    fn build(&self, ix: usize) -> Block {
        let o = &self.arena[ix];
        let mut b = o.b.clone();
        b.children = o.kids.iter().map(|&k| self.build(k)).collect();
        b
    }
}

struct Frame {
    block: Option<usize>,
    statements: usize,
}

struct Parser<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    i: usize,
    b: Builder,
    limits: &'a Limits,
    /// the composite a header chain opened
    pending_open: Option<usize>,
}

impl Parser<'_> {
    fn kind(&self) -> T {
        self.toks[self.i].kind
    }

    /// a token's text as Mermaid's parser reads it
    fn raw(&self, j: usize) -> String {
        let t = &self.toks[j];
        let s = cook(&self.text[t.a..t.b]);
        match t.kind {
            T::Columns => {
                let rest = js_trim(&s["columns".len()..]);
                if rest == "auto" { "-1".into() } else { rest.to_string() }
            }
            T::SpaceBlock => if s == "space" { "1".into() } else { s[6..].to_string() },
            T::Size => s[1..].to_string(),
            T::Dir => {
                if let Some(r) = s.strip_prefix(',') { r.trim_start_matches(is_js_space).to_string() } else { s.into_owned() }
            }
            T::BlockArrowEnd => "]>".into(),
            _ => s.into_owned(),
        }
    }

    fn int(&self, j: usize) -> f64 {
        let r = self.raw(j);
        let (neg, body) = match r.strip_prefix('-') {
            Some(b) => (true, b),
            None => (false, r.as_str()),
        };
        let digits: String = body.chars().take_while(char::is_ascii_digit).collect();
        if digits.is_empty() {
            return f64::NAN;
        }
        let v = digits.parse::<f64>().unwrap_or(f64::NAN);
        if neg { -v } else { v }
    }

    fn eat(&mut self, k: T, what: &str) -> Result<usize, String> {
        if self.kind() != k {
            return Err(format!("Expected {what}, got {:?}.", self.kind()));
        }
        self.i += 1;
        Ok(self.i - 1)
    }

    fn label_token(&mut self) -> Result<(String, bool), String> {
        match self.kind() {
            T::Str | T::MdStr => {
                let md = self.kind() == T::MdStr;
                let s = self.raw(self.i);
                self.i += 1;
                Ok((s, md))
            }
            _ => Err("Expected a label in quotes, such as `\"text\"`.".into()),
        }
    }

    fn node_parts(&mut self) -> Parts {
        let name = self.raw(self.i);
        self.i += 1;
        Parts { name, typ: None, label: None, markdown: false, directions: None }
    }

    fn with_shape(&mut self, p: &mut Parts) -> Result<(), String> {
        match self.kind() {
            T::NodeDStart => {
                let open = self.raw(self.i);
                self.i += 1;
                let (label, md) = self.label_token()?;
                let close = self.eat(T::NodeDEnd, "the closing bracket of the shape")?;
                p.markdown = md;
                p.label = Some(label);
                p.typ = Some(format!("{open}{}", self.raw(close)));
            }
            T::BlockArrowStart => {
                self.i += 1;
                let (label, md) = self.label_token()?;
                if self.kind() != T::Dir {
                    return Err("Expected a direction: `right`, `left`, `up`, `down`, `x` or `y`.".into());
                }
                let mut dirs = Vec::new();
                while self.kind() == T::Dir {
                    dirs.push(self.raw(self.i));
                    self.i += 1;
                }
                self.eat(T::BlockArrowEnd, "`)` to close the directions")?;
                p.markdown = md;
                p.label = Some(label);
                p.typ = Some("<[]>".into());
                p.directions = Some(dirs);
            }
            _ => {}
        }
        Ok(())
    }

    /// a link: its text, label and whether the label is markdown
    fn link(&mut self) -> Result<(String, Option<String>, bool), String> {
        let j = self.i;
        self.i += 1;
        if self.toks[j].kind == T::Link {
            return Ok((self.raw(j), None, false));
        }
        let md = self.kind() == T::MdStr;
        if !md {
            self.eat(T::LinkLabel, "a quoted edge label")?;
            if self.kind() != T::Str {
                return Err("Expected the text of the edge label.".into());
            }
        }
        let label = self.raw(self.i);
        self.i += 1;
        let close = self.eat(T::Link, "the end of the edge")?;
        Ok((self.raw(close), Some(label), md))
    }

    /// `node [shape] [SIZE] { link node [shape] }`, applied to the model
    fn chain(&mut self, frame_block: Option<usize>, header: bool) -> Result<(), String> {
        let mut first = self.node_parts();
        self.with_shape(&mut first)?;
        let mut span = None;
        if self.kind() == T::Size {
            span = Some(self.int(self.i));
            self.i += 1;
        }
        let mut links: Vec<(String, Option<String>, bool, Parts)> = Vec::new();
        while matches!(self.kind(), T::Link | T::StartLink) {
            let (l, label, md) = self.link()?;
            if self.kind() != T::NodeId {
                return Err("Expected a block.".into());
            }
            let mut next = self.node_parts();
            self.with_shape(&mut next)?;
            links.push((l, label, md, next));
        }
        let has_links = !links.is_empty();
        let width = span.map(Builder::span);
        let limits = self.limits;
        if header {
            let existing = self.b.by_id.contains_key(&first.name);
            let w = if span.is_some() && !existing { width } else { None };
            let block = self.b.header(&first, if has_links { None } else { w }, frame_block, limits)?;
            for (l, label, md, next) in &links {
                self.b.edge(&first.name, &next.name, l, label.clone(), *md, limits)?;
                self.b.mention(next, None, frame_block, limits)?;
                first.name = next.name.clone();
            }
            self.pending_open = Some(block);
        } else {
            self.b.mention(&first, if has_links { None } else { width }, frame_block, limits)?;
            let mut prev = first.name.clone();
            for (l, label, md, next) in &links {
                self.b.edge(&prev, &next.name, l, label.clone(), *md, limits)?;
                self.b.mention(next, None, frame_block, limits)?;
                prev = next.name.clone();
            }
        }
        Ok(())
    }
}

pub(crate) fn parse_text(text: &str, limits: &Limits) -> Result<Document, String> {
    let toks = lex(text).ok_or("The text matches no block token, or ends inside a string, shape or statement.")?;
    let b = Builder {
        arena: Vec::new(),
        top: Vec::new(),
        by_id: HashMap::new(),
        pending_classes: HashMap::new(),
        class_defs: Vec::new(),
        class_def_ix: HashMap::new(),
        styles: Vec::new(),
        edges: Vec::new(),
        edge_counts: HashMap::new(),
        columns: -1.0,
        generated: 0,
        next_color: 0,
    };
    let mut p = Parser { text, toks, i: 0, b, limits, pending_open: None };
    if p.kind() != T::Block {
        return Err("Expected `block-beta` or `block`: a block diagram starts with one of them.".into());
    }
    p.i += 1;
    let mut frames = vec![Frame { block: None, statements: 0 }];
    loop {
        let k = p.kind();
        match k {
            T::Eof => {
                if frames.len() == 1 && frames[0].statements == 0 {
                    return Err("A block diagram needs at least one statement.".into());
                }
                if frames.len() > 1 {
                    return Err("A `block` is never closed with `end`.".into());
                }
                break;
            }
            T::End => {
                p.i += 1;
                if frames.len() == 1 {
                    return Err("`end` closes nothing: no `block` is open.".into());
                }
                if frames.last().is_some_and(|f| f.statements == 0) {
                    return Err("A `block` needs at least one statement before its `end`.".into());
                }
                frames.pop();
                continue;
            }
            _ => {}
        }
        let top = frames.len() - 1;
        frames[top].statements += 1;
        let into = frames[top].block;
        match k {
            T::NodeId => p.chain(into, false)?,
            T::Columns => {
                let v = p.int(p.i);
                p.i += 1;
                let cols = if v == 0.0 { -1.0 } else { v };
                match into {
                    Some(ix) => p.b.arena[ix].b.columns = Some(cols),
                    None if top == 0 => p.b.columns = cols,
                    None => {}
                }
            }
            T::SpaceBlock => {
                let written = p.int(p.i);
                p.i += 1;
                let id = p.b.next_id();
                let cells = if written > MAX_SPACE_CELLS { MAX_SPACE_CELLS } else { written };
                let mut blk = p.b.blank(id, "space", String::new(), 1.0);
                blk.cells = Some(cells);
                p.b.register(blk, into, limits)?;
            }
            T::Block => {
                p.i += 1;
                let id = p.b.next_id();
                let mut blk = p.b.blank(id, "composite", String::new(), 1.0);
                blk.anonymous = true;
                blk.color_index = Some(p.b.next_color);
                p.b.next_color += 1;
                let ix = p.b.register(blk, into, limits)?;
                frames.push(Frame { block: Some(ix), statements: 0 });
                if frames.len() - 1 > MAX_DEPTH {
                    return Err(format!("The diagram is nested more than {MAX_DEPTH} levels deep, the limit."));
                }
            }
            T::IdBlock => {
                p.i += 1;
                if p.kind() != T::NodeId {
                    return Err("Expected a block id after `block:`.".into());
                }
                p.chain(into, true)?;
                let ix = p.pending_open.take().ok_or("internal: no composite")?;
                frames.push(Frame { block: Some(ix), statements: 0 });
                if frames.len() - 1 > MAX_DEPTH {
                    return Err(format!("The diagram is nested more than {MAX_DEPTH} levels deep, the limit."));
                }
            }
            T::ClassDef => {
                p.i += 1;
                if p.kind() != T::ClassDefId {
                    return Err("Expected a class name after `classDef`.".into());
                }
                let name = js_trim(&p.raw(p.i)).to_string();
                p.i += 1;
                if p.kind() != T::ClassDefStyleOpts {
                    return Err("Expected styles after the class name.".into());
                }
                let css = js_trim(&p.raw(p.i)).to_string();
                p.i += 1;
                let (styles, text_styles) = class_styles(&css);
                match p.b.class_def_ix.get(&name) {
                    Some(&ix) => {
                        p.b.class_defs[ix].styles.extend(styles);
                        p.b.class_defs[ix].text_styles.extend(text_styles);
                    }
                    None => {
                        p.b.class_def_ix.insert(name.clone(), p.b.class_defs.len());
                        p.b.class_defs.push(ClassDef { id: name, styles, text_styles });
                    }
                }
            }
            T::Class => {
                p.i += 1;
                let ids = p.eat(T::ClassEntityIds, "block ids after `class`")?;
                if p.kind() != T::StyleClass {
                    return Err("Expected a class name.".into());
                }
                let class = js_trim(&p.raw(p.i)).to_string();
                p.i += 1;
                for part in p.raw(ids).split(',') {
                    let name = js_trim(part);
                    if !name.is_empty() {
                        p.b.add_class(name, &class);
                    }
                }
            }
            T::Style => {
                p.i += 1;
                let ids = p.eat(T::StyleEntityIds, "block ids after `style`")?;
                if p.kind() != T::StyleDefinitionData {
                    return Err("Expected styles.".into());
                }
                let styles = js_trim(&p.raw(p.i)).to_string();
                p.i += 1;
                let names: Vec<String> = p.raw(ids).split(',').map(|s| js_trim(s).to_string()).filter(|s| !s.is_empty()).collect();
                p.b.styles.push((names, styles));
            }
            other => return Err(format!("Expected a block, `columns`, `space`, `block`, `classDef`, `class` or `style`, got {other:?}.")),
        }
    }
    // `style` applies after every statement
    let styles = std::mem::take(&mut p.b.styles);
    for (names, css) in &styles {
        let parsed: Option<Vec<String>> = if css.is_empty() { None } else { Some(css.split(',').map(str::to_string).collect()) };
        for n in names {
            if let (Some(&ix), Some(v)) = (p.b.by_id.get(n), &parsed) {
                p.b.arena[ix].b.styles = v.clone();
            }
        }
    }
    let blocks = p.b.top.iter().map(|&ix| p.b.build(ix)).collect();
    Ok(Document { blocks, columns: p.b.columns, edges: p.b.edges, class_defs: p.b.class_defs })
}
