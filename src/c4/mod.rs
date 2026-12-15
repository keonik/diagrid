//! Mermaid C4 diagrams (`C4Context`, `C4Container`, `C4Component`, `C4Dynamic` and
//! `C4Deployment`) to a model, without a browser: a port of Mermaid 13's own C4 front end (its
//! lexer, which keeps the rules and start conditions of Mermaid 12's jison lexer, its
//! recursive-descent parser, and its model builder, which does what `c4Db` did), tested against
//! Mermaid's parser on Mermaid's own test corpus (`tests/conformance_c4.rs`).
//!
//! ```
//! let doc = diagrid::c4::parse("C4Context\n  Person(a, \"A\")\n  System(b, \"B\")\n  Rel(a, b, \"uses\")").unwrap();
//! assert_eq!(doc.elements.len(), 2);
//! assert_eq!(doc.relations[0].f.label, "uses");
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings
//! and source ranges). The error is a message, not Mermaid's wording.

use crate::shared::prep::{self, Opts};

pub(crate) mod draw;
pub(crate) mod layout;
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, render};
pub use model::{Boundary, Document, Element, Extra, Fields, Relation};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, relationships,
/// elements with boundaries, and levels of boundaries.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 relationships, 10,000 elements, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid C4 diagram, with Mermaid's default [`Limits`].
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
    let toks = lex::lex(&prepared.text);
    let mut parser = parse::Parser::new(&prepared.text, toks, limits);
    parser.document()?;
    let p = parser;
    let b = p.b;
    Ok(Document {
        c4_type: p.c4_type.to_string(),
        elements: b.elements,
        boundaries: b.boundaries,
        relations: b.relations,
        shape_in_row: b.shape_in_row,
        boundary_in_row: b.boundary_in_row,
        direction: b.top_direction,
        title: p.title.or(prepared.title),
        acc_title: p.acc_title,
        acc_descr: p.acc_descr,
    })
}
