//! Mermaid `architecture-beta` text to a model and an SVG, without a browser: a port of Mermaid
//! 13's own architecture front end (`packages/diagram-architecture`: its lexer, which keeps the
//! rules of the Chevrotain lexer Langium built for Mermaid 12, its recursive-descent parser and
//! the model builder that does what `ArchitectureDB` did), tested against Mermaid's parser on
//! Mermaid's own corpus (`tests/conformance_architecture.rs`).
//!
//! ```
//! let doc = diagrid::architecture::parse("architecture-beta\n  group api(cloud)[API]\n  service db(database)[Database] in api\n  service s(server)[Server] in api\n  db:L -- R:s").unwrap();
//! assert_eq!(doc.services.len(), 2);
//! assert_eq!(doc.edges[0].lhs_dir, 'L');
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording.

use crate::shared::prep::{self, Opts};

mod compass;
mod draw;
mod entities;
mod grid;
mod icons;
mod lex;
mod model;
mod parse;
mod route;

pub use draw::{Rendered, render};
pub use model::{Alignment, Document, Edge, Group, Junction, Service};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, edges, groups plus
/// services plus junctions, and levels of nesting.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 edges, 10,000 nodes, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse an `architecture-beta` (or `architecture`) diagram, with Mermaid's default [`Limits`].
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
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    // Mermaid's detector refuses a body that starts with `---` before it looks for a type
    if prepared.text.starts_with("---") {
        return Err("Diagrams beginning with --- are not valid.".into());
    }
    let toks = lex::lex(&prepared.text)?;
    let mut parser = parse::Parser::new(&prepared.text, &toks, limits);
    parser.document()?;
    parser.finish(prepared.title)
}
