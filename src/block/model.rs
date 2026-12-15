//! The block model: what Mermaid 13's parser builds (blocks as a tree in source order, edges,
//! class definitions), minus AST ids and warnings.

use serde::Serialize;

use crate::sankey::model::num;

/// a block's shape, as Mermaid names it: `na` (no shape written), `square`, `round`, `circle`,
/// `rect_left_inv_arrow`, `diamond`, `hexagon`, `stadium`, `subroutine`, `cylinder`,
/// `doublecircle`, `lean_right`, `lean_left`, `trapezoid`, `inv_trapezoid`, `block_arrow`,
/// `composite` or `space`
pub type BlockType = &'static str;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Block {
    pub id: String,
    pub r#type: BlockType,
    /// the quoted label, the id for a block without one, empty for a composite without one
    pub label: String,
    /// the label was written as a markdown string
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    /// columns taken, 1 to 1,000
    #[serde(serialize_with = "num")]
    pub span: f64,
    /// a composite's last `columns` (-1 for `auto`)
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "opt_num")]
    pub columns: Option<f64>,
    /// for a space: how many cells of one column it takes
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "opt_num")]
    pub cells: Option<f64>,
    /// a block arrow's directions as written, trimmed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub directions: Option<Vec<String>>,
    pub classes: Vec<String>,
    pub styles: Vec<String>,
    /// an anonymous `block … end`
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub anonymous: bool,
    /// a composite's palette slot: composites numbered in declaration order
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color_index: Option<usize>,
    pub children: Vec<Block>,
}

fn opt_num<S: serde::Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(v) => num(v, s),
        None => s.serialize_none(),
    }
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    /// `<k>-<start>-<end>` for the k-th edge between the two
    pub id: String,
    pub start: String,
    pub end: String,
    pub label: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    /// `arrow_point`, `arrow_circle`, `arrow_cross`, `arrow_open` or empty
    pub arrow_type_start: &'static str,
    pub arrow_type_end: &'static str,
    /// `normal` or `thick`
    pub thickness: &'static str,
    /// `solid` or `dotted`
    pub pattern: &'static str,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ClassDef {
    pub id: String,
    pub styles: Vec<String>,
    pub text_styles: Vec<String>,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// the top-level blocks in source order
    pub blocks: Vec<Block>,
    /// the top level's last `columns` (-1 for `auto` or none)
    #[serde(serialize_with = "num")]
    pub columns: f64,
    pub edges: Vec<Edge>,
    pub class_defs: Vec<ClassDef>,
}
