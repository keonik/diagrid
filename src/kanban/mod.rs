//! Mermaid `kanban` text to a model, without a browser: a port of Mermaid 13's own kanban front
//! end (`diagram-kanban`: the lexer of `kanban.jison` as the shared indentation-tree lexer
//! ports it, the tree parser's rules, and the model `kanbanDb` built), tested against Mermaid's
//! parser on Mermaid's own test corpus (`tests/conformance_kanban.rs`).
//!
//! ```
//! let doc = diagrid::kanban::parse("kanban\n  todo[Todo]\n    t1[Write docs]@{ ticket: T-1, priority: 'High' }\n").unwrap();
//! assert_eq!(doc.columns[0].cards, [1]);
//! assert_eq!(doc.items[1].ticket.as_deref(), Some("T-1"));
//! ```

//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; the same texts are rejected.
//! * A `%%{…}%%` directive written *inside* a markdown string (`["%%{wrap}%%`text`"]`) makes Mermaid 13
//!   forget the string was markdown (its tokens are split at the removed span); here the directive is
//!   gone before lexing and the label stays markdown. Found by fuzzing; no corpus case has it.
//! * The source text of a non-string `priority` is rebuilt from the YAML text, not read from a syntax tree.

mod draw;
mod lex;
mod parse;

pub use draw::render;
pub use crate::boardkit::draw::Rendered;

pub use parse::{Column, Document, Item};

use crate::shared::prep::{self, Opts};

/// Mermaid's default limits: 50,000 characters of text and 10,000 items.
const MAX_SOURCE: usize = 50_000;
const MAX_NODES: usize = 10_000;

/// Parse a Mermaid kanban board: the same accept/reject decision and the same model as Mermaid's
/// `prepare()`. The error is a message, not Mermaid's wording.
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, MAX_SOURCE, MAX_NODES)
}

/// [`parse`] with other limits (`usize::MAX` for none).
pub fn parse_with(src: &str, max_source: usize, max_nodes: usize) -> Result<Document, String> {
    if src.len() > max_source {
        let n = src.encode_utf16().count();
        if n > max_source {
            return Err(format!("The diagram text is {n} characters long, over the limit of {max_source}."));
        }
    }
    // Mermaid detects case-sensitively, with no word boundary: `^\s*kanban`
    if !prep::detects(src, "kanban")? {
        return Err("No diagram type detected: a kanban board starts with `kanban`.".into());
    }
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    parse::parse_prepared(&prepared.text, max_nodes)
}
