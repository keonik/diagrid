//! Mermaid `xychart-beta` diagrams: a port of Mermaid 13's XY chart front end
//! (`packages/diagram-xychart`: the rules of the lexer jison generated for Mermaid 12.2 with
//! their start conditions, the recursive-descent parser and the model builder that does what
//! `xychartDb` did), tested against Mermaid's own parser on its own corpus
//! (`tests/conformance_xychart.rs`), and a drawing of the chart as SVG.
//!
//! ```
//! let doc = diagrid::xychart::parse("xychart-beta\n  title \"Sales\"\n  x-axis [jan, feb, mar]\n  bar [5, 7, 3]\n  line [4, 6, 2]").unwrap();
//! assert_eq!(doc.plots.len(), 2);
//! assert_eq!(doc.plots[0].data[1].y, Some(7.0));
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording. A chart with no plot is rejected, as
//! Mermaid 13 does.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * Labels are drawn as plain text: `<br>` is a line break, markdown marks are not applied.

use crate::shared::prep::{self, Opts};

mod draw;
mod lex;
mod model;
mod parse;

pub use crate::chartkit::svg::Rendered;
pub use draw::render;
pub use model::{Datum, Document, Plot, XAxis, YAxis};

/// Parse a Mermaid XY chart, with Mermaid's default limits (50,000 characters, 10,000 data points).
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, 10_000)
}

/// [`parse`] with another cap on the data points, every plot's together (`usize::MAX` for none).
pub fn parse_with(src: &str, max_nodes: usize) -> Result<Document, String> {
    crate::chartkit::check_source(src)?;
    let prepared = prep::prepare(src, Opts { v12_directives: true, ..Opts::STANDARD })?;
    parse::parse(&prepared, max_nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_and_plots() {
        let d = parse("xychart-beta horizontal\n  title Sales Report\n  x-axis Month [jan, feb]\n  y-axis \"Revenue\" 0 --> 100\n  bar [5, 7]\n  line L [4.5 \"a\", 6]\n").unwrap();
        assert_eq!(d.orientation, Some("horizontal"));
        assert_eq!(d.title.as_deref(), Some("Sales Report"));
        assert_eq!(d.y_axis.max, 100.0);
        assert_eq!(d.plots[1].point_labels.as_ref().unwrap()[0], "a");
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("xychart-beta\n x-axis [a, b]").is_err());
        assert!(parse("xychart-beta\n bar [1, ]").is_err());
        assert!(parse("xychart-beta\n bar [1e3]").is_err());
        assert!(parse("pie\n \"a\": 1").is_err());
    }
}
