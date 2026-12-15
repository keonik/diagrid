//! The use case model builder: what Mermaid 13's `UsecaseBuilder` does with the drafts the
//! parser reads from each statement, resolved once at the end in its order. Element order is the
//! first offset at which each id is mentioned (relation ends included); an end nothing declares
//! becomes an ellipse use case; the last `direction`, `accTitle` and `accDescr` win. The first
//! check that fails is the error (Mermaid reports each one; both reject the same texts).

use std::collections::{HashMap, HashSet};

use super::json::{self, J};
use super::model::*;
use super::Limits;

type R<T> = Result<T, String>;

#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Label {
    pub raw: String,
    pub markdown: bool,
}
impl Label {
    fn ty(&self) -> &'static str {
        if self.markdown { "markdown" } else { "text" }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Shape {
    Ellipse,
    Rect,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum RelType {
    Association,
    Include,
    Extend,
    Generalization,
}
impl RelType {
    pub(crate) fn name(self) -> &'static str {
        match self {
            RelType::Association => "association",
            RelType::Include => "include",
            RelType::Extend => "extend",
            RelType::Generalization => "generalization",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum ArrowT {
    Point,
    ReversedPoint,
    Line,
    Circle,
    Cross,
    ReversedCircle,
    ReversedCross,
}
impl ArrowT {
    fn name(self) -> &'static str {
        match self {
            ArrowT::Point => "point",
            ArrowT::ReversedPoint => "reversedPoint",
            ArrowT::Line => "line",
            ArrowT::Circle => "circle",
            ArrowT::Cross => "cross",
            ArrowT::ReversedCircle => "reversedCircle",
            ArrowT::ReversedCross => "reversedCross",
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) enum PropValue {
    Str(String),
    Bool(bool),
}
#[derive(Clone, Debug)]
pub(crate) struct Prop {
    pub key: String,
    pub value: PropValue,
}

pub(crate) struct ElementDraft {
    pub id: String,
    pub actor: bool,
    pub label: Label,
    pub start: usize,
    pub generated: bool,
    pub parent: Option<(String, usize)>,
    pub shape: Option<Shape>,
    pub metadata: Option<Vec<Prop>>,
    pub stereotype: Option<String>,
    pub classes: Vec<String>,
}
pub(crate) struct BoundaryDraft {
    pub id: String,
    pub label: Label,
    pub start: usize,
    pub generated: bool,
    pub classes: Vec<String>,
}
pub(crate) struct JsonDraft {
    pub id: String,
    pub start: usize,
    pub value: J,
    pub classes: Vec<String>,
}
pub(crate) struct Endpoint {
    pub id: String,
    pub label: Label,
    pub start: usize,
    pub generated: bool,
    pub declaration: bool,
    pub classes: bool,
}
pub(crate) struct RelDraft {
    pub source: Endpoint,
    pub target: Endpoint,
    pub explicit_id: Option<(String, usize)>,
    pub ty: RelType,
    pub arrow: ArrowT,
    pub label: Option<Label>,
    pub minlen: usize,
}

pub(crate) struct Builder {
    pub elements: Vec<ElementDraft>,
    pub boundaries: Vec<BoundaryDraft>,
    pub jsons: Vec<JsonDraft>,
    pub relationships: Vec<RelDraft>,
    pub notes: Vec<(String, Label)>,
    pub assignments: Vec<(String, Vec<Prop>)>,
    pub class_defs: Vec<(Vec<String>, Vec<String>)>,
    pub class_assignments: Vec<(Vec<String>, Vec<String>)>,
    pub style_assignments: Vec<(String, Vec<String>)>,
    pub direction: &'static str,
    pub acc_title: String,
    pub acc_descr: String,
}

impl Default for Builder {
    fn default() -> Self {
        Builder {
            elements: vec![],
            boundaries: vec![],
            jsons: vec![],
            relationships: vec![],
            notes: vec![],
            assignments: vec![],
            class_defs: vec![],
            class_assignments: vec![],
            style_assignments: vec![],
            direction: "LR",
            acc_title: String::new(),
            acc_descr: String::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum EK {
    Actor,
    Usecase,
    Boundary,
    Json,
    Edge,
}
impl EK {
    fn name(self) -> &'static str {
        match self {
            EK::Actor => "actor",
            EK::Usecase => "usecase",
            EK::Boundary => "boundary",
            EK::Json => "json",
            EK::Edge => "edge",
        }
    }
}

struct Origin {
    kind: EK,
    generated: bool,
}

struct ES {
    actor: bool,
    id: String,
    label: Label,
    start: usize,
    parent: Option<(String, usize)>,
    shape: Option<Shape>,
    stereotype: Option<String>,
    classes: Vec<String>,
    styles: Vec<String>,
    actor_type: Option<&'static str>,
    icon: Option<String>,
    business: Option<bool>,
}

struct BS {
    id: String,
    label: Label,
    ty: Option<&'static str>,
    classes: Vec<String>,
    members: Vec<String>,
}

struct RS {
    id: String,
    explicit: bool,
    source: String,
    target: String,
    ty: RelType,
    arrow: ArrowT,
    label: Option<Label>,
    minlen: usize,
    animate: bool,
    animation: Option<&'static str>,
}

fn push_unique(target: &mut Vec<String>, values: &[String]) {
    for v in values {
        if !target.contains(v) {
            target.push(v.clone());
        }
    }
}

fn geometry(v: &PropValue) -> Option<&'static str> {
    match v {
        PropValue::Str(s) => ["normal", "hollow", "awesome"].into_iter().find(|g| g == s),
        _ => None,
    }
}

fn err<T>(msg: impl Into<String>) -> R<T> {
    Err(msg.into())
}

impl Builder {
    pub(crate) fn build(self, title: Option<String>, limits: &Limits) -> R<Document> {
        let mut symbols: HashMap<String, Origin> = HashMap::new();
        let mut els: Vec<ES> = vec![];
        let mut el_ix: HashMap<String, usize> = HashMap::new();
        let mut bds: Vec<BS> = vec![];
        let mut bd_ix: HashMap<String, usize> = HashMap::new();
        let mut first: HashMap<String, usize> = HashMap::new();
        let seen = |first: &mut HashMap<String, usize>, id: &str, at: usize| match first.get_mut(id) {
            Some(w) => {
                if at < *w {
                    *w = at
                }
            }
            None => {
                first.insert(id.to_string(), at);
            }
        };
        for r in &self.relationships {
            seen(&mut first, &r.source.id, r.source.start);
            seen(&mut first, &r.target.id, r.target.start);
        }
        for d in &self.elements {
            seen(&mut first, &d.id, d.start);
        }
        for d in &self.boundaries {
            seen(&mut first, &d.id, d.start);
        }
        for d in &self.jsons {
            seen(&mut first, &d.id, d.start);
        }

        // declarations in offset order: elements, boundaries, JSON, edge ids
        enum D<'a> {
            E(&'a ElementDraft),
            B(&'a BoundaryDraft),
            J(&'a JsonDraft),
            Ed(&'a str),
        }
        let mut list: Vec<(usize, D)> = Vec::new();
        list.extend(self.elements.iter().map(|e| (e.start, D::E(e))));
        list.extend(self.boundaries.iter().map(|e| (e.start, D::B(e))));
        list.extend(self.jsons.iter().map(|e| (e.start, D::J(e))));
        for r in &self.relationships {
            if let Some((id, at)) = &r.explicit_id {
                list.push((*at, D::Ed(id)));
            }
        }
        list.sort_by_key(|x| x.0);
        for (_, d) in &list {
            match d {
                D::E(e) => self.collect_element(e, &mut symbols, &mut els, &mut el_ix)?,
                D::B(b) => collect_boundary(b, &mut symbols, &mut bds, &mut bd_ix)?,
                D::J(j) => register_unique(&mut symbols, &j.id, EK::Json)?,
                D::Ed(id) => register_unique(&mut symbols, id, EK::Edge)?,
            }
        }

        // relationships
        let mut rels: Vec<RS> = vec![];
        let mut anonymous = 0;
        for d in &self.relationships {
            let sk = resolve_endpoint(&d.source, &mut symbols, &mut els, &mut el_ix, &mut first)?;
            let tk = resolve_endpoint(&d.target, &mut symbols, &mut els, &mut el_ix, &mut first)?;
            check_relationship(d, sk, tk)?;
            let id = match &d.explicit_id {
                Some((id, _)) => id.clone(),
                None => {
                    anonymous += 1;
                    format!("edge-{}", anonymous - 1)
                }
            };
            rels.push(RS { id, explicit: d.explicit_id.is_some(), source: d.source.id.clone(), target: d.target.id.clone(), ty: d.ty, arrow: d.arrow, label: d.label.clone(), minlen: d.minlen, animate: false, animation: None });
        }

        self.apply_metadata(&symbols, &mut els, &el_ix, &mut bds, &bd_ix, &mut rels)?;
        check_elements(&els)?;
        // members, in declaration order
        let mut drafts: Vec<&ElementDraft> = self.elements.iter().collect();
        drafts.sort_by_key(|d| d.start);
        for d in drafts {
            if let Some((pid, _)) = &d.parent {
                if let Some(&bi) = bd_ix.get(pid) {
                    if !bds[bi].members.contains(&d.id) {
                        bds[bi].members.push(d.id.clone());
                    }
                }
            }
        }
        // notes
        let mut notes: Vec<Note> = vec![];
        for (target, label) in &self.notes {
            let Some(o) = symbols.get(target) else {
                return err(format!("Note target '{target}' is unresolved"));
            };
            if o.kind != EK::Actor && o.kind != EK::Usecase {
                return err(format!("Note target '{target}' must be an actor or use case, not {}", o.kind.name()));
            }
            notes.push(Note { id: format!("note-{}", notes.len()), target: target.clone(), label: shown(&label.raw).into_owned(), label_type: label.ty() });
        }

        // the model
        let f = |id: &str| first.get(id).copied().unwrap_or(0);
        let mut order: Vec<usize> = (0..els.len()).collect();
        order.sort_by_key(|&i| f(&els[i].id));
        let mut actors: Vec<Actor> = vec![];
        let mut use_cases: Vec<UseCase> = vec![];
        let mut target_of: HashMap<String, (EK, usize)> = HashMap::new();
        for &i in &order {
            let s = &els[i];
            let styles: Vec<String> = s.styles.iter().map(|x| shown(x).into_owned()).collect();
            let label = shown(&s.label.raw).into_owned();
            let stereo = s.stereotype.as_deref().map(|x| shown(x).into_owned());
            let parent_id = s.parent.as_ref().map(|p| p.0.clone());
            if s.actor {
                let icon = s.icon.clone().filter(|i| !i.is_empty());
                let ty = if icon.is_some() { "icon" } else { s.actor_type.unwrap_or("normal") };
                target_of.insert(s.id.clone(), (EK::Actor, actors.len()));
                actors.push(Actor { id: s.id.clone(), label, label_type: s.label.ty(), r#type: ty, icon, business: s.business.unwrap_or(false), stereotype: stereo, parent_id, classes: s.classes.clone(), styles });
            } else {
                target_of.insert(s.id.clone(), (EK::Usecase, use_cases.len()));
                use_cases.push(UseCase { id: s.id.clone(), label, label_type: s.label.ty(), shape: if s.shape == Some(Shape::Rect) { "rect" } else { "ellipse" }, business: s.business.unwrap_or(false), stereotype: stereo, parent_id, classes: s.classes.clone(), styles });
            }
        }
        let mut border: Vec<usize> = (0..bds.len()).collect();
        border.sort_by_key(|&i| f(&bds[i].id));
        let mut boundaries: Vec<Boundary> = vec![];
        for &i in &border {
            let b = &bds[i];
            target_of.insert(b.id.clone(), (EK::Boundary, boundaries.len()));
            boundaries.push(Boundary { id: b.id.clone(), label: shown(&b.label.raw).into_owned(), label_type: b.label.ty(), r#type: b.ty.unwrap_or("rect"), members: b.members.clone(), classes: b.classes.clone(), styles: vec![] });
        }
        let mut jorder: Vec<usize> = (0..self.jsons.len()).collect();
        jorder.sort_by_key(|&i| f(&self.jsons[i].id));
        let mut json_tables: Vec<JsonTable> = vec![];
        for &i in &jorder {
            let j = &self.jsons[i];
            target_of.insert(j.id.clone(), (EK::Json, json_tables.len()));
            let rows = json::rows(&j.value)
                .into_iter()
                .map(|r| JsonRow { key: shown(&r.key).into_owned(), accessible_key: shown(&r.accessible_key).into_owned(), value: shown(&r.value).into_owned() })
                .collect();
            json_tables.push(JsonTable { id: j.id.clone(), value: json::to_value(&j.value), property_order: json::property_order(&j.value), rows, classes: j.classes.clone(), styles: vec![] });
        }
        let mut relationships: Vec<Relationship> = vec![];
        for r in &rels {
            if r.explicit {
                target_of.insert(r.id.clone(), (EK::Edge, relationships.len()));
            }
            relationships.push(Relationship {
                id: r.id.clone(),
                explicit_id: r.explicit,
                source: r.source.clone(),
                target: r.target.clone(),
                r#type: r.ty.name(),
                arrow_type: r.arrow.name(),
                label: r.label.as_ref().map(|l| shown(&l.raw).into_owned()),
                label_type: r.label.as_ref().map(|l| l.ty()),
                minlen: r.minlen,
                classes: vec![],
                styles: vec![],
                animate: r.animate,
                animation: r.animation,
            });
        }
        let mut class_defs: Vec<ClassDef> = vec![];
        for (ids, styles) in &self.class_defs {
            for id in ids {
                let def = ClassDef { id: id.clone(), styles: styles.iter().map(|s| shown(s).into_owned()).collect() };
                match class_defs.iter_mut().find(|c| &c.id == id) {
                    Some(c) => *c = def,
                    None => class_defs.push(def),
                }
            }
        }

        // `class` and `style` reach what the id resolves to
        let stylable = |id: &str| -> Option<(EK, usize)> {
            let t = target_of.get(id)?;
            (symbols.get(id)?.kind == t.0).then_some(*t)
        };
        macro_rules! with_target {
            ($t:expr, |$c:ident, $s:ident| $body:expr) => {
                match $t {
                    (EK::Actor, i) => { let e = &mut actors[i]; let ($c, $s) = (&mut e.classes, &mut e.styles); $body }
                    (EK::Usecase, i) => { let e = &mut use_cases[i]; let ($c, $s) = (&mut e.classes, &mut e.styles); $body }
                    (EK::Boundary, i) => { let e = &mut boundaries[i]; let ($c, $s) = (&mut e.classes, &mut e.styles); $body }
                    (EK::Json, i) => { let e = &mut json_tables[i]; let ($c, $s) = (&mut e.classes, &mut e.styles); $body }
                    (EK::Edge, i) => { let e = &mut relationships[i]; let ($c, $s) = (&mut e.classes, &mut e.styles); $body }
                }
            };
        }
        for (targets, classes) in &self.class_assignments {
            for t in targets {
                let Some(tg) = stylable(t) else {
                    return err(format!("Class/style target '{t}' is unresolved or anonymous"));
                };
                with_target!(tg, |c, _s| push_unique(c, classes));
            }
        }
        for (t, styles) in &self.style_assignments {
            let Some(tg) = stylable(t) else {
                return err(format!("Class/style target '{t}' is unresolved or anonymous"));
            };
            with_target!(tg, |_c, s| s.extend(styles.iter().map(|x| shown(x).into_owned())));
        }

        let nodes = els.len() + bds.len() + self.jsons.len() + notes.len();
        if nodes > limits.max_nodes {
            return err(format!("The diagram has more than {} actors, use cases, boundaries, JSON nodes and notes, the limit.", limits.max_nodes));
        }
        if self.relationships.len() > limits.max_edges {
            return err(format!("The diagram has more than {} relationships, the limit.", limits.max_edges));
        }
        Ok(Document {
            actors,
            use_cases,
            boundaries,
            relationships,
            notes,
            json_tables,
            class_defs,
            direction: self.direction,
            acc_title: shown(&self.acc_title).into_owned(),
            acc_descr: shown(&self.acc_descr).into_owned(),
            title,
        })
    }

    fn collect_element(&self, d: &ElementDraft, symbols: &mut HashMap<String, Origin>, els: &mut Vec<ES>, ix: &mut HashMap<String, usize>) -> R<()> {
        let kind = if d.actor { EK::Actor } else { EK::Usecase };
        clash(&d.id, d.generated, kind, symbols.get(&d.id))?;
        if let Some(&i) = ix.get(&d.id) {
            return merge(&mut els[i], d);
        }
        let mut st = ES {
            actor: d.actor,
            id: d.id.clone(),
            label: d.label.clone(),
            start: d.start,
            parent: d.parent.clone(),
            shape: d.shape,
            stereotype: d.stereotype.clone(),
            classes: d.classes.clone(),
            styles: vec![],
            actor_type: None,
            icon: None,
            business: None,
        };
        declaration_metadata(&mut st, d.metadata.as_deref())?;
        ix.insert(d.id.clone(), els.len());
        els.push(st);
        symbols.insert(d.id.clone(), Origin { kind, generated: d.generated });
        Ok(())
    }

    fn apply_metadata(&self, symbols: &HashMap<String, Origin>, els: &mut [ES], el_ix: &HashMap<String, usize>, bds: &mut [BS], bd_ix: &HashMap<String, usize>, rels: &mut [RS]) -> R<()> {
        let mut edge_ix: HashMap<&str, usize> = HashMap::new();
        for (i, r) in rels.iter().enumerate() {
            edge_ix.insert(&r.id, i);
        }
        let edge_ix: HashMap<String, usize> = edge_ix.into_iter().map(|(k, v)| (k.to_string(), v)).collect();
        for (target, props) in &self.assignments {
            let Some(origin) = symbols.get(target) else {
                return err(format!("Metadata target '{target}' is unresolved"));
            };
            match origin.kind {
                EK::Actor | EK::Usecase if el_ix.contains_key(target) => {
                    let e = &mut els[el_ix[target]];
                    for p in props {
                        if e.actor {
                            actor_property(e, p, true)?;
                        } else if p.key == "business" {
                            let PropValue::Bool(b) = p.value else {
                                return err(format!("Metadata property '{}' is invalid for usecase '{}'", p.key, e.id));
                            };
                            e.business = Some(b);
                        } else {
                            return err(format!("Metadata property '{}' is invalid for usecase '{}'", p.key, e.id));
                        }
                    }
                }
                EK::Boundary => {
                    for p in props {
                        let ty = match (&p.value, p.key.as_str()) {
                            (PropValue::Str(s), "type") => ["rect", "package"].into_iter().find(|t| t == s),
                            _ => None,
                        };
                        match ty {
                            Some(t) => {
                                if let Some(&bi) = bd_ix.get(target) {
                                    bds[bi].ty = Some(t);
                                }
                            }
                            None => return err(format!("Metadata property '{}' is invalid for boundary '{target}'", p.key)),
                        }
                    }
                }
                EK::Edge => {
                    let Some(&ri) = edge_ix.get(target) else {
                        return err(format!("Metadata target '{target}' is not an explicit edge"));
                    };
                    let e = &mut rels[ri];
                    for p in props {
                        match (p.key.as_str(), &p.value) {
                            ("animate", PropValue::Bool(b)) => e.animate = *b,
                            ("animation", PropValue::Str(s)) if s == "fast" || s == "slow" => {
                                e.animation = Some(if s == "fast" { "fast" } else { "slow" });
                                e.animate = true;
                            }
                            _ => return err(format!("Metadata property '{}' is invalid for edge '{target}'", p.key)),
                        }
                    }
                }
                _ => {
                    if let Some(p) = props.first() {
                        return err(format!("Metadata property '{}' is invalid for {} '{target}'", p.key, origin.kind.name()));
                    }
                }
            }
        }
        for e in rels.iter_mut() {
            if e.animation.is_some() {
                e.animate = true;
            }
        }
        Ok(())
    }
}

/// v12's checks of a declaration against the id's earlier one: another kind, or a generated id
/// on either side
fn clash(id: &str, generated: bool, kind: EK, origin: Option<&Origin>) -> R<()> {
    let Some(o) = origin else { return Ok(()) };
    if o.kind != kind {
        return err(format!("ID '{id}' is declared as both {} and {}", o.kind.name(), kind.name()));
    }
    if o.generated || generated {
        return err(format!("Generated ID '{id}' collides with another declaration"));
    }
    Ok(())
}

fn merge(e: &mut ES, d: &ElementDraft) -> R<()> {
    if e.label != d.label {
        return err(format!("ID '{}' has conflicting labels", d.id));
    }
    if let (Some(a), Some(b)) = (d.shape, e.shape) {
        if a != b {
            return err(format!("Use case '{}' has conflicting shapes", d.id));
        }
    }
    if let (Some(a), Some(b)) = (&d.parent, &e.parent) {
        if a.0 != b.0 {
            return err(format!("Element '{}' belongs to more than one system boundary", d.id));
        }
    }
    if let (Some(a), Some(b)) = (&d.stereotype, &e.stereotype) {
        if a != b {
            return err(format!("Element '{}' has conflicting stereotypes", d.id));
        }
    }
    if e.shape.is_none() {
        e.shape = d.shape;
    }
    if e.parent.is_none() {
        e.parent = d.parent.clone();
    }
    if e.stereotype.is_none() {
        e.stereotype = d.stereotype.clone();
    }
    push_unique(&mut e.classes, &d.classes);
    declaration_metadata(e, d.metadata.as_deref())
}

fn collect_boundary(d: &BoundaryDraft, symbols: &mut HashMap<String, Origin>, bds: &mut Vec<BS>, ix: &mut HashMap<String, usize>) -> R<()> {
    clash(&d.id, d.generated, EK::Boundary, symbols.get(&d.id))?;
    if let Some(&i) = ix.get(&d.id) {
        if bds[i].label != d.label {
            return err(format!("Boundary '{}' has conflicting titles", d.id));
        }
        push_unique(&mut bds[i].classes, &d.classes);
        return Ok(());
    }
    ix.insert(d.id.clone(), bds.len());
    bds.push(BS { id: d.id.clone(), label: d.label.clone(), ty: None, classes: d.classes.clone(), members: vec![] });
    symbols.insert(d.id.clone(), Origin { kind: EK::Boundary, generated: d.generated });
    Ok(())
}

fn register_unique(symbols: &mut HashMap<String, Origin>, id: &str, kind: EK) -> R<()> {
    if let Some(p) = symbols.get(id) {
        return err(format!("ID '{id}' is declared more than once ({} and {})", p.kind.name(), kind.name()));
    }
    symbols.insert(id.to_string(), Origin { kind, generated: false });
    Ok(())
}

fn resolve_endpoint(end: &Endpoint, symbols: &mut HashMap<String, Origin>, els: &mut Vec<ES>, ix: &mut HashMap<String, usize>, first: &mut HashMap<String, usize>) -> R<EK> {
    if end.classes && !end.declaration {
        return err(format!("Relationship endpoint '{}' uses ::: without declaring the node", end.id));
    }
    if let Some(o) = symbols.get(&end.id) {
        return Ok(o.kind);
    }
    ix.insert(end.id.clone(), els.len());
    els.push(ES { actor: false, id: end.id.clone(), label: end.label.clone(), start: end.start, parent: None, shape: Some(Shape::Ellipse), stereotype: None, classes: vec![], styles: vec![], actor_type: None, icon: None, business: None });
    symbols.insert(end.id.clone(), Origin { kind: EK::Usecase, generated: end.generated });
    match first.get_mut(&end.id) {
        Some(w) => *w = (*w).min(end.start),
        None => {
            first.insert(end.id.clone(), end.start);
        }
    }
    Ok(EK::Usecase)
}

fn check_relationship(d: &RelDraft, sk: EK, tk: EK) -> R<()> {
    let allowed = |k: EK| matches!(k, EK::Actor | EK::Usecase | EK::Json);
    if !allowed(sk) {
        return err(format!("Relationship source '{}' cannot be {}", d.source.id, sk.name()));
    }
    if !allowed(tk) {
        return err(format!("Relationship target '{}' cannot be {}", d.target.id, tk.name()));
    }
    let bad = match d.ty {
        RelType::Include | RelType::Extend => sk != EK::Usecase || tk != EK::Usecase,
        RelType::Generalization => (sk != EK::Actor && sk != EK::Usecase) || sk != tk,
        RelType::Association => (sk == EK::Json || tk == EK::Json) && !matches!(d.arrow, ArrowT::Point | ArrowT::ReversedPoint | ArrowT::Line),
    };
    if bad {
        return err(format!("Invalid relationship '{}' to '{}'", d.source.id, d.target.id));
    }
    Ok(())
}

fn declaration_metadata(st: &mut ES, props: Option<&[Prop]>) -> R<()> {
    for p in props.unwrap_or(&[]) {
        if st.actor {
            actor_property(st, p, false)?;
        } else if let ("business", PropValue::Bool(b)) = (p.key.as_str(), &p.value) {
            if st.business.is_some_and(|x| x != *b) {
                return err(format!("Use case '{}' has conflicting business metadata", st.id));
            }
            st.business = Some(*b);
        } else {
            return err(format!("Metadata property '{}' is invalid for usecase '{}'", p.key, st.id));
        }
    }
    Ok(())
}

/// `type`, `icon` or `business` of an actor; a standalone `X@{…}` replaces, a declaration may not
fn actor_property(st: &mut ES, p: &Prop, replace: bool) -> R<()> {
    let clash = |what: &str| err(format!("Actor '{}' has conflicting {what} metadata", st.id));
    match (p.key.as_str(), &p.value) {
        ("type", v) if geometry(v).is_some() => {
            let g = geometry(v).unwrap();
            if !replace && st.actor_type.is_some_and(|t| t != g) {
                return clash("type");
            }
            st.actor_type = Some(g);
        }
        ("icon", PropValue::Str(s)) => {
            if !replace && st.icon.as_ref().is_some_and(|i| i != s) {
                return clash("icon");
            }
            st.icon = Some(s.clone());
        }
        ("business", PropValue::Bool(b)) => {
            if !replace && st.business.is_some_and(|x| x != *b) {
                return clash("business");
            }
            st.business = Some(*b);
        }
        _ => return err(format!("Metadata property '{}' is invalid for actor '{}'", p.key, st.id)),
    }
    Ok(())
}

fn check_elements(els: &[ES]) -> R<()> {
    let _ = HashSet::<u8>::new();
    for s in els {
        let icon = s.icon.as_deref().is_some_and(|i| !i.is_empty());
        let ty = if icon { "icon" } else { s.actor_type.unwrap_or("normal") };
        if s.actor {
            if icon && s.actor_type.is_some_and(|t| t != "normal") {
                return err(format!("Actor '{}' cannot combine icon with type", s.id));
            }
            if s.business == Some(true) && (ty == "icon" || ty == "awesome") {
                return err(format!("Business actor '{}' must use normal or hollow geometry", s.id));
            }
        } else if s.shape == Some(Shape::Rect) && s.business == Some(true) {
            return err(format!("Rectangular use case '{}' cannot be a business use case", s.id));
        }
        let _ = s.start;
    }
    Ok(())
}
