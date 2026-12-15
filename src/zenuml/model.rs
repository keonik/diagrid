//! The ZenUML model: what Mermaid 13's parser builds (`prepare(src).parse.model`, minus its
//! warnings), and the builder that holds participants, groups and the ids of the AST while the
//! parser runs.

use std::collections::HashMap;

use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};

/// the caller of a message at the top of a diagram with no `@Starter`
pub const IMPLICIT_STARTER: &str = "_STARTER_";

/// Mermaid's default limits on a parse
pub const MAX_EDGES: usize = 5_000;
pub const MAX_NODES: usize = 10_000;
pub const MAX_DEPTH: usize = 100;

/// the shape of a participant. Mermaid looks the `@Annotator` up in a plain JS object, so an
/// annotator that is a property of every object (`@constructor`, `@toString`, ...) gives a
/// function there, which its JSON drops (`Missing`), and `@__proto__` the empty object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PKind {
    Std(&'static str),
    Missing,
    EmptyObject,
}

impl PKind {
    pub fn is_missing(&self) -> bool {
        matches!(self, PKind::Missing)
    }

    pub fn is_participant(&self) -> bool {
        *self == PKind::Std("participant")
    }
}

impl Serialize for PKind {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self {
            PKind::Std(k) => s.serialize_str(k),
            PKind::EmptyObject => s.serialize_map(Some(0))?.end(),
            PKind::Missing => s.serialize_none(),
        }
    }
}

/// a JSON number that prints as an integer when it is one
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Width(pub f64);

