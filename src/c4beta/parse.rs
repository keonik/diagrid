//! The c4-beta parser and model builder: a port of Mermaid 13's `beta/parser.ts` (recursive
//! descent over the lexer's tokens, bodies on a stack of frames, never on the call stack) and
//! `beta/build.ts` (duplicate ids, unknown relation ends, what a kind keeps). Every error
//! Mermaid reports rejects the diagram, so the first one stops the parse here; a `style` line with
//! a value the lexer cannot read is dropped with a warning there, and dropped silently here.

use std::collections::HashSet;

use super::lex::{K, Tok, is_js_space};
use super::model::{Document, Element, Entry, Relation, Style};

type R<T = ()> = Result<T, Stop>;

enum Stop {
    Fail(String),
    /// a style line with a value the lexer cannot read: dropped, not an error
    Drop,
}

const MAX_NODES: usize = 10_000;
const MAX_EDGES: usize = 5_000;
const MAX_DEPTH: usize = 100;

const KINDS: [(K, &str); 5] = [(K::Context, "context"), (K::Container, "container"), (K::Component, "component"), (K::Dynamic, "dynamic"), (K::Deployment, "deployment")];

fn is_id(k: K) -> bool {
    use K::*;
    matches!(k, Id | Header | Context | Container | Component | Dynamic | Deployment | Person | SoftwareSystem | Group | DeploymentNode | InfrastructureNode | Instances | On | Off | Tb | Bt | Lr | Rl)
}

fn is_arrow(k: K) -> bool {
    matches!(k, K::ArrowRight | K::ArrowLeft | K::ArrowBoth | K::ArrowUndirected)
}

fn element_kind(k: K) -> Option<&'static str> {
    Some(match k {
        K::Person => "person",
        K::SoftwareSystem => "softwareSystem",
        K::Container => "container",
        K::Component => "component",
        K::Group => "group",
        K::DeploymentNode => "deploymentNode",
        K::InfrastructureNode => "infrastructureNode",
        _ => return None,
    })
}

struct Node {
    kind: &'static str,
    name: String,
    label: String,
    description: Option<String>,
    technology: Option<String>,
    instances: Option<String>,
    markdown: Vec<&'static str>,
    tags: Vec<String>,
    children: Vec<usize>,
}

struct Parser<'a> {
    src: &'a str,
    t: &'a [Tok],
    i: usize,
    nodes: Vec<Node>,
    top: Vec<usize>,
    /// the elements whose bodies are open, innermost last
    open: Vec<usize>,
    relations: Vec<(String, String, K, Vec<&'static str>, Option<f64>, String, String, Vec<String>)>,
    kind: &'static str,
    direction: &'static str,
    legend: bool,
    title: Option<String>,
    acc_title: String,
    acc_descr: String,
    styles: Vec<Style>,
    elements: usize,
    line_at: (usize, usize),
}

fn fail<T>(msg: impl Into<String>) -> R<T> {
    Err(Stop::Fail(msg.into()))
}

/// `value` as a quoted markdown string: backticks round text with none inside
fn is_markdown(v: &str) -> bool {
    v.len() >= 2 && v.starts_with('`') && v.ends_with('`') && !v[1..v.len() - 1].contains('`')
}

fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

pub(crate) fn parse(src: &str, toks: &[Tok]) -> Result<Document, String> {
    let mut p = Parser {
        src,
        t: toks,
        i: 0,
        nodes: Vec::new(),
        top: Vec::new(),
        open: Vec::new(),
        relations: Vec::new(),
        kind: "context",
        direction: "TB",
        legend: true,
        title: None,
        acc_title: String::new(),
        acc_descr: String::new(),
        styles: Vec::new(),
        elements: 0,
        line_at: (0, 1),
    };
    match p.run() {
        Ok(()) => p.build(),
        Err(Stop::Fail(m)) => Err(m),
        Err(Stop::Drop) => Err("internal: unhandled drop".into()),
    }
}

