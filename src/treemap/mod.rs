//! Mermaid `treemap` / `treemap-beta` text to a model, without a browser: a port of Mermaid
//! 13's treemap front end (the token rules of Mermaid 12's Langium grammar in its order, its
//! rows, and the model builder that nests rows by indent), tested against Mermaid's parser on
//! Mermaid's own test corpus (`tests/conformance_treemap.rs`).
//!
//! ```
//! let doc = diagrid::treemap::parse("treemap-beta\n\"A\"\n  \"B\": 10\n  \"C\": 20").unwrap();
//! assert_eq!(doc.roots[0].children.len(), 2);
//! assert_eq!(doc.roots[0].children[1].value, Some(20.0));
//! ```

mod model;
mod draw;
mod format;
mod layout;
mod parse;

pub use draw::{Rendered, render};
pub use format::Format;
pub use model::{Class, Document, Node};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, rows and nesting.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 10,000 sections and leaves, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid treemap with Mermaid's default [`Limits`].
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
    let prepared = crate::mindmap::prep::prepare(src, true)?;
    parse::parse_text(&prepared.text, prepared.title, &parse::Limits { max_nodes: limits.max_nodes, max_depth: limits.max_depth })
}
