//! The YAML diagram's model: what Mermaid 13's parser builds (`prepare(src).parse.model`, minus
//! its warnings and source ranges). It is the JSON diagram's model, with the YAML alias a value
//! may also be, and a string that is a literal block (drawn with its line breaks).

use serde::Serialize;

pub use crate::jsondiagram::{ClassDef, Styled};

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Value {
    String {
        value: String,
        /// a `|` literal block: its line breaks are drawn as lines
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        multiline: bool,
        path: String,
        ast: String,
    },
    /// the number as written (`1.0`, `0x1f`, `.inf`): it is drawn as the author wrote it
    Number { text: String, path: String, ast: String },
    Boolean { value: bool, path: String, ast: String },
    Null { path: String, ast: String },
    Object { members: Vec<Member>, path: String, ast: String },
    Array { items: Vec<Value>, path: String, ast: String },
    /// `*name`: a reference to an anchored node, by the AST id of the node
    Alias {
        name: String,
        target: String,
        /// the anchored scalar, when the anchor sits on a scalar (which has no box)
        #[serde(skip_serializing_if = "Option::is_none")]
        scalar: Option<Box<Value>>,
        path: String,
        ast: String,
    },
}

impl Value {
    pub fn path(&self) -> &str {
        match self {
            Value::String { path, .. } | Value::Number { path, .. } | Value::Boolean { path, .. } | Value::Null { path, .. } | Value::Object { path, .. } | Value::Array { path, .. } | Value::Alias { path, .. } => path,
        }
    }

    pub fn ast(&self) -> &str {
        match self {
            Value::String { ast, .. } | Value::Number { ast, .. } | Value::Boolean { ast, .. } | Value::Null { ast, .. } | Value::Object { ast, .. } | Value::Array { ast, .. } | Value::Alias { ast, .. } => ast,
        }
    }

    /// a non-empty object or array: a summary row with a port
    pub fn nested(&self) -> bool {
        match self {
            Value::Object { members, .. } => !members.is_empty(),
            Value::Array { items, .. } => !items.is_empty(),
            _ => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Member {
    pub key: String,
    pub value: Value,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Document {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<Value>,
    /// the front matter's `title`: the root box's header
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// `LR` (the default), `RL`, `TB` or `BT`
    pub direction: &'static str,
    #[serde(rename = "classDefs")]
    pub class_defs: Vec<ClassDef>,
    pub styled: Vec<Styled>,
    /// the AST ids of the objects and arrays a `path@{ view: collapsed }` folds
    pub folded: Vec<String>,
    /// the AST ids of the ones `view: expanded` keeps open under `json.collapseDepth`
    pub expanded: Vec<String>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
}