impl Parser<'_> {
    fn kind_at(&self, j: usize) -> K {
        self.t.get(j).map_or(K::Eof, |t| t.k)
    }

    fn k(&self) -> K {
        self.kind_at(self.i)
    }

    fn raw(&self, j: usize) -> &str {
        let t = self.t[j];
        &self.src[t.s..t.e]
    }

    fn here(&self) -> String {
        let t = self.t.get(self.i).copied().unwrap_or(Tok { k: K::Eof, s: self.src.len(), e: self.src.len() });
        let line = 1 + self.src.as_bytes()[..t.s.min(self.src.len())].iter().filter(|&&c| c == b'\n').count();
        format!("line {line}, `{}`", &self.src[t.s..t.e.min(self.src.len())])
    }

    fn run(&mut self) -> R {
        self.header()?;
        loop {
            let k = self.k();
            match k {
                K::Eof => break,
                K::Newline => self.i += 1,
                _ => {
                    let r = if self.open.is_empty() { self.top_statement(k) } else { self.in_body(k) };
                    match r {
                        Ok(()) => {}
                        Err(Stop::Drop) => self.skip_line(),
                        Err(e) => return Err(e),
                    }
                }
            }
        }
        if let Some(&n) = self.open.first() {
            return fail(format!("Unclosed body: the `{{` of `{}` has no closing `}}`.", self.nodes[n].name));
        }
        Ok(())
    }

    fn skip_line(&mut self) {
        while !matches!(self.k(), K::Newline | K::Eof) {
            self.i += 1;
        }
    }

    /// `NEWLINE* "c4-beta" kind?`
    fn header(&mut self) -> R {
        while self.k() == K::Newline {
            self.i += 1;
        }
        if self.k() != K::Header {
            return fail(format!("Expected `c4-beta`, got {}", self.here()));
        }
        self.i += 1;
        let word = self.k();
        let kind = KINDS.iter().find(|(k, _)| *k == word).map(|(_, n)| *n);
        if kind.is_none() && is_id(word) {
            return fail(format!("Unknown diagram kind `{}`", self.raw(self.i)));
        }
        if let Some(n) = kind {
            self.kind = n;
            self.i += 1;
        }
        self.eol()
    }

    /// the end of a statement: a line break or the end of the text
    fn eol(&mut self) -> R {
        match self.k() {
            K::Eof => Ok(()),
            K::Newline => {
                self.i += 1;
                Ok(())
            }
            _ => fail(format!("Expected a line break or the end of the text, got {}", self.here())),
        }
    }

    fn id_token(&mut self) -> R<usize> {
        if is_id(self.k()) {
            self.i += 1;
            Ok(self.i - 1)
        } else {
            fail(format!("Expected an id, got {}", self.here()))
        }
    }

    fn unquote(&self, j: usize) -> String {
        let raw = self.raw(j);
        let body = &raw[1..raw.len() - 1];
        if !body.contains('\\') {
            return body.to_string();
        }
        let mut out = String::with_capacity(body.len());
        let mut it = body.chars();
        while let Some(c) = it.next() {
            if c == '\\' {
                match it.next() {
                    Some('n') => out.push('\n'),
                    Some(d) => out.push(d),
                    None => out.push('\\'),
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    fn quoted(&mut self) -> R<String> {
        if self.k() != K::Str {
            return fail(format!("Expected a text in quotes, got {}", self.here()));
        }
        self.i += 1;
        Ok(self.unquote(self.i - 1))
    }

    fn top_statement(&mut self, k: K) -> R {
        if (is_id(k) && is_arrow(self.kind_at(self.i + 1))) || k == K::Step {
            return self.relation();
        }
        if element_kind(k).is_some() {
            return self.element();
        }
        match k {
            K::Title | K::AccTitle | K::AccDescr => self.text(k),
            K::Direction => self.direction(),
            K::Legend => self.legend_statement(),
            K::Style => self.style(),
            K::Rbrace => fail("no `{` is open to close"),
            K::Lbrace => fail("a body starts with `{` at the end of its element line"),
            _ if is_id(k) && is_id(self.kind_at(self.i + 1)) => fail(format!("Unknown element kind `{}`", self.raw(self.i))),
            _ => fail(format!("Unexpected {}", self.here())),
        }
    }

    fn in_body(&mut self, k: K) -> R {
        if k == K::Rbrace {
            self.open.pop();
            self.i += 1;
            return self.eol();
        }
        if element_kind(k).is_some() && !is_arrow(self.kind_at(self.i + 1)) {
            return self.element();
        }
        fail(format!("a body holds elements only, got {}", self.here()))
    }

    fn element(&mut self) -> R {
        let kind = element_kind(self.k()).unwrap_or("person");
        self.i += 1;
        let at = self.id_token()?;
        let name = self.raw(at).to_string();
        let label = self.quoted()?;
        let mut node = Node { kind, name, label, description: None, technology: None, instances: None, markdown: Vec::new(), tags: Vec::new(), children: Vec::new() };
        if is_markdown(&node.label) {
            node.markdown.push("name");
        }
        if self.k() == K::Str {
            let d = self.unquote(self.i);
            self.i += 1;
            if is_markdown(&d) {
                node.markdown.push("description");
            }
            node.description = Some(d);
            if self.k() == K::Str {
                let t = self.unquote(self.i);
                self.i += 1;
                if is_markdown(&t) {
                    node.markdown.push("technology");
                }
                node.technology = Some(t);
            }
        }
        if self.k() == K::Instances {
            self.i += 1;
            let v = self.quoted()?;
            if is_markdown(&v) {
                node.markdown.push("instances");
            }
            node.instances = Some(v);
        }
        while self.k() == K::Tag {
            node.tags.push(self.raw(self.i)[3..].to_string());
            self.i += 1;
        }
        let idx = self.nodes.len();
        self.nodes.push(node);
        match self.open.last() {
            Some(&p) => self.nodes[p].children.push(idx),
            None => self.top.push(idx),
        }
        self.elements += 1;
        if self.elements > MAX_NODES {
            return fail(format!("The diagram has more than {MAX_NODES} elements, the limit."));
        }
        if self.open.len() > MAX_DEPTH {
            return fail(format!("The diagram is nested {} deep here, over the limit of {MAX_DEPTH}.", self.open.len()));
        }
        // the body
        if self.k() != K::Lbrace {
            return self.eol();
        }
        self.i += 1;
        if self.k() == K::Rbrace {
            self.i += 1;
            return self.eol();
        }
        if self.k() != K::Eof && self.k() != K::Newline {
            return fail("start the body on the next line");
        }
        if self.k() == K::Newline {
            self.i += 1;
        }
        self.open.push(idx);
        Ok(())
    }

    fn relation(&mut self) -> R {
        let mut step = None;
        if self.k() == K::Step {
            step = Some(self.raw(self.i).parse::<f64>().unwrap_or(f64::INFINITY));
            self.i += 1;
            if self.k() != K::Colon {
                return fail(format!("Expected `:` after a step number, got {}", self.here()));
            }
            self.i += 1;
        }
        let left = self.id_token()?;
        let arrow = self.k();
        if !is_arrow(arrow) {
            return fail(format!("a relation is `a --> b`, got {}", self.here()));
        }
        self.i += 1;
        let right = self.id_token()?;
        let (l, r) = (self.raw(left).to_string(), self.raw(right).to_string());
        let (from, to) = if arrow == K::ArrowLeft { (r, l) } else { (l, r) };
        let mut markdown = Vec::new();
        let (mut description, mut technology) = (String::new(), String::new());
        if self.k() == K::Colon {
            self.i += 1;
            description = self.quoted()?;
            if is_markdown(&description) {
                markdown.push("description");
            }
            if self.k() == K::Str {
                technology = self.unquote(self.i);
                self.i += 1;
                if is_markdown(&technology) {
                    markdown.push("technology");
                }
            }
        }
        let mut tags = Vec::new();
        while self.k() == K::Tag {
            tags.push(self.raw(self.i)[3..].to_string());
            self.i += 1;
        }
        self.relations.push((from, to, arrow, markdown, step, description, technology, tags));
        if self.relations.len() > MAX_EDGES {
            return fail(format!("The diagram has more than {MAX_EDGES} relations, the limit."));
        }
        self.eol()
    }

    fn text(&mut self, k: K) -> R {
        let j = self.i;
        self.i += 1;
        let raw = self.raw(j);
        let value = if k == K::Title {
            js_trim(&raw["title".len()..]).to_string()
        } else {
            let at = raw.find([':', '{']).unwrap_or(0);
            let rest = &raw[at..];
            match rest.strip_prefix('{') {
                None => js_trim(&rest[1..]).to_string(),
                Some(inner) => {
                    let inner = &inner[..inner.len() - 1];
                    let mut lines: Vec<&str> = Vec::new();
                    let mut s = inner;
                    loop {
                        match s.find(['\n', '\r']) {
                            Some(p) => {
                                lines.push(js_trim(&s[..p]));
                                let crlf = s.as_bytes()[p] == b'\r' && s.as_bytes().get(p + 1) == Some(&b'\n');
                                s = &s[p + if crlf { 2 } else { 1 }..];
                            }
                            None => {
                                lines.push(js_trim(s));
                                break;
                            }
                        }
                    }
                    js_trim(&lines.join("\n")).to_string()
                }
            }
        };
        match k {
            K::Title => self.title = Some(value),
            K::AccTitle => self.acc_title = value,
            _ => self.acc_descr = value,
        }
        self.eol()
    }

    fn direction(&mut self) -> R {
        self.i += 1;
        self.direction = match self.k() {
            K::Tb => "TB",
            K::Bt => "BT",
            K::Lr => "LR",
            K::Rl => "RL",
            _ => return fail(format!("write `direction TB`, `BT`, `LR` or `RL`, got {}", self.here())),
        };
        self.i += 1;
        self.eol()
    }

    fn legend_statement(&mut self) -> R {
        self.i += 1;
        self.legend = match self.k() {
            K::On => true,
            K::Off => false,
            _ => return fail(format!("write `legend on` or `legend off`, got {}", self.here())),
        };
        self.i += 1;
        self.eol()
    }

    /// the 1-based line of byte offset `at`; calls come in increasing order
    fn line_of(&mut self, at: usize) -> usize {
        let (mut from, mut line) = self.line_at;
        if at < from {
            from = 0;
            line = 1;
        }
        let b = self.src.as_bytes();
        let mut i = from;
        while i < at {
            match b[i] {
                b'\r' if b.get(i + 1) == Some(&b'\n') => {
                    i += 1;
                    if i < at {
                        line += 1;
                    }
                }
                b'\n' | b'\r' => line += 1,
                _ => {}
            }
            i += 1;
        }
        self.line_at = (at, line);
        line
    }

    fn style(&mut self) -> R {
        let start = self.t[self.i].s;
        self.i += 1;
        let at = self.id_token()?;
        let target = self.raw(at).to_string();
        let mut entries = vec![self.entry()?];
        while self.k() == K::Comma {
            self.i += 1;
            entries.push(self.entry()?);
        }
        let line = self.line_of(start);
        let kept = entries
            .into_iter()
            .filter(|e| match e.key.as_str() {
                "fill" | "stroke" | "color" => true,
                "line" => matches!(e.value.as_str(), "solid" | "dashed" | "dotted"),
                "shape" => e.value == "cylinder",
                _ => false,
            })
            .collect();
        self.styles.push(Style { target, entries: kept, line });
        self.eol()
    }

    fn entry(&mut self) -> R<Entry> {
        let key = self.id_token()?;
        if self.k() != K::Colon {
            return fail(format!("a style entry is `key:value`, got {}", self.here()));
        }
        self.i += 1;
        if self.unreadable_value() {
            return Err(Stop::Drop);
        }
        let value = if matches!(self.k(), K::Hex | K::ColorFunction) {
            self.i += 1;
            self.i - 1
        } else {
            self.id_token()?
        };
        Ok(Entry { key: self.raw(key).to_string(), value: self.raw(value).to_string() })
    }

    /// stray characters where a style value goes, or glued to the word that is one
    fn unreadable_value(&self) -> bool {
        let glued = is_id(self.k()) && self.t.get(self.i + 1).is_some_and(|n| n.s == self.t[self.i].e);
        self.stray_at(self.i) || (glued && self.stray_at(self.i + 1))
    }

    fn stray_at(&self, j: usize) -> bool {
        self.t.get(j).is_some_and(|t| t.k == K::Error && !matches!(self.src.as_bytes()[t.s], b'"' | b'\''))
    }

    fn build(self) -> Result<Document, String> {
        let mut elements: Vec<Element> = Vec::with_capacity(self.nodes.len());
        let mut seen: HashSet<&str> = HashSet::with_capacity(self.nodes.len());
        let mut work: Vec<(usize, Option<usize>)> = self.top.iter().rev().map(|&n| (n, None)).collect();
        while let Some((n, parent)) = work.pop() {
            let node = &self.nodes[n];
            if !seen.insert(node.name.as_str()) {
                return Err(format!("The id `{}` is declared twice.", node.name));
            }
            let person_like = matches!(node.kind, "person" | "softwareSystem");
            let deployment = node.kind == "deploymentNode";
            elements.push(Element {
                id: node.name.clone(),
                kind: node.kind.to_string(),
                name: node.label.clone(),
                description: node.description.clone().unwrap_or_default(),
                technology: if person_like { String::new() } else { node.technology.clone().unwrap_or_default() },
                instances: if deployment { node.instances.clone() } else { None },
                markdown: node.markdown.clone(),
                tags: node.tags.clone(),
                parent: parent.map(|p| self.nodes[p].name.clone()),
                boundary: !node.children.is_empty() || node.kind == "group" || deployment,
            });
            for &c in node.children.iter().rev() {
                work.push((c, Some(n)));
            }
        }
        let dynamic = self.kind == "dynamic";
        let mut relations = Vec::with_capacity(self.relations.len());
        for (from, to, arrow, markdown, step, description, technology, tags) in self.relations {
            for end in [&from, &to] {
                if !seen.contains(end.as_str()) {
                    return Err(format!("The relation `{from} --> {to}` names `{end}`, which is no element."));
                }
            }
            relations.push(Relation {
                from,
                to,
                start: if arrow == K::ArrowBoth { "arrow" } else { "none" },
                end: if arrow == K::ArrowUndirected { "none" } else { "arrow" },
                description,
                technology,
                step: if dynamic { step } else { None },
                markdown,
                tags,
            });
        }
        Ok(Document {
            kind: self.kind,
            direction: self.direction,
            legend: self.legend,
            title: self.title,
            acc_title: self.acc_title,
            acc_descr: self.acc_descr,
            elements,
            relations,
            styles: self.styles,
        })
    }
}
