//! Mermaid `requirementDiagram` text to a model, without a browser: a port of Mermaid 13's own
//! requirement diagram front end (its lexer, which keeps the rules and start conditions of
//! Mermaid 12's jison lexer, its recursive-descent parser, and its model builder, which does what
//! `RequirementDB` did), tested against Mermaid's parser on Mermaid's own test corpus
//! (`tests/conformance_requirement.rs`).
//!
//! ```
//! let doc = diagrid::requirement::parse("requirementDiagram\n  requirement r {\n    id: 1\n    text: hi\n    risk: high\n    verifymethod: test\n  }\n  element e {\n    type: sim\n  }\n  e - satisfies -> r\n").unwrap();
//! assert_eq!(doc.requirements[0].risk, "High");
//! assert_eq!(doc.relations[0].kind, "satisfies");
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings
//! and source ranges). The error is a message, not Mermaid's wording.
//!
//! [`render`] draws a diagram as SVG on the layered layout engine.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * The front matter's `config:` and `%%{init}%%` directives are read for the theme only.

use crate::shared::prep::{self, Opts};

mod draw;
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, render};
pub use model::{Class, Document, Element, Relation, Requirement, StyleCopies};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, relations, and
/// requirements plus elements.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 relations, 10,000 boxes.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX };
}

/// Parse a Mermaid `requirementDiagram`, with Mermaid's default [`Limits`]. Use [`parse_with`]
/// and [`Limits::NONE`] for larger diagrams.
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, &Limits::MERMAID)
}

/// [`parse`] with other limits.
pub fn parse_with(src: &str, limits: &Limits) -> Result<Document, String> {
    // the text's length in UTF-16 units: no more than its length in bytes
    if src.len() > limits.max_source_length {
        let n = src.encode_utf16().count();
        if n > limits.max_source_length {
            return Err(format!("The diagram text is {n} characters long, over the limit of {}.", limits.max_source_length));
        }
    }
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    // Mermaid's detector: case-sensitive, no word boundary, on the text the lexer reads
    if !prepared.text.starts_with("requirement") {
        return Err("No diagram type detected: a requirement diagram starts with `requirementDiagram`.".into());
    }
    let toks = lex::lex(&prepared.text);
    let mut parser = parse::Parser::new(&prepared.text, &toks, limits.max_nodes, limits.max_edges);
    parser.document()?;
    Ok(parser.b.finish(prepared.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_and_relations() {
        let d = parse("requirementDiagram\n  requirement r {\n    id: 1\n    text: hi\n    risk: high\n    verifymethod: test\n  }\n  element e {\n    type: sim\n  }\n  e - satisfies -> r\n  r <- traces - e\n").unwrap();
        assert_eq!(d.direction, "TB");
        assert_eq!(d.requirements[0].kind, "Requirement");
        assert_eq!(d.requirements[0].verify_method, "Test");
        assert_eq!(d.elements[0].slot, 1);
        assert_eq!(d.relations[1].src, "e");
        assert_eq!(d.relations[1].to, Some("requirement"));
    }

    #[test]
    fn styles_and_classes() {
        let d = parse("requirementDiagram\n  element e {\n  }\n  classDef hot fill:#f96,color:#fff\n  class e hot\n  e:::hot\n").unwrap();
        assert_eq!(d.elements[0].classes, ["default", "hot", "hot"]);
        assert_eq!(d.classes[0].text_styles, ["fill:#f96", "color:#fff"].map(|s| s.replace("fill", "bgFill")).iter().filter(|s| s.contains("color")).cloned().collect::<Vec<_>>());
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("requirementDiagram\n  requirement r {\n").is_err());
        assert!(parse("graph TD\n a-->b").is_err());
        assert!(parse("requirementDiagram\n  a -> b\n").is_err());
        assert!(parse("requirementDiagram\n  requirement r {\n    id: a, b\n  }\n").is_err());
    }
}
