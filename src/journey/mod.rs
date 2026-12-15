//! Mermaid `journey` (user journey) text to a model, without a browser: a port of Mermaid 13's
//! own journey front end (`diagram-journey`: the lexer of `journey.jison` and the model `journeyDb`
//! built), tested against Mermaid's parser on Mermaid's own test corpus
//! (`tests/conformance_journey.rs`).
//!
//! ```
//! let doc = diagrid::journey::parse("journey\n  title My day\n  section Work\n    Make tea: 5: Me, Cat\n").unwrap();
//! assert_eq!(doc.tasks[0].people, ["Me", "Cat"]);
//! assert_eq!(doc.actors, ["Cat", "Me"]);
//! ```

mod draw;
mod parse;

pub use draw::render;
pub use crate::boardkit::draw::Rendered;

pub use parse::{Document, Section, Task};

use crate::shared::prep::{self, Opts};

/// Mermaid's default limits: 50,000 characters of text and 10,000 sections and tasks.
const MAX_SOURCE: usize = 50_000;
const MAX_NODES: usize = 10_000;

/// Parse a Mermaid user journey: the same accept/reject decision and the same model as Mermaid's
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
    // Mermaid detects case-sensitively, with no word boundary: `^\s*journey`
    if !prep::detects(src, "journey")? {
        return Err("No diagram type detected: a journey starts with `journey`.".into());
    }
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    parse::parse_prepared(&prepared.text, prepared.title, max_nodes)
}
