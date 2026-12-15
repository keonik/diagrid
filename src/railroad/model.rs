//! The railroad model: what Mermaid 13's four railroad parsers produce (one model for the four
//! notations: IR, EBNF, ABNF and PEG). Serialized with `serde`, a [`Document`] is the JSON Mermaid
//! builds (minus source ranges and warnings).

use serde::{Serialize, Serializer};

/// A repeat bound: `max` is infinite (JSON `null`) when unbounded.
fn bound<S: Serializer>(f: &f64, s: S) -> Result<S::Ok, S::Error> {
    if f.is_infinite() {
        return s.serialize_none();
    }
    // JavaScript prints the shortest digits that read back as the same number; so does `{}`
    let text = format!("{f}");
    match text.parse::<u64>() {
        Ok(n) => s.serialize_u64(n),
        Err(_) => s.serialize_f64(*f),
    }
}

/// One expression of a rule.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(tag = "type", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum Node {
    /// literal text, drawn in a rounded box
    Terminal { ast_id: String, value: String },
    /// a reference to a rule, drawn in a square box
    Nonterminal { ast_id: String, name: String },
    /// two or more elements in a row
    Sequence { ast_id: String, elements: Vec<Node> },
    /// two or more alternatives
    Choice { ast_id: String, alternatives: Vec<Node> },
    /// an element that may be skipped
    Optional { ast_id: String, element: Box<Node> },
    /// an element repeated `min` to `max` times; only `min == 0` changes the drawing
    Repetition {
        ast_id: String,
        element: Box<Node>,
        #[serde(serialize_with = "bound")]
        min: f64,
        #[serde(serialize_with = "bound")]
        max: f64,
    },
    /// text drawn in a dashed box; `literal` marks one made from tokens (PEG's predicates and `.`)
    Special {
        ast_id: String,
        text: String,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        literal: bool,
    },
}

impl Node {
    pub fn ast_id(&self) -> &str {
        match self {
            Node::Terminal { ast_id, .. }
            | Node::Nonterminal { ast_id, .. }
            | Node::Sequence { ast_id, .. }
            | Node::Choice { ast_id, .. }
            | Node::Optional { ast_id, .. }
            | Node::Repetition { ast_id, .. }
            | Node::Special { ast_id, .. } => ast_id,
        }
    }
}

/// One rule, `name = definition ;` (or `::=`, `<-`), in source order.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub name: String,
    /// `rule:<name>`, `rule:<name>@2` for the second rule of that name
    pub ast_id: String,
    pub definition: Node,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// `railroad`, `railroadEbnf`, `railroadAbnf` or `railroadPeg`
    pub notation: &'static str,
    pub rules: Vec<Rule>,
    /// the in-text `title` if not empty, else the front matter's
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}

/// One diagnostic of a parse that recovers from errors.
#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    /// `UNEXPECTED`, `UNCLOSED_STRING`, `UNCLOSED_COMMENT`, `UNEXPECTED_CHARACTER`, `DEPTH_LIMIT`, …
    pub code: &'static str,
    /// 1-based line of the problem in the source
    pub line: usize,
    pub message: String,
}
