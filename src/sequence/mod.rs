//! Mermaid `sequenceDiagram` text to a model, without a browser: a port of Mermaid 13's own
//! sequence diagram front end (its lexer, which keeps the rules and start conditions of
//! Mermaid 12's jison lexer, its recursive-descent parser and its model builder, which does what
//! `SequenceDB` did), tested against Mermaid's parser on Mermaid's own test corpus
//! (`tests/conformance_sequence.rs`).
//!
//! ```
//! let doc = diagrid::sequence::parse("sequenceDiagram\n  Alice->>+Bob: Hello\n  Bob-->>-Alice: Hi").unwrap();
//! assert_eq!(doc.participants.len(), 2);
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and warnings;
//! `createdBy` / `destroyedBy` are the ordinals of the messages). The error is a message, not
//! Mermaid's wording. [`render`] draws a diagram as SVG.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * The front matter's YAML is validated and its `title` is read; its `config:` and
//!   `%%{init}%%` directives are not applied except for `theme` and `themeVariables`.

mod draw;
mod layout;
mod lex;
mod model;
mod parse;
mod prep;
mod text;
mod yaml;

pub use draw::{Rendered, render};
pub use model::{Document, Message, Note, Participant, SeqBox, Section, Statement};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, messages,
/// participants and levels of nested blocks.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 messages, 10,000 participants, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid `sequenceDiagram`, with Mermaid's default [`Limits`]. Use [`parse_with`] and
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
    let prepared = prep::prepare(src)?;
    // Mermaid's detector: after blanks and `%%` lines the text starts with `sequenceDiagram`
    let mut at = 0;
    loop {
        at = prep::spaces(&prepared.text, at);
        if prepared.text[at..].starts_with("%%") {
            at = prepared.text[at..].find('\n').map_or(prepared.text.len(), |p| at + p);
        } else {
            break;
        }
    }
    if !prepared.text[at..].starts_with("sequenceDiagram") {
        return Err("No diagram type detected: a sequence diagram starts with `sequenceDiagram`.".into());
    }
    let toks = lex::lex(&prepared.text);
    parse::parse_tokens(&prepared.text, &toks, limits, prepared.title)
}
