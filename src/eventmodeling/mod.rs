//! Mermaid `eventmodeling` text to a model, without a browser: a port of Mermaid 13's own event
//! modeling front end (its Chevrotain-style lexer and Langium grammar, `event-modeling.langium`),
//! tested against Mermaid's parser on Mermaid's own test corpus
//! (`tests/conformance_eventmodeling.rs`).
//!
//! ```
//! let doc = diagrid::eventmodeling::parse("eventmodeling\n tf 01 ui Cart\n tf 02 cmd AddItem ->> 01").unwrap();
//! assert_eq!(doc.frames.len(), 2);
//! assert_eq!(doc.frames[1].sources, ["01"]);
//! ```
//!
//! [`render`] draws a diagram as SVG with the layout Mermaid 13 uses (lanes, staggered boxes,
//! detoured relations).
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings
//! and source ranges). The error is a message, not Mermaid's wording; Mermaid's warnings (a
//! `->>` source that names no frame, a `[[ref]]` with no `data` block, ...) are not reported.

use crate::shared::prep::{self, Comments, Opts};

mod draw;
mod layout;
mod lex;
mod model;
mod parse;
mod structure;

pub use draw::{Rendered, render};
pub use model::{Data, DataBlock, Document, Entity, Frame, Gwt, GwtStep, Note};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, frames and relations.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 relations, 10,000 frames.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX };
}

/// Parse an `eventmodeling` diagram, with Mermaid's default [`Limits`].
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
    let prepared = prep::prepare(src, Opts { comments: Comments::Keep, placeholders: false, v12_directives: false })?;
    // Mermaid picks the diagram type from the text after the front matter, directives, blank
    // lines and `%%` comment lines: it must start with `eventmodeling`
    if !crate::shared::prep::detect_start(&prepared.text).starts_with("eventmodeling") {
        return Err("No diagram type detected: an event model starts with `eventmodeling`.".into());
    }
    let toks = lex::lex(&prepared.text)?;
    let mut p = parse::Parser::new(&prepared.text, &toks, limits);
    p.document()?;
    Ok(p.finish(prepared.title))
}
