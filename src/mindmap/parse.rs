//! The mindmap parser: the rules of Mermaid 12's `mindmap.jison`, as Mermaid 13 ports them
//! (`start = [SPACELINE (SPACELINE|NL)*] MINDMAP [NL] (statement stop)+`,
//! `stop = (NL|EOF|SPACELINE) (NL|EOF)*`,
//! `statement = SPACELIST [node|ICON|CLASS] | SPACELINE | node | ICON | CLASS`,
//! `node = NODE_ID [shape] | shape`, `shape = NODE_DSTART NODE_DESCR NODE_DEND`), driving the
//! model builder that `mindmapDb` was. It stops at the first problem, as jison does.

use super::lex::{K, Tok};
use super::model::{Document, Icon, Node, SECTIONS, Shape};
use crate::shared::entities::decode_placeholders;
use super::Limits;

type R<T> = Result<T, String>;

struct Open {
    index: usize,
    level: usize,
}

pub(crate) struct Parser<'a> {
    text: &'a str,
    toks: &'a [Tok],
    holes: &'a [usize],
    i: usize,
    nodes: Vec<Node>,
    open: Vec<Open>,
    base: usize,
    /// the model node the next decoration applies to
    last: Option<usize>,
    /// a node statement was read (added or not)
    any_node: bool,
    limits: &'a Limits,
}

fn shape_of(open: &str, close: &str) -> Shape {
    match open {
        "[" => Shape::Rect,
        "(" => {
            if close == ")" {
                Shape::Rounded
            } else {
                Shape::Cloud
            }
        }
        "((" => Shape::Circle,
        ")" => Shape::Cloud,
        "))" => Shape::Bang,
        "{{" => Shape::Hexagon,
        _ => Shape::Default,
    }
}

impl<'a> Parser<'a> {
    pub fn new(text: &'a str, toks: &'a [Tok], holes: &'a [usize], limits: &'a Limits) -> Self {
        Parser { text, toks, holes, i: 0, nodes: Vec::new(), open: Vec::new(), base: 0, last: None, any_node: false, limits }
    }

    fn kind(&self) -> Option<K> {
        self.toks.get(self.i).map(|t| t.kind)
    }

    fn raw(&self, j: usize) -> String {
        let t = &self.toks[j];
        decode_placeholders(&self.text[t.start..t.end]).into_owned()
    }

    fn err<T>(&self, what: &str) -> R<T> {
        let at = self.toks.get(self.i).map_or(self.text.len(), |t| t.start);
        let line = self.text[..at.min(self.text.len())].matches('\n').count() + 1;
        Err(format!("Parse error on line {line}: {what}"))
    }

    pub fn document(&mut self) -> R<()> {
        // start
        if self.kind() == Some(K::SpaceLine) {
            self.i += 1;
            while matches!(self.kind(), Some(K::SpaceLine | K::Nl)) {
                self.i += 1;
            }
        }
        if self.kind() != Some(K::Mindmap) {
            return self.err("expected `mindmap`");
        }
        self.i += 1;
        if self.kind() == Some(K::Nl) {
            self.i += 1;
        }
        // (statement stop)+
        loop {
            self.statement()?;
            self.stop()?;
            if self.i >= self.toks.len() {
                return Ok(());
            }
        }
    }

    fn stop(&mut self) -> R<()> {
        if !matches!(self.kind(), Some(K::Nl | K::Eof | K::SpaceLine)) {
            return self.err("expected a line break");
        }
        self.i += 1;
        while matches!(self.kind(), Some(K::Nl | K::Eof)) {
            self.i += 1;
        }
        Ok(())
    }

    fn statement(&mut self) -> R<()> {
        match self.kind() {
            Some(K::SpaceList) => {
                let indent = self.raw(self.i).chars().map(|c| c.len_utf16()).sum();
                self.i += 1;
                self.content(indent)?;
                Ok(())
            }
            Some(K::SpaceLine) => {
                self.i += 1;
                Ok(())
            }
            Some(K::NodeId | K::DStart | K::Icon | K::Class) => self.content(0).map(|_| ()),
            _ => self.err("expected a node"),
        }
    }

