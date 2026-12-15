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
//! * The front matter's YAML is validated and its `title` is read. Its `config:` and the
//!   `%%{init}%%` directives are applied to the drawing (`theme`, `themeVariables`, `wrap`,
//!   `fontSize`, `markdownAlwaysOn` and the lengths and switches of the `sequence` section), not
//!   to the parse.
//! * Two quirks of Mermaid 13's parser are not copied. A `links`, `link` or `properties` line reads
//!   its text from the source as written, so a `%%{…}%%` directive or an HTML attribute quote
//!   inside such a line stays in the JSON Mermaid reads (diagrid reads the text v12 saw, without
//!   them); and the `title` rules take a lone CR for a CRLF. The differential fuzzer leaves
//!   mutants with either alone.
//!
//! ## What is drawn
//!
//! Everything Mermaid draws, in its geometry (Mermaid 13's own layout, ported): participants as
//! boxes, actors, boundaries, controls, entities, databases, collections and queues; lifelines;
//! messages with all 26 arrow kinds, self messages, central connections and activation bars;
//! `autonumber`; notes; `loop`, `alt`, `opt`, `par`, `par_over`, `critical` and `break` frames;
//! `rect` and `box` groups; `create` and `destroy`; the title and the accessible title and
//! description. Mermaid's `default` and `dark` themes use its redux look (14 px text, a symbol
//! band, tinted participants), `base`, `forest`, `neutral`, `classic` and `classic-dark` its
//! classic one (16 px text, plain boxes); every colour comes from the [`crate::look::Look`].
//!
//! Not drawn: bold, italic, underlined and struck text, subscripts and links inside a label (the
//! text is shown plain and measured at its regular width), the popup menus of `links` and
//! `properties`, and font families other than the bundled one (labels are measured with Arimo).

use crate::shared::prep::{self, Opts};

mod draw;
mod layout;
mod lex;
mod model;
mod parse;
mod text;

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
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    // Mermaid's detector: after blanks and `%%` lines the text starts with `sequenceDiagram`
    let mut at = 0;
    loop {
        at = crate::shared::prep::spaces(&prepared.text, at);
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn participants_messages_and_activations() {
        let d = parse("sequenceDiagram\n  participant A as Alice\n  actor B\n  A->>+B: hi\n  B-->>-A: back\n").unwrap();
        assert_eq!(d.participants.len(), 2);
        assert_eq!(d.participants[0].label, "Alice");
        assert_eq!(d.participants[1].kind, "actor");
        let Statement::Message(m) = &d.statements[0] else { panic!() };
        assert_eq!((m.arrow, m.activation), ("solid", Some("activate")));
        let Statement::Message(m) = &d.statements[1] else { panic!() };
        assert_eq!((m.arrow, m.activation), ("dotted", Some("deactivate")));
    }

    #[test]
    fn blocks_nest_and_sections_divide() {
        let d = parse("sequenceDiagram\n loop L\n  alt a\n   A->>B: x\n  else b\n   B->>A: y\n  end\n end\n").unwrap();
        let Statement::Fragment { fragment, sections } = &d.statements[0] else { panic!() };
        assert_eq!(*fragment, "loop");
        let Statement::Fragment { sections, .. } = &sections[0].statements[0] else { panic!() };
        assert_eq!(sections.len(), 2);
        assert_eq!(sections[1].label, "b");
    }

    #[test]
    fn create_and_destroy_name_their_messages() {
        let d = parse("sequenceDiagram\n A->>B: x\n create participant C\n B->>C: new\n destroy C\n C->>B: bye\n").unwrap();
        assert_eq!(d.participants[2].created_by, Some(1));
        assert_eq!(d.participants[2].destroyed_by, Some(2));
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("sequenceDiagram").is_ok());
        assert!(parse("graph TD\n A-->B").is_err());
        assert!(parse("sequenceDiagram\n A->>B").is_err());
        assert!(parse("sequenceDiagram\n loop x\n A->>B: y\n").is_err());
        assert!(parse("sequenceDiagram\n end").is_err());
        assert!(parse("sequenceDiagram\n deactivate A").is_err());
        assert!(parse("sequenceDiagram\n create participant A\n A->>B: x\n create participant A\n").is_err());
        assert!(parse("SEQUENCEDIAGRAM\n A->>B: x").is_err());
    }

    #[test]
    fn menus_merge_into_participants() {
        let d = parse("sequenceDiagram\n participant A\n links A: {\"a\": \"b\"}\n link A: x @ y\n properties A: {\"k\": 1}\n").unwrap();
        let p = &d.participants[0];
        assert_eq!(p.links.as_ref().unwrap().len(), 2);
        assert_eq!(p.properties.as_ref().unwrap()["k"], 1);
    }
}
