//! Mermaid `pie` charts: a port of Mermaid 13's pie front end (`packages/diagram-pie`: its
//! lexer, whose rules are those of Mermaid 12's Langium grammar, its parser and its model
//! builder), tested against Mermaid's own parser on its own corpus (`tests/conformance_pie.rs`),
//! and a drawing of the chart as SVG.
//!
//! ```
//! let doc = diagrid::pie::parse("pie showData title Pets\n  \"Dogs\" : 386\n  \"Cats\" : 85.5").unwrap();
//! assert!(doc.show_data);
//! assert_eq!(doc.sections[1].value, 85.5);
//! assert_eq!(doc.title.as_deref(), Some("Pets"));
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * A repeated label keeps its first value, as in Mermaid; its warning is not reported.
//! * `htmlLabels` and markdown in labels: labels are drawn as plain text.

use crate::shared::prep::{self, Opts};

mod draw;
mod model;
mod parse;

pub use draw::render;
pub use model::{Document, Section};
pub use crate::chartkit::svg::Rendered;

/// Parse a Mermaid `pie` chart, with Mermaid's default limits (50,000 characters, 10,000
/// sections).
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, 10_000)
}

/// [`parse`] with another cap on the sections (`usize::MAX` for none).
pub fn parse_with(src: &str, max_nodes: usize) -> Result<Document, String> {
    crate::chartkit::check_source(src)?;
    let prepared = prep::prepare(src, Opts::STANDARD.placeholders(false))?;
    parse::parse(&prepared, max_nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sections_and_text() {
        let d = parse("pie\n  title  A   b\n  accTitle: t\n  \"a\" : 1\n  'b' : 2.5\n  \"a\" : 9\n").unwrap();
        assert_eq!(d.title.as_deref(), Some("A b"));
        assert_eq!(d.acc_title, "t");
        assert_eq!(d.sections.len(), 2);
        assert_eq!(d.sections[0].value, 1.0);
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("pie\n\"a\" : -1").is_err());
        assert!(parse("pie\n\"a\" : 01").is_err());
        assert!(parse("pie\n\"a\" : 1 \"b\" : 2").is_err());
        assert!(parse("pieChart\n\"a\" : 1").is_err());
        assert!(parse("graph TD\nA-->B").is_err());
        assert!(parse("pie\n\"a\" 1").is_err());
    }

    #[test]
    fn the_same_line_is_enough() {
        assert_eq!(parse("pie \"a\" : 1").unwrap().sections.len(), 1);
        assert!(parse("pie showData \"a\" : 1").unwrap().show_data);
    }

    #[test]
    fn draws() {
        let r = render("pie title T\n \"a\" : 1\n \"b\" : 2", "default", false).unwrap();
        assert!(r.svg.starts_with("<svg") && r.svg.ends_with("</svg>"));
    }
}
