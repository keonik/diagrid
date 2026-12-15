//! Mermaid `usecase-beta` text to a model, without a browser: a port of Mermaid 13's own use case
//! diagram front end (its lexer, which keeps the rules and modes of Mermaid 12's Chevrotain
//! lexer, its recursive-descent parser, and its model builder), tested against Mermaid's parser
//! on Mermaid's own test corpus (`tests/conformance_usecase.rs`).
//!
//! ```
//! let doc = diagrid::usecase::parse("usecase-beta\n  actor User\n  User --> Login").unwrap();
//! assert_eq!(doc.actors.len(), 1);
//! assert_eq!(doc.use_cases[0].id, "Login");
//! assert_eq!(doc.relationships[0].arrow_type, "point");
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording, and names the first problem only.
//!
//! [`render`] draws a diagram as SVG on the layered layout engine.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * The front matter's YAML is validated and its `title` is read; its `config:` and
//!   `%%{init}%%` directives are not applied to the model (the theme is, by the renderer).

use crate::shared::prep::{self, Opts};

mod build;
mod draw;
mod json;
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, render};
pub use model::{Actor, Boundary, ClassDef, Document, JsonRow, JsonTable, Note, Relationship, UseCase};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, relationships and
/// nodes (actors, use cases, boundaries, JSON tables and notes together).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 relationships, 10,000 nodes.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX };
}

/// Parse a Mermaid `usecase-beta` diagram, with Mermaid's default [`Limits`]. Use [`parse_with`]
/// and [`Limits::NONE`] for larger diagrams.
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
    let toks = lex::lex(&prepared.text)?;
    parse::parse_tokens(&prepared.text, &toks, prepared.title, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn actors_use_cases_and_relations() {
        let d = parse("usecase-beta\n  actor User, Admin\n  User --> Login\n  Login ..> : include Auth\n").unwrap();
        assert_eq!(d.actors.len(), 2);
        assert_eq!(d.use_cases.len(), 2);
        assert_eq!(d.relationships[1].r#type, "include");
        assert_eq!(d.relationships[1].label.as_deref(), Some("include"));
    }

    #[test]
    fn boundaries_and_labels() {
        let d = parse("usecase-beta\n  systemBoundary Shop(\"The shop\")\n    Buy(Buy it)\n    actor Clerk\n  end\n  Clerk -- uses --> Buy\n").unwrap();
        assert_eq!(d.boundaries[0].members, ["Buy", "Clerk"]);
        assert_eq!(d.relationships[0].label.as_deref(), Some("uses"));
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("usecase-beta\n  actor A\n  A include B").is_err());
        assert!(parse("usecase-beta\n  systemBoundary S\n    A\n").is_err());
        assert!(parse("graph TD\n A-->B").is_err());
        assert!(parse("usecase-beta\n  actor A\n  actor A(x)\n").is_err());
    }
}