    /// a node, or a decoration, when one is here
    fn content(&mut self, indent: usize) -> R<bool> {
        match self.kind() {
            Some(K::NodeId | K::DStart) => {
                self.node(indent)?;
                Ok(true)
            }
            Some(K::Icon | K::Class) => {
                self.decoration()?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }

    fn node(&mut self, indent: usize) -> R<()> {
        let mut node_id: Option<String> = None;
        if self.kind() == Some(K::NodeId) {
            node_id = Some(self.raw(self.i));
            self.i += 1;
        }
        let mut label = node_id.clone().unwrap_or_default();
        let mut shape = Shape::Default;
        let mut markdown = false;
        if self.kind() == Some(K::DStart) {
            let open = self.raw(self.i);
            self.i += 1;
            if self.kind() != Some(K::Descr) {
                return self.err("expected the text of the node");
            }
            let t = self.toks[self.i];
            label = self.raw(self.i);
            markdown = t.start >= 2 && &self.text.as_bytes()[t.start - 2..t.start] == b"\"`" && self.holes.binary_search(&t.start).is_err() && self.holes.binary_search(&(t.start - 1)).is_err();
            self.i += 1;
            if self.kind() != Some(K::DEnd) {
                return self.err("expected the end of the shape");
            }
            let close = self.raw(self.i);
            self.i += 1;
            shape = shape_of(&open, &close);
        }
        self.add_node(node_id.unwrap_or_else(|| label.clone()), label, shape, markdown, indent)
    }

    fn add_node(&mut self, id: String, label: String, shape: Shape, markdown: bool, indent: usize) -> R<()> {
        self.any_node = true;
        let first = self.nodes.is_empty();
        if first {
            self.base = indent;
        }
        let level = if first { 0 } else { indent.wrapping_sub(self.base) };
        if !first && (indent <= self.base || level == 0) {
            return Err(format!("There can be only one root. No parent could be found for (\"{label}\")."));
        }
        let mut top = self.open.len();
        while top > 0 && self.open[top - 1].level >= level {
            top -= 1;
        }
        self.open.truncate(top);
        let index = self.nodes.len();
        let (parent, depth) = match self.open.last() {
            Some(o) => (Some(o.index), self.nodes[o.index].depth + 1),
            None => (None, 0),
        };
        if let Some(p) = parent {
            self.nodes[p].children.push(index);
        }
        self.nodes.push(Node { id, label, markdown, shape, level, depth, parent, children: Vec::new(), classes: Vec::new(), icon: None, section: None });
        self.open.push(Open { index, level });
        self.last = Some(index);
        if self.nodes.len() > self.limits.max_nodes {
            return Err(format!("The diagram has {} nodes, over the limit of {}.", self.nodes.len(), self.limits.max_nodes));
        }
        if depth > self.limits.max_depth {
            return Err(format!("Nodes are nested {depth} deep here, over the limit of {}.", self.limits.max_depth));
        }
        Ok(())
    }

    fn decoration(&mut self) -> R<()> {
        let icon = self.kind() == Some(K::Icon);
        let text = self.raw(self.i);
        self.i += 1;
        let Some(n) = self.last.filter(|_| self.any_node) else {
            return Err("A decoration line decorates the node before it, and there is none here.".into());
        };
        if icon {
            self.nodes[n].icon = Some(Icon { text });
        } else {
            self.nodes[n].classes = text.split(['\t', '\n', '\u{c}', '\r', ' ']).filter(|w| !w.is_empty()).map(str::to_string).collect();
        }
        Ok(())
    }

    pub fn finish(mut self, color_by: &str, title: Option<String>) -> Document {
        let depth_mode = color_by == "depth";
        let mut branch: i64 = -1;
        let mut sections: Vec<Option<usize>> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let s = match node.parent {
                None => None,
                Some(p) => {
                    if depth_mode {
                        Some((node.depth - 1) % SECTIONS)
                    } else if node.depth == 1 {
                        branch += 1;
                        Some(branch as usize % SECTIONS)
                    } else {
                        sections[p]
                    }
                }
            };
            sections.push(s);
        }
        for (n, s) in self.nodes.iter_mut().zip(sections) {
            n.section = s;
        }
        Document { nodes: self.nodes, color_by: color_by.to_string(), title }
    }
}
