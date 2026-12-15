//! Mermaid `ishikawa-beta` (fishbone) text to a model, without a browser: a port of Mermaid 13's
//! own ishikawa front end (`diagram-ishikawa`: the lexer that keeps the rules of Mermaid 12's
//! jison lexer, the recursive-descent parser, and the model builder), tested against Mermaid's
//! parser on Mermaid's own corpus (`tests/conformance_ishikawa.rs`).
//!
//! ```
//! let d = diagrid::ishikawa::parse("ishikawa-beta\n  Slow site\n    Network\n      DNS\n    Code").unwrap();
//! assert_eq!(d.effect.unwrap().text, "Slow site");
//! assert_eq!(d.causes[0].causes[0].text, "DNS");
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings
//! and source ranges). The error is a message, not Mermaid's wording.
//!
//! [`render`] draws the fishbone with Mermaid's geometry.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * Only the front matter's `title` and the theme and `ishikawa` settings are read.
//! * Text is drawn plain: markdown and inline markup are not styled.

use crate::shared::prep::{self, Opts};

mod draw;
mod label;
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, render};
pub use model::{Cause, Document, Effect};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, causes, and levels
/// of nesting.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 10,000 causes, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid `ishikawa-beta` diagram, with Mermaid's default [`Limits`].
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
    if !crate::shared::prep::detects_v12(src, detect) {
        return Err("No diagram type detected: an ishikawa diagram starts with `ishikawa-beta`".into());
    }
    let toks = lex::lex(&prepared.text);
    let mut parser = parse::Parser::new(&prepared.text, &toks, limits);
    parser.document()?;
    Ok(parser.finish(prepared.title))
}

/// Mermaid's detector, `/^\s*ishikawa(-beta)?\b/i`, on the text its lexer reads
fn detect(text: &str) -> bool {
    let rest = text.trim_start_matches(crate::shared::yaml::is_js_space).as_bytes();
    rest.len() >= 8 && rest[..8].eq_ignore_ascii_case(b"ishikawa") && !rest.get(8).is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_') || (rest.len() >= 13 && rest[..13].eq_ignore_ascii_case(b"ishikawa-beta") && !rest.get(13).is_some_and(|&b| b.is_ascii_alphanumeric() || b == b'_'))
}
