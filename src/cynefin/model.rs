use serde::Serialize;

pub const DOMAIN_NAMES: [&str; 5] = ["complex", "complicated", "clear", "chaotic", "confusion"];

/// An item of a domain.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Item {
    pub label: String,
    /// a `"`...`"` string with backticks just inside the quotes
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
}

/// A domain and the items of its last block, at the place of its first.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Domain {
    pub name: &'static str,
    pub items: Vec<Item>,
}

/// A transition between two different domains.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Transition {
    pub from: &'static str,
    pub to: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
}

/// What Mermaid builds for a cynefin diagram (without AST ids and warnings).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Document {
    pub domains: Vec<Domain>,
    pub transitions: Vec<Transition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
}
