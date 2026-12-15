//! The requirement diagram model, and the builder the parser drives: what Mermaid's
//! `RequirementDB` did with each statement, with its order and lookup rules. Serialized with
//! `serde`, a [`Document`] is the JSON Mermaid builds (minus AST ids, warnings and source
//! ranges; a relation's `from` and `to` say which kind of box the end names).

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::shared::yaml::is_js_space;

/// copies of styles and classes the builder makes before it stops (Mermaid's cap)
pub const MAX_STYLE_COPIES: usize = 1_000_000;

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    /// `Requirement`, `Functional Requirement`, ...
    pub kind: &'static str,
    pub requirement_id: String,
    pub text: String,
    /// `Low`, `Medium`, `High` or empty
    pub risk: &'static str,
    /// `Analysis`, `Demonstration`, `Inspection`, `Test` or empty
    pub verify_method: &'static str,
    pub name: String,
    /// CSS classes in the order given, starting with `default`
    pub classes: Vec<String>,
    pub styles: Vec<String>,
    pub slot: usize,
    /// which texts were written as markdown strings
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markdown: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Element {
    pub name: String,
    pub classes: Vec<String>,
    pub styles: Vec<String>,
    pub slot: usize,
    pub r#type: String,
    pub doc_ref: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markdown: Vec<&'static str>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Relation {
    pub kind: &'static str,
    pub src: String,
    pub dst: String,
    /// `requirement` or `element`: what `src` names; none when no box has that name
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Class {
    pub name: String,
    pub styles: Vec<String>,
    pub text_styles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct StyleCopies {
    pub max: usize,
    pub found: usize,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub requirements: Vec<Requirement>,
    pub elements: Vec<Element>,
    pub relations: Vec<Relation>,
    pub classes: Vec<Class>,
    pub direction: &'static str,
    pub acc_title: String,
    pub acc_descr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// set when the styles copied passed the cap (Mermaid's layout then refuses the diagram)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style_copies: Option<StyleCopies>,
}

pub(crate) fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// a box under construction: requirement or element
enum BoxRef {
    Req(usize),
    El(usize),
}

pub(crate) struct Builder {
    reqs: Vec<Requirement>,
    els: Vec<Element>,
    req_by_name: HashMap<String, (usize, usize)>,
    el_by_name: HashMap<String, (usize, usize)>,
    /// definition order: (is_element, index)
    order: Vec<(bool, usize)>,
    relations: Vec<(&'static str, String, String)>,
    classes: Vec<Class>,
    class_by_name: HashMap<String, usize>,
    /// the boxes that have each class (the order they got it in, once each)
    by_class: HashMap<String, (Vec<usize>, HashSet<usize>)>,
    direction: &'static str,
    acc_title: String,
    acc_descr: String,
    copies: usize,
    overflow: Option<StyleCopies>,
    max_nodes: usize,
    max_edges: usize,
}

pub(crate) type R<T> = Result<T, String>;

impl Builder {
    pub fn new(max_nodes: usize, max_edges: usize) -> Self {
        Builder {
            reqs: vec![],
            els: vec![],
            req_by_name: HashMap::new(),
            el_by_name: HashMap::new(),
            order: vec![],
            relations: vec![],
            classes: vec![],
            class_by_name: HashMap::new(),
            by_class: HashMap::new(),
            direction: "TB",
            acc_title: String::new(),
            acc_descr: String::new(),
            copies: 0,
            overflow: None,
            max_nodes,
            max_edges,
        }
    }

    fn check_nodes(&self) -> R<()> {
        if self.order.len() > self.max_nodes {
            return Err(format!("The diagram has more than {} requirements and elements, the limit.", self.max_nodes));
        }
        Ok(())
    }

    /// v12 `addRequirement`: the first definition of a name wins
    pub fn add_requirement(&mut self, mut r: Requirement) -> R<()> {
        if self.req_by_name.contains_key(&r.name) {
            return Ok(());
        }
        r.classes = vec!["default".into()];
        let i = self.reqs.len();
        self.req_by_name.insert(r.name.clone(), (i, self.order.len()));
        self.reqs.push(r);
        self.order.push((false, i));
        self.check_nodes()?;
        self.has(self.order.len() - 1, "default");
        Ok(())
    }

    pub fn add_element(&mut self, mut e: Element) -> R<()> {
        if self.el_by_name.contains_key(&e.name) {
            return Ok(());
        }
        e.classes = vec!["default".into()];
        let i = self.els.len();
        self.el_by_name.insert(e.name.clone(), (i, self.order.len()));
        self.els.push(e);
        self.order.push((true, i));
        self.check_nodes()?;
        self.has(self.order.len() - 1, "default");
        Ok(())
    }

    pub fn add_relationship(&mut self, kind: &'static str, src: String, dst: String) -> R<()> {
        self.relations.push((kind, src, dst));
        if self.relations.len() > self.max_edges {
            return Err(format!("The diagram has more than {} relationships, the limit.", self.max_edges));
        }
        Ok(())
    }

    /// the box a name reaches: the requirement, else the element; its place in `order`
    fn lookup(&self, name: &str) -> Option<(BoxRef, usize)> {
        if let Some(&(i, at)) = self.req_by_name.get(name) {
            return Some((BoxRef::Req(i), at));
        }
        let &(i, at) = self.el_by_name.get(name)?;
        Some((BoxRef::El(i), at))
    }

    fn styles_of(&mut self, b: &BoxRef) -> &mut Vec<String> {
        match *b {
            BoxRef::Req(i) => &mut self.reqs[i].styles,
            BoxRef::El(i) => &mut self.els[i].styles,
        }
    }

    fn classes_of(&mut self, b: &BoxRef) -> &mut Vec<String> {
        match *b {
            BoxRef::Req(i) => &mut self.reqs[i].classes,
            BoxRef::El(i) => &mut self.els[i].classes,
        }
    }

    fn has(&mut self, order_at: usize, class: &str) {
        let e = self.by_class.entry(class.to_string()).or_default();
        if e.1.insert(order_at) {
            e.0.push(order_at);
        }
    }

    /// append `items` to a list, counting each against the cap; false once past it
    fn push_to(&mut self, which: u8, b: Option<&BoxRef>, class: usize, items: &[String]) -> bool {
        if self.overflow.is_some() {
            return false;
        }
        if self.copies + items.len() > MAX_STYLE_COPIES {
            self.overflow = Some(StyleCopies { max: MAX_STYLE_COPIES, found: self.copies + items.len() });
            return false;
        }
        self.copies += items.len();
        match which {
            0 => self.styles_of(b.unwrap()).extend(items.iter().cloned()),
            1 => self.classes_of(b.unwrap()).extend(items.iter().cloned()),
            2 => self.classes[class].styles.extend(items.iter().cloned()),
            _ => self.classes[class].text_styles.extend(items.iter().cloned()),
        }
        true
    }

    /// v12 `setCssStyle`: stops at the first id that names no box yet
    pub fn set_css_style(&mut self, ids: &[String], styles: &[String]) {
        for id in ids {
            if self.overflow.is_some() {
                return;
            }
            let Some((b, _)) = self.lookup(id) else { return };
            for s in styles {
                let parts: Vec<String> = s.split(',').map(String::from).collect();
                self.push_to(0, Some(&b), 0, &parts);
            }
        }
    }

    /// v12 `setClass`: skips an id that names no box yet
    pub fn set_class(&mut self, ids: &[String], class_names: &[String]) {
        for id in ids {
            if self.overflow.is_some() {
                return;
            }
            let Some((b, at)) = self.lookup(id) else { continue };
            for name in class_names {
                if !self.push_to(1, Some(&b), 0, std::slice::from_ref(name)) {
                    return;
                }
                self.has(at, name);
                let styles = self.class_by_name.get(name).map(|&c| self.classes[c].styles.clone());
                if let Some(styles) = styles {
                    if !self.push_to(0, Some(&b), 0, &styles) {
                        return;
                    }
                }
            }
        }
    }

    /// v12 `defineClass`: the styles go to each class and to every box that has the class now
    pub fn define_class(&mut self, ids: &[String], styles: &[String]) {
        let split: Vec<String> = styles.iter().flat_map(|s| s.split(',').map(String::from)).collect();
        let text: Vec<String> = styles.iter().filter(|s| s.contains("color")).map(|s| s.replacen("fill", "bgFill", 1)).collect();
        for id in ids {
            if self.overflow.is_some() {
                return;
            }
            let c = match self.class_by_name.get(id) {
                Some(&c) => c,
                None => {
                    self.classes.push(Class { name: id.clone(), styles: vec![], text_styles: vec![] });
                    self.class_by_name.insert(id.clone(), self.classes.len() - 1);
                    self.classes.len() - 1
                }
            };
            if !self.push_to(3, None, c, &text) || !self.push_to(2, None, c, styles) {
                return;
            }
            let members: Vec<usize> = self.by_class.get(id).map(|e| e.0.clone()).unwrap_or_default();
            for at in members {
                let (is_el, i) = self.order[at];
                let b = if is_el { BoxRef::El(i) } else { BoxRef::Req(i) };
                if !self.push_to(0, Some(&b), 0, &split) {
                    return;
                }
            }
        }
    }

    pub fn set_direction(&mut self, d: &'static str) {
        self.direction = d;
    }

    pub fn set_acc_title(&mut self, t: &str) {
        self.acc_title = t.trim_start_matches(is_js_space).to_string();
    }

    /// v12 `setAccDescription`: blanks after each line break off
    pub fn set_acc_descr(&mut self, t: &str) {
        let mut out = String::with_capacity(t.len());
        let mut it = t.chars().peekable();
        while let Some(c) = it.next() {
            out.push(c);
            if c == '\n' {
                while it.peek().is_some_and(|&x| is_js_space(x)) {
                    it.next();
                }
            }
        }
        self.acc_descr = out;
    }

    pub fn finish(mut self, title: Option<String>) -> Document {
        let nreq = self.reqs.len();
        for (k, r) in self.reqs.iter_mut().enumerate() {
            r.slot = k;
        }
        for (k, e) in self.els.iter_mut().enumerate() {
            e.slot = nreq + k;
        }
        let relations = self
            .relations
            .iter()
            .map(|(kind, src, dst)| {
                let of = |n: &str| if self.req_by_name.contains_key(n) { Some("requirement") } else if self.el_by_name.contains_key(n) { Some("element") } else { None };
                Relation { kind, src: src.clone(), dst: dst.clone(), from: of(src), to: of(dst) }
            })
            .collect();
        Document { requirements: self.reqs, elements: self.els, relations, classes: self.classes, direction: self.direction, acc_title: self.acc_title, acc_descr: self.acc_descr, title, style_copies: self.overflow }
    }
}
