//! The treemap model: what Mermaid 13's treemap parser builds. Serialized with `serde`, a
//! [`Document`] is the JSON Mermaid builds (minus AST ids and warnings).

use serde::{Serialize, Serializer};

/// A row of the tree: a section (`"name"`) or a leaf (`"name": value`).
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    /// `Section` or `Leaf`
    pub r#type: &'static str,
    /// the name between the quotes (a markdown name keeps its backticks)
    pub name: String,
    /// the name was written as a markdown string
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    /// a leaf's value: `parseFloat` of the text with commas removed (`NaN` for `.`)
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "js_number")]
    pub value: Option<f64>,
    /// the `:::name` written after the name or value
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_selector: Option<String>,
    /// 0 for a row at the top
    pub depth: usize,
    /// the rows under a section (always empty on a leaf)
    pub children: Vec<Node>,
}

/// A number as `JSON.stringify` writes it and `JSON.parse` reads it back: integers as integers,
/// `NaN` and infinities as `null`.
fn js_number<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match *v {
        // JSON.stringify writes the shortest digits, padded with zeros, which reads back as that integer
        Some(x) if x.is_finite() && x.fract() == 0.0 && (0.0..1e21).contains(&x) => match format!("{x}").parse::<u64>() {
            Ok(n) => s.serialize_u64(n),
            Err(_) => s.serialize_f64(x),
        },
        Some(x) if x.is_finite() && x.fract() == 0.0 && x < 0.0 && x > -9.2e18 => s.serialize_i64(x as i64),
        Some(x) => s.serialize_f64(x),
        None => s.serialize_none(),
    }
}

/// A `classDef` with every style written for it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Class {
    pub name: String,
    /// the styles of all its `classDef` lines in source order, split on `;` and `,` (`\,` is a comma)
    pub styles: Vec<String>,
    /// the styles that are a bare text property name (`color`, `font-size`, ...)
    pub text_styles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// the rows at the top, in source order
    pub roots: Vec<Node>,
    pub classes: Vec<Class>,
    pub acc_title: String,
    pub acc_descr: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
}

impl Document {
    /// the classes' styles, by name
    pub fn class_styles(&self, name: &str) -> &[String] {
        self.classes.iter().find(|c| c.name == name).map_or(&[], |c| &c.styles)
    }
}
