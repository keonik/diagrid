//! The treeView model. Serialized with `serde`, a [`Document`] is the JSON Mermaid 13 builds
//! (`prepare(src).parse.model`), minus AST ids, source ranges, warnings, the flat `nodes` list
//! (the same nodes as `roots`, depth first) and `glyphIcons`.

use serde::Serialize;

/// One row of the tree.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Node {
    /// the name: quotes stripped, a bare name's trailing blanks cut, then a trailing `/` cut
    pub name: String,
    /// whether the name ended with `/`
    pub directory: bool,
    /// a quoted markdown string (`` "`name`" ``): `name` keeps the backticks
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    /// 0 for a node at the top
    pub depth: usize,
    /// the length of the blank run before the name (a tab counts 1; four per depth after the
    /// box-drawing pass)
    pub level: usize,
    /// the `icon(...)` written for it; `none` for `icon(none)` and `icon()`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// the class of its `:::name`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub css_class: Option<String>,
    /// the text of its `## ...`, trimmed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    pub children: Vec<Node>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Default)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// the nodes at the top, in source order
    pub roots: Vec<Node>,
    /// the in-text `title` if not empty, else the front matter's
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}

impl Document {
    /// every node, depth first
    pub fn walk(&self, mut f: impl FnMut(&Node)) {
        let mut stack: Vec<&Node> = self.roots.iter().rev().collect();
        while let Some(n) = stack.pop() {
            f(n);
            stack.extend(n.children.iter().rev());
        }
    }
}
