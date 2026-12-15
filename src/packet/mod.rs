//! Mermaid `packet` / `packet-beta` text to a model, without a browser: a port of Mermaid 13's
//! packet front end (the token rules of its lexer, its grammar, the checks it makes on each field's
//! bits and its split of fields into rows), tested against Mermaid's parser on Mermaid's own test
//! corpus (`tests/conformance_packet.rs`).
//!
//! ```
//! let doc = diagrid::packet::parse("packet-beta\n0-15: \"Source Port\"\n16-31: \"Destination Port\"").unwrap();
//! assert_eq!(doc.fields.len(), 2);
//! assert_eq!(doc.rows[0][1].start, 16.0);
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording. The `packet.bitsPerRow` of the front
//! matter's `config` and of `%%{init}%%` directives splits the rows, as in Mermaid.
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
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, render};
pub use model::{Document, Field, MAX_ROWS, Piece};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, and fields.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters and 10,000 fields.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX };
}

/// Parse a Mermaid `packet` diagram, with Mermaid's default [`Limits`].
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
    // Mermaid's detector: `/^\s*packet(-beta)?/`, case-sensitive, on the text after the front
    // matter, directives and comments are gone
    if !crate::sankey::directive::detect_plain(src, "packet") {
        return Err("not a packet diagram".into());
    }
    parse::parse_text(src, &prepared.text, prepared.title, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fields_and_rows() {
        let d = parse("packet-beta\ntitle TCP\n0-15: \"Source\"\n16: \"A\"\n+15: \"B\"\n32-70: \"Long\"").unwrap();
        assert_eq!(d.fields.len(), 4);
        assert_eq!(d.rows.len(), 3);
        assert_eq!(d.rows[2].iter().map(|p| (p.start, p.end)).collect::<Vec<_>>(), [(64.0, 70.0)]);
        assert_eq!(d.title.as_deref(), Some("TCP"));
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("packet-beta\n0-15: \"a\"\n20: \"b\"").is_err());
        assert!(parse("packet-beta\n5-2: \"a\"").is_err());
        assert!(parse("packet-beta\n+0: \"a\"").is_err());
        assert!(parse("packet-beta\n0: a").is_err());
        assert!(parse("graph TD\n a-->b").is_err());
    }
}
