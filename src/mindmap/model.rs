//! The mindmap model: what Mermaid 13's parser builds (`MindmapModel`), minus AST ids, source
//! ranges and warnings.

use serde::Serialize;

/// A node's shape, from its opener: `[` rect, `(` rounded when closed by `)` and cloud otherwise,
/// `((` circle, `)` cloud, `))` bang, `{{` hexagon; no shape, `-)` and `(-` give the default.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    Default,
    Rect,
    Rounded,
    Circle,
    Cloud,
    Bang,
    Hexagon,
}

/// A `::icon(…)` reference.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Icon {
    /// the text between the parentheses, as written
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Node {
    /// the id as written, or the label for a node written without one
    pub id: String,
    /// the text in the shape, or the id when shapeless
    pub label: String,
    /// the label was written as a markdown string (`"`…`"`)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    pub shape: Shape,
    /// the indent width less the root's; 0 for the root
    pub level: usize,
    /// depth in the tree; 0 for the root
    pub depth: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<usize>,
    pub children: Vec<usize>,
    /// the words of the last `:::` line after the node
    pub classes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<Icon>,
    /// colour section: none for the root
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Document {
    /// in source order (depth-first); `nodes[0]` is the root; empty when the text has no node
    pub nodes: Vec<Node>,
    /// how sections were assigned: `branch` or `depth`
    #[serde(rename = "colorBy")]
    pub color_by: String,
    /// the front matter's title
    #[serde(skip)]
    pub title: Option<String>,
}

/// the number of non-root sections
pub const SECTIONS: usize = 11;
