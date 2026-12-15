//! The model a c4-beta diagram parses to: what Mermaid 13's `C4BetaModel` holds (minus AST ids,
//! warnings and source ranges), so a [`Document`] serialized with `serde` is the JSON Mermaid builds.

use serde::{Serialize, Serializer};

/// an element of the diagram, in statement order, a parent before its children
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Element {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub description: String,
    /// empty for a person and a software system
    pub technology: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub instances: Option<String>,
    /// the fields written as a quoted markdown string, backticks kept
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markdown: Vec<&'static str>,
    pub tags: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    pub boundary: bool,
}

fn step<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match *v {
        Some(f) if f.is_finite() && f.fract() == 0.0 && f < 9_007_199_254_740_992.0 => s.serialize_u64(f as u64),
        Some(f) if f.is_finite() => s.serialize_f64(f),
        _ => s.serialize_none(),
    }
}

/// a relation; `a <-- b` is stored as `b -> a`
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Relation {
    pub from: String,
    pub to: String,
    /// `none` or `arrow`
    pub start: &'static str,
    pub end: &'static str,
    pub description: String,
    pub technology: String,
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "step")]
    pub step: Option<f64>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub markdown: Vec<&'static str>,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub key: String,
    pub value: String,
}

/// `style <target> key:value, ...`: the target is a tag or an element kind
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Style {
    pub target: String,
    pub entries: Vec<Entry>,
    /// the statement's line
    pub line: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Document {
    /// `context`, `container`, `component`, `dynamic` or `deployment`
    pub kind: &'static str,
    /// `TB`, `BT`, `LR` or `RL`
    pub direction: &'static str,
    pub legend: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
    pub elements: Vec<Element>,
    pub relations: Vec<Relation>,
    pub styles: Vec<Style>,
}
