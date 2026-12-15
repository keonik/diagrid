//! Mermaid `timeline`  text to a model, without a browser: a port of Mermaid 13's
//! own timeline front end (`diagram-timeline`: the lexer of `timeline.jison` and the model `timelineDb`
//! built), tested against Mermaid's parser on Mermaid's own test corpus
//! (`tests/conformance_timeline.rs`).
//!
//! ```
//! let doc = diagrid::timeline::parse("timeline\n  title Social media\n  2002 : LinkedIn\n  2004 : Facebook : Google\n").unwrap();
//! assert_eq!(doc.periods[1].events.len(), 2);
//! assert_eq!(doc.title.as_deref(), Some("Social media"));
//! ```

mod draw;
mod parse;

pub use draw::render;
pub use crate::boardkit::draw::Rendered;

pub use parse::{Document, Event, Period, Section};

use crate::shared::prep::{self, Opts};

/// Mermaid's default limits: 50,000 characters of text and 10,000 sections, periods and events.
const MAX_SOURCE: usize = 50_000;
const MAX_NODES: usize = 10_000;

/// Parse a Mermaid timeline: the same accept/reject decision and the same model as Mermaid's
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
    // Mermaid detects case-sensitively, with no word boundary: `^\s*timeline`
    if !prep::detects(src, "timeline")? {
        return Err("No diagram type detected: a timeline starts with `timeline`.".into());
    }
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    parse::parse_prepared(&prepared.text, prepared.title, max_nodes)
}
