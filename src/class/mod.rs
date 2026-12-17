//! Mermaid `classDiagram` / `classDiagram-v2` text to a model, without a browser: a port of
//! Mermaid 13's own class diagram front end (its lexer, which keeps the rules and start
//! conditions of Mermaid 12's jison lexer, its recursive-descent parser, and its model builder,
//! which does what `ClassDB` did), tested against Mermaid's parser on Mermaid's own test corpus
//! (`tests/conformance_class.rs`).
//!
//! ```
//! let doc = eel::class::parse("classDiagram\n  Animal <|-- Duck\n  Animal : +int age\n  Animal : +isMammal() bool").unwrap();
//! assert_eq!(doc.classes.len(), 2);
//! assert_eq!(doc.relations[0].start.r#type, "extension");
//! assert_eq!(doc.classes[0].methods[0].return_type, "bool");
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
//! * The front matter's YAML is validated and its `title` is read; its `config:` and
//!   `%%{init}%%` directives are not applied.
//! * Links and callbacks carry no source `range`.

use crate::shared::prep::{self, Opts};

mod draw;
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, check, render, render_with, scene, scene_with};
pub use model::{Callback, Class, Document, End, Interface, Member, Namespace, Note, Relation, StyleClass};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, relationships,
/// classes and levels of namespaces.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 relationships, 10,000 classes, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid `classDiagram`, with Mermaid's default [`Limits`]. Use [`parse_with`] and
/// [`Limits::NONE`] for larger diagrams.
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
    let toks = lex::lex(&prepared.text)?;
    let mut parser = parse::Parser::new(&prepared.text, &toks, limits);
    parser.document()?;
    if parser.b.class_count() > limits.max_nodes {
        return Err(format!("The diagram has {} classes, over the limit of {}.", parser.b.class_count(), limits.max_nodes));
    }
    if parser.b.relation_count() > limits.max_edges {
        return Err(format!("The diagram has {} relationships, over the limit of {}.", parser.b.relation_count(), limits.max_edges));
    }
    Ok(parser.b.finish(prepared.title))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_and_relations() {
        let d = parse("classDiagram\n  Animal <|-- Duck\n  Animal : +int age\n  Animal : +isMammal() bool$\n  class Fish {\n    -int sizeInFeet\n    -canEat()\n  }\n").unwrap();
        assert_eq!(d.direction, "TB");
        let ids: Vec<_> = d.classes.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, ["Animal", "Duck", "Fish"]);
        assert_eq!(d.classes[0].attributes[0].name, "int age");
        assert_eq!(d.classes[0].methods[0].classifier, "$");
        assert_eq!(d.classes[2].methods[0].visibility, "-");
        assert_eq!(d.relations[0].start.r#type, "extension");
        assert_eq!(d.relations[0].end.r#type, "none");
    }

    #[test]
    fn namespaces_notes_and_styles() {
        let src = "classDiagram\n direction LR\n namespace A {\n  class B\n  note \"hi\"\n }\n classDef hot fill:#f96\n cssClass \"B\" hot\n note for B \"x\"\n";
        let d = parse(src).unwrap();
        assert_eq!(d.direction, "LR");
        assert_eq!(d.namespaces[0].classes, ["B"]);
        assert_eq!(d.classes[0].parent.as_deref(), Some("A"));
        assert_eq!(d.classes[0].classes, ["default", "hot"]);
        assert_eq!(d.notes.len(), 2);
        assert_eq!(d.notes[1].class.as_deref(), Some("B"));
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("classDiagram").is_err());
        assert!(parse("classDiagram\n  A -> B").is_err());
        assert!(parse("classDiagram\n  class A {\n").is_err());
        assert!(parse("classDiagram\n  B:::x").is_err());
        assert!(parse("graph TD\n A-->B").is_err());
    }

    #[test]
    fn lollipop_makes_an_interface() {
        let d = parse("classDiagram\n  Shape ()-- Square\n").unwrap();
        assert_eq!(d.interfaces.len(), 1);
        assert_eq!(d.relations[0].start.id, "interface0");
        assert_eq!(d.classes.len(), 1);
    }
}