impl Serialize for Width {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if self.0.fract() == 0.0 && self.0.abs() < 9e15 {
            s.serialize_i64(self.0 as i64)
        } else {
            s.serialize_f64(self.0)
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Participant {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "PKind::is_missing")]
    pub kind: PKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotator: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stereotype: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<Width>,
    #[serde(rename = "groupId", skip_serializing_if = "Option::is_none")]
    pub group_id: Option<String>,
    #[serde(rename = "isStarter", skip_serializing_if = "Option::is_none")]
    pub is_starter: Option<bool>,
    pub explicit: bool,
    #[serde(rename = "createdBy", skip_serializing_if = "Option::is_none")]
    pub created_by: Option<String>,
    pub ast: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Group {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    pub participants: Vec<String>,
    pub ast: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Section {
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub statements: Vec<Stmt>,
    pub ast: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Stmt {
    Sync {
        ast: String,
        from: String,
        to: String,
        method: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        args: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        assignee: Option<String>,
        #[serde(rename = "assigneeType", skip_serializing_if = "Option::is_none")]
        assignee_type: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
        statements: Vec<Stmt>,
    },
    Async {
        ast: String,
        from: String,
        to: String,
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
    },
    Create {
        ast: String,
        from: String,
        to: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        args: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        assignee: Option<String>,
        #[serde(rename = "assigneeType", skip_serializing_if = "Option::is_none")]
        assignee_type: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
        statements: Vec<Stmt>,
    },
    Return {
        ast: String,
        from: String,
        to: String,
        label: String,
        #[serde(rename = "explicitArrow", skip_serializing_if = "Option::is_none")]
        explicit_arrow: Option<bool>,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
    },
    Fragment {
        ast: String,
        fragment: &'static str,
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
        sections: Vec<Section>,
    },
    Ref {
        ast: String,
        participants: Vec<String>,
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
    },
    Divider {
        ast: String,
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        comment: Option<String>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct Document {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// the explicit `@Starter` participant
    #[serde(skip_serializing_if = "Option::is_none")]
    pub starter: Option<String>,
    #[serde(rename = "hasImplicitStarter")]
    pub has_implicit_starter: bool,
    pub participants: Vec<Participant>,
    pub groups: Vec<Group>,
    pub statements: Vec<Stmt>,
    #[serde(rename = "accTitle", skip_serializing_if = "Option::is_none")]
    pub acc_title: Option<String>,
    #[serde(rename = "accDescr", skip_serializing_if = "Option::is_none")]
    pub acc_descr: Option<String>,
}

/// the escapes of the ids: `%`, `>`, `@` and `#`
fn esc(name: &str) -> String {
    if !name.contains(['%', '>', '@', '#']) {
        return name.to_string();
    }
    let mut o = String::with_capacity(name.len() + 6);
    for c in name.chars() {
        match c {
            '%' => o.push_str("%25"),
            '>' => o.push_str("%3E"),
            '@' => o.push_str("%40"),
            '#' => o.push_str("%23"),
            c => o.push(c),
        }
    }
    o
}

/// What a declaration says about a participant.
#[derive(Default)]
pub struct Decl {
    pub id: String,
    pub label: Option<String>,
    pub kind: Option<PKind>,
    pub annotator: Option<String>,
    pub stereotype: Option<String>,
    pub color: Option<String>,
    pub width: Option<f64>,
    pub group_id: Option<String>,
    pub is_starter: bool,
}

#[derive(Default)]
pub struct Builder {
    pub title: Option<String>,
    pub acc_title: Option<String>,
    pub acc_descr: Option<String>,
    pub starter: Option<String>,
    pub has_implicit_starter: bool,
    participants: Vec<Participant>,
    by_id: HashMap<String, usize>,
    groups: Vec<Group>,
    participant_mentions: HashMap<String, usize>,
    edge_counts: HashMap<String, usize>,
    fragment_counts: HashMap<&'static str, usize>,
    group_count: usize,
    ref_count: usize,
    divider_count: usize,
    stmt_count: usize,
    total_edges: usize,
}

impl Builder {
    pub fn top_level_caller(&mut self) -> String {
        if let Some(s) = &self.starter {
            return s.clone();
        }
        self.has_implicit_starter = true;
        IMPLICIT_STARTER.to_string()
    }

    fn participant_ast_id(&mut self, id: &str) -> String {
        let base = format!("p:{}", esc(id));
        let n = self.participant_mentions.entry(base.clone()).or_insert(0);
        *n += 1;
        if *n == 1 { base } else { format!("{base}@{n}") }
    }

    /// the id of a message; an error when it is past the limit
    pub fn message_ast_id(&mut self, from: &str, to: &str) -> Result<String, String> {
        self.total_edges += 1;
        if self.total_edges > MAX_EDGES && self.total_edges - 1 <= MAX_EDGES {
            return Err(format!("The diagram has more than {MAX_EDGES} messages, the limit."));
        }
        let key = format!("m:{}>{}", esc(from), esc(to));
        let n = self.edge_counts.entry(key.clone()).or_insert(0);
        *n += 1;
        Ok(if *n == 1 { key } else { format!("{key}#{n}") })
    }

    pub fn fragment_ast_id(&mut self, kind: &'static str) -> String {
        let n = self.fragment_counts.entry(kind).or_insert(0);
        *n += 1;
        format!("f:{kind}#{n}")
    }

    pub fn group_ast_id(&mut self) -> String {
        self.group_count += 1;
        format!("g:{}", self.group_count)
    }

    pub fn ref_ast_id(&mut self) -> String {
        self.ref_count += 1;
        format!("ref:{}", self.ref_count)
    }

    pub fn divider_ast_id(&mut self) -> String {
        self.divider_count += 1;
        format!("div:{}", self.divider_count)
    }

    pub fn stmt_ast_id(&mut self) -> String {
        self.stmt_count += 1;
        format!("st:{}", self.stmt_count)
    }

    fn add(&mut self, p: Participant) -> Result<usize, String> {
        self.by_id.insert(p.id.clone(), self.participants.len());
        self.participants.push(p);
        if self.participants.len() > MAX_NODES && self.participants.len() - 1 <= MAX_NODES {
            return Err(format!("The diagram has more than {MAX_NODES} participants, the limit."));
        }
        Ok(self.participants.len() - 1)
    }

    /// reference a participant inside a message or `ref`; it is added if not yet seen
    pub fn ref_participant(&mut self, id: &str) -> Result<(), String> {
        let ast = self.participant_ast_id(id);
        if !self.by_id.contains_key(id) {
            self.add(Participant { id: id.to_string(), label: id.to_string(), kind: PKind::Std("participant"), annotator: None, stereotype: None, color: None, width: None, group_id: None, is_starter: None, explicit: false, created_by: None, ast })?;
        }
        Ok(())
    }

    /// declare or enrich a participant explicitly
    pub fn declare(&mut self, d: Decl) -> Result<String, String> {
        let ast = self.participant_ast_id(&d.id);
        let at = match self.by_id.get(&d.id) {
            None => self.add(Participant { id: d.id.clone(), label: d.label.clone().unwrap_or_else(|| d.id.clone()), kind: d.kind.unwrap_or(PKind::Std("participant")), annotator: None, stereotype: None, color: None, width: None, group_id: None, is_starter: None, explicit: true, created_by: None, ast: ast.clone() })?,
            Some(&i) => {
                let p = &mut self.participants[i];
                p.explicit = true;
                if let Some(l) = &d.label {
                    p.label = l.clone();
                }
                if let Some(k) = d.kind {
                    if !k.is_participant() {
                        p.kind = k;
                    }
                }
                i
            }
        };
        let p = &mut self.participants[at];
        if d.annotator.is_some() {
            p.annotator = d.annotator;
        }
        if d.stereotype.is_some() {
            p.stereotype = d.stereotype;
        }
        if d.color.is_some() {
            p.color = d.color;
        }
        if let Some(w) = d.width {
            p.width = Some(Width(w));
        }
        if d.group_id.is_some() {
            p.group_id = d.group_id;
        }
        if d.is_starter {
            p.is_starter = Some(true);
            self.starter = Some(p.id.clone());
        }
        Ok(ast)
    }

    pub fn set_starter(&mut self, id: &str) -> Result<String, String> {
        self.declare(Decl { id: id.to_string(), kind: Some(PKind::Std("starter")), is_starter: true, ..Default::default() })
    }

    /// record `createdBy` on a participant instantiated by `new Target()`
    pub fn mark_created(&mut self, id: &str, ast: &str) {
        if let Some(&i) = self.by_id.get(id) {
            if self.participants[i].created_by.is_none() {
                self.participants[i].created_by = Some(ast.to_string());
            }
        }
    }

    pub fn add_group(&mut self, g: Group) {
        self.groups.push(g);
    }

    pub fn build(self, statements: Vec<Stmt>, front_matter_title: Option<String>) -> Document {
        Document {
            title: self.title.or(front_matter_title),
            starter: self.starter,
            has_implicit_starter: self.has_implicit_starter,
            participants: self.participants,
            groups: self.groups,
            statements,
            acc_title: self.acc_title,
            acc_descr: self.acc_descr,
        }
    }
}
