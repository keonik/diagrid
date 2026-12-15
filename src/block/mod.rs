//! Mermaid `block-beta` / `block` text to a model, without a browser: a port of Mermaid 13's block
//! front end (the start conditions and rules of its lexer, its grammar and its model builder),
//! tested against Mermaid's parser on Mermaid's own test corpus (`tests/conformance_block.rs`).
//!
//! ```
//! let doc = diagrid::block::parse("block-beta\n  columns 2\n  a[\"A\"] b\n  a --> b").unwrap();
//! assert_eq!(doc.blocks.len(), 2);
//! assert_eq!(doc.edges[0].arrow_type_end, "arrow_point");
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording.
//!
//! [`render`] draws the diagram as SVG.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * Labels are plain text: a markdown label is drawn as its text, not rendered as markdown.

use crate::shared::prep::{self, Opts};

mod draw;
mod layout;
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, render};
pub use model::{Block, BlockType, ClassDef, Document, Edge};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, blocks, edges.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 edges, 10,000 blocks.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX };
}

/// Parse a Mermaid `block` diagram, with Mermaid's default [`Limits`].
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, &Limits::MERMAID)
}

/// [`parse`] with other limits.
pub fn parse_with(src: &str, limits: &Limits) -> Result<Document, String> {
    if src.len() > limits.max_source_length {
        let n = src.encode_utf16().count();
        if n > limits.max_source_length {
            return Err(format!("The diagram text is {n} characters long, over the limit of {}.", limits.max_source_length));
        }
    }
    let prepared = prep::prepare(src, Opts::STANDARD.placeholders(false))?;
    // Mermaid's detector: `/^\s*block(-beta)?/`, case-sensitive
    if !crate::sankey::directive::detect_plain(src, "block") {
        return Err("not a block diagram".into());
    }
    parse::parse_text(&prepared.text, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_edges_composites() {
        let d = parse("block-beta\n columns 3\n a b c\n block:g:2\n  d e\n end\n a --> d\n space\n").unwrap();
        assert_eq!(d.columns, 3.0);
        assert_eq!(d.blocks.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["a", "b", "c", "g", "id-1"]);
        assert_eq!(d.blocks[3].children.len(), 2);
        assert_eq!(d.blocks[3].span, 2.0);
        assert_eq!(d.edges.len(), 1);
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("block-beta").is_err());
        assert!(parse("block-beta\n block\n a").is_err());
        assert!(parse("block-beta\n end").is_err());
        assert!(parse("block-beta\n a[\"x").is_err());
        assert!(parse("graph TD\n a-->b").is_err());
    }
}
