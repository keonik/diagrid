//! Mermaid `quadrantChart` diagrams: a port of Mermaid 13's quadrant front end
//! (`packages/diagram-quadrant`: the rules of Mermaid 12's jison lexer with their start
//! conditions, the recursive-descent parser and the model builder that does what `quadrantDb`
//! did), tested against Mermaid's own parser on its own corpus (`tests/conformance_quadrant.rs`),
//! and a drawing of the chart as SVG.
//!
//! ```
//! let doc = diagrid::quadrant::parse("quadrantChart\n  title Reach\n  x-axis Low --> High\n  A: [0.3, 0.6]").unwrap();
//! assert_eq!(doc.title.as_deref(), Some("Reach"));
//! assert_eq!(doc.points[0].x, "0.3");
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
//! * A point whose coordinates are not numbers in [0, 1] is left out of the drawing (and noted).

use crate::shared::prep::{self, Opts};

mod draw;
mod lex;
mod model;
mod parse;

pub use crate::chartkit::svg::Rendered;
pub use draw::render;
pub use model::{Axis, Class, Document, Point, Styles, Text};

/// Parse a Mermaid `quadrantChart`, with Mermaid's default limits (50,000 characters, 10,000
/// points).
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, 10_000)
}

/// [`parse`] with another cap on the points (`usize::MAX` for none).
pub fn parse_with(src: &str, max_nodes: usize) -> Result<Document, String> {
    crate::chartkit::check_source(src)?;
    let prepared = prep::prepare(src, Opts::STANDARD)?;
    parse::parse(&prepared, max_nodes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_axes_and_classes() {
        let d = parse("quadrantChart\n  x-axis Low --> High\n  y-axis Bad -->\n  quadrant-1 Win\n  A: [0.3, 0.6] radius: 10, color: #ff0000\n  B:::hot: [1, 0]\n  classDef hot radius: 5\n").unwrap();
        assert_eq!(d.x_axis.unwrap().end.unwrap().text, "High");
        assert_eq!(d.y_axis.unwrap().start.unwrap().text, "Bad \u{27f6}");
        assert_eq!(d.points[0].styles.radius, Some(10.0));
        assert_eq!(d.points[1].class_name.as_deref(), Some("hot"));
        assert_eq!(d.classes.len(), 1);
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("quadrantChart\n A: [2, 0]").is_err());
        assert!(parse("quadrantChart\n A: [0.5 0.5]").is_err());
        assert!(parse("quadrantChart\n \"x").is_err());
        assert!(parse("quadrantChart\n A: [0.5, 0.5] radius: x").is_err());
        assert!(parse("pie\n \"a\": 1").is_err());
    }
}
