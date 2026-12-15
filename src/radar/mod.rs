//! Mermaid `radar-beta` charts: a port of Mermaid 13's radar front end (`packages/diagram-radar`:
//! the token rules of Mermaid 12's Chevrotain lexer, the recursive-descent parser and the
//! normalisation of curves against axes), tested against Mermaid's own parser on its own corpus
//! (`tests/conformance_radar.rs`), and a drawing of the chart as SVG.
//!
//! ```
//! let doc = diagrid::radar::parse("radar-beta\n  axis a, b, c\n  curve x{1, 2, 3}").unwrap();
//! assert_eq!(doc.axes.len(), 3);
//! assert_eq!(doc.curves[0].entries[2].value, 3.0);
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
//! * Labels are drawn as plain text: `<br>` is a line break, markdown marks are not applied.
//! * A curve with a value count that is not the axis count is not drawn (as in Mermaid), and
//!   the drawing says so in its notes.

use crate::shared::prep::{self, Opts};

mod draw;
mod model;
mod parse;

pub use crate::chartkit::svg::Rendered;
pub use draw::render;
pub use model::{Axis, Curve, Document, Entry, Options};

/// Parse a Mermaid `radar-beta` chart, with Mermaid's default limits (50,000 characters, 10,000
/// axes and curves).
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, 10_000)
}

/// [`parse`] with another cap on axes and curves (`usize::MAX` for none).
pub fn parse_with(src: &str, max_nodes: usize) -> Result<Document, String> {
    crate::chartkit::check_source(src)?;
    let prepared = prep::prepare(src, Opts::STANDARD.placeholders(false))?;
    parse::parse(&prepared, max_nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn axes_curves_and_options() {
        let d = parse("radar-beta\n  title Skills\n  axis a[\"A\"], b\n  curve x{1, 2}\n  curve y{b: 3, a: 4}\n  ticks 3 max 10 graticule polygon\n").unwrap();
        assert_eq!(d.axes[0].label, "A");
        assert_eq!(d.curves[1].entries[0].value, 4.0);
        assert_eq!(d.options.ticks, 3.0);
        assert_eq!(d.options.graticule, "polygon");
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("radar-beta\n curve y{b: 3}").is_err());
        assert!(parse("radar-beta\n axis a\n curve y{b: 3}").is_err());
        assert!(parse("radar-beta\n axis maxi, max").is_err());
        assert!(parse("pie\n \"a\": 1").is_err());
    }
}
