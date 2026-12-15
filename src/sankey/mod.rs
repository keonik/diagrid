//! Mermaid `sankey` / `sankey-beta` text to a model, without a browser: a port of Mermaid 13's
//! sankey front end (the rules of its jison lexer, its grammar, and the checks Mermaid 13 adds),
//! tested against Mermaid's parser on Mermaid's own test corpus (`tests/conformance_sankey.rs`).
//!
//! ```
//! let doc = diagrid::sankey::parse("sankey-beta\nCoal,Electricity,12.5\nElectricity,Homes,10").unwrap();
//! assert_eq!(doc.nodes.len(), 3);
//! assert_eq!(doc.links[0].value, 12.5);
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings and
//! source ranges). The error is a message, not Mermaid's wording.
//!
//! [`render`] draws the diagram as SVG: a native port of d3-sankey 0.12.3's layout (node depths,
//! the four alignments, six relaxation passes) and Mermaid's drawing of it.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * The front matter's YAML is validated and its `title` read; `config.sankey` and `%%{init}%%`
//!   directives are applied to the options the layout reads (`width`, `height`, `nodeAlignment`,
//!   `linkColor`, `showValues`, `prefix`, `suffix`, `nodeWidth`, `nodePadding`, `labelStyle`,
//!   `nodeColors`) and to the theme.
//! * Labels are plain text: a quoted markdown name is drawn as its text between the backticks,
//!   not rendered as markdown.

use crate::shared::prep::{self, Opts};

mod draw;
mod layout;
pub(crate) mod model;
pub(crate) mod util;
mod parse;
pub(crate) mod directive;
pub(crate) mod json;

pub use draw::{Rendered, layout_boxes, render};
pub use model::{Document, Link, Node};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, links and nodes.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 links, 10,000 nodes.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX };
}

/// Parse a Mermaid `sankey` diagram, with Mermaid's default [`Limits`].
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
    // Mermaid's detector: `/^\s*sankey/`, case-sensitive, on the text after the front matter,
    // directives and comments are gone
    if !directive::detect_plain(src, "sankey") {
        return Err("not a sankey diagram".into());
    }
    parse::parse_text(&prepared.text, prepared.title, limits)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_and_names() {
        let d = parse("sankey\n\"Gas, imported\",Electricity,88.1\n\"Gas, imported\",\"The \"\"heat\"\" network\",54.2\nElectricity,Losses,0").unwrap();
        let ids: Vec<_> = d.nodes.iter().map(|n| n.id.as_str()).collect();
        assert_eq!(ids, ["Gas, imported", "Electricity", "The \"heat\" network", "Losses"]);
        assert_eq!(d.links.len(), 3);
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("sankey").is_err());
        assert!(parse("sankey\na,b").is_err());
        assert!(parse("sankey\na,b,1\nb,a,1").is_err());
        assert!(parse("sankey\na,a,1").is_err());
        assert!(parse("sankey\na,\u{e9},1").is_err());
        assert!(parse("graph TD\n A-->B").is_err());
    }

    #[test]
    fn bad_values_count_as_zero() {
        let d = parse("sankey\na,b,x\nb,c,-4\nc,d,1e999").unwrap();
        assert!(d.links[0].value.is_nan());
        assert_eq!(d.links.iter().map(|l| l.flow).collect::<Vec<_>>(), [0.0, 0.0, 0.0]);
    }
}
