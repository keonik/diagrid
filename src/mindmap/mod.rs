//! Mermaid `mindmap` text to a model and an SVG, without a browser: a port of Mermaid 13's own
//! mindmap front end (its lexer, which keeps the rules and start conditions of Mermaid 12's jison
//! lexer, its recursive-descent parser and its model builder), tested against Mermaid's parser on
//! Mermaid's own test corpus (`tests/conformance_mindmap.rs`).
//!
//! ```
//! let doc = diagrid::mindmap::parse("mindmap\n  root((Root))\n    a[Square]\n    b\n").unwrap();
//! assert_eq!(doc.nodes.len(), 3);
//! assert_eq!(doc.nodes[1].parent, Some(0));
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, ranges and
//! warnings). The error is a message, not Mermaid's wording.
//!
//! [`render`] draws the mindmap as SVG with Mermaid 13's default `tree` layout engine: a
//! two-sided tidy tree (root in the middle, its first branches to the right and the rest to the
//! left, each branch a band, a parent centred on its first and last child, edges as cubic curves
//! between node sides), ported from `core/src/layout/tree`. Linear time.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem.
//! * `::icon(…)` is drawn as the reference as written (Mermaid does the same where no icons
//!   extension is loaded; diagrid ships no icon packs) and a note says so.
//! * Only `mindmap.colorBy` (parse) and `mindmap.padding` / `maxNodeWidth` (draw) of the
//!   diagram's configuration are read, together with the theme.
//! * `layout:` other than the default (`tree`) is drawn with `tree` too.

mod draw;
mod lex;
mod model;
mod parse;
pub(crate) mod json;
pub(crate) mod prep;
pub(crate) mod yaml;

pub use draw::{Rendered, render};
pub use model::{Document, Icon, Node, SECTIONS, Shape};

/// Mermaid's limits on a diagram: the text's length in UTF-16 units, nodes and depth.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 10,000 nodes, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid `mindmap`, with Mermaid's default [`Limits`]. Use [`parse_with`] and
/// [`Limits::NONE`] for larger diagrams.
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, &Limits::MERMAID)
}

/// `mindmap.colorBy` from the diagram's configuration: `depth`, or else `branch`
fn color_by(src: &str) -> &'static str {
    if !src.contains("colorBy") {
        return "branch";
    }
    let mut v: Option<serde_json::Value> = None;
    for c in prep::configs(src) {
        if let Some(x) = c.get("mindmap").and_then(|m| m.get("colorBy")) {
            v = Some(x.clone());
        }
    }
    if v.as_ref().and_then(|x| x.as_str()) == Some("depth") { "depth" } else { "branch" }
}

/// [`parse`] with other limits.
pub fn parse_with(src: &str, limits: &Limits) -> Result<Document, String> {
    if src.len() > limits.max_source_length {
        let n = src.encode_utf16().count();
        if n > limits.max_source_length {
            return Err(format!("The diagram text is {n} characters long, over the limit of {}.", limits.max_source_length));
        }
    }
    let prepared = prep::prepare_marked(src, true)?;
    let found = src[prepared.start..].starts_with("mindmap") || prepared.cut_start.is_some_and(|i| prepared.cut_body[i..].starts_with("mindmap"));
    if !found {
        return Err("No diagram type detected: a mindmap starts with `mindmap`.".into());
    }
    let toks = lex::lex(&prepared.text)?;
    let mut parser = parse::Parser::new(&prepared.text, &toks, &prepared.holes, limits);
    parser.document()?;
    Ok(parser.finish(color_by(src), prepared.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_sections_and_levels() {
        let d = parse("mindmap\n  root((R))\n    a[A]\n      a1\n    b(B)\n    c)C(\n    d))D((\n    e{{E}}\n    ::icon(fa fa-x)\n    :::x y\n").unwrap();
        let shapes: Vec<_> = d.nodes.iter().map(|n| n.shape).collect();
        assert_eq!(shapes, [Shape::Circle, Shape::Rect, Shape::Default, Shape::Rounded, Shape::Cloud, Shape::Bang, Shape::Hexagon]);
        assert_eq!(d.nodes[0].section, None);
        assert_eq!(d.nodes[2].section, Some(0));
        assert_eq!(d.nodes[3].section, Some(1));
        assert_eq!(d.nodes[6].classes, ["x", "y"]);
        assert_eq!(d.nodes[6].icon.as_ref().unwrap().text, "fa fa-x");
        assert_eq!(d.nodes[1].level, 2);
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("mindmap").is_err());
        assert!(parse("mindmap\n  a\n b").is_err()); // a second root
        assert!(parse("mindmap\n  ::icon(x)\n").is_err()); // a decoration before any node
        assert!(parse("mindmap\n  a[b\n").is_err());
        assert!(parse("MINDMAP\n  a\n").is_err()); // detection is case-sensitive
        assert!(parse("graph TD\n a-->b").is_err());
    }

    #[test]
    fn color_by_depth_from_the_front_matter() {
        let d = parse("---\nconfig:\n  mindmap:\n    colorBy: depth\n---\nmindmap\n a\n  b\n  c\n   d\n").unwrap();
        assert_eq!(d.color_by, "depth");
        assert_eq!(d.nodes[3].section, Some(1));
    }

    #[test]
    fn draws_a_tree() {
        let r = render("mindmap\n  root((R))\n    a\n    b\n      c\n", "default", false).unwrap();
        assert!(r.svg.starts_with("<svg") && r.svg.contains("mindmap-nodes") && r.svg.ends_with("</svg>"));
    }
}
