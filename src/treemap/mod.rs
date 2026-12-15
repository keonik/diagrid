//! Mermaid `treemap` / `treemap-beta` text to a model, without a browser: a port of Mermaid
//! 13's treemap front end (the token rules of Mermaid 12's Langium grammar in its order, its
//! rows, and the model builder that nests rows by indent), tested against Mermaid's parser on
//! Mermaid's own test corpus (`tests/conformance_treemap.rs`).
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording, and it names the first problem
//! where Mermaid reports every one it can recover from.
//!
//! [`render`] draws the treemap as SVG on d3-hierarchy's squarified layout, as Mermaid does
//! (boxes equal Mermaid's on its whole corpus, `scripts/treemap_geometry.py`), with
//! `treemap.valueFormat` done by [`Format`], a d3-format port.
//!
//! ## What differs from Mermaid
//!
//! * Labels are plain text: tags (`<b>`, `<br>`, ...) and markdown marks are read but not drawn
//!   bold or italic; fonts are measured with Arimo (bold from Arial Bold's advances).
//! * The front matter's `config` and `%%{init}%%` set `treemap.{nodeWidth, nodeHeight, padding,
//!   diagramPadding, showValues, valueFormat}`, `markdownAlwaysOn` and the title's font size
//!   (`themeVariables.treemap.titleFontSize`); other keys are ignored.
//! * A `classDef` draws `fill`, `stroke`, `stroke-width`, `stroke-dasharray`, opacities, `rx`/`ry`,
//!   `color`, `font-weight`, `font-style` and `font-size`; other properties are listed in
//!   [`Rendered::notes`].
//! * A leaf with an empty name draws its value, not Mermaid's value-as-label.
//! * Colours come from the theme (`Look`): an accent per section in the order of first
//!   appearance, tinted for sections and leaves, so every theme reads.
//!
//! ```
//! let doc = diagrid::treemap::parse("treemap-beta\n\"A\"\n  \"B\": 10\n  \"C\": 20").unwrap();
//! assert_eq!(doc.roots[0].children.len(), 2);
//! assert_eq!(doc.roots[0].children[1].value, Some(20.0));
//! ```

mod model;
mod draw;
mod format;
mod layout;
mod parse;

pub use draw::{Rendered, render};
pub use format::Format;
pub use model::{Class, Document, Node};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, rows and nesting.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 10,000 sections and leaves, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000, max_depth: 100 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid treemap with Mermaid's default [`Limits`].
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
    let prepared = crate::mindmap::prep::prepare(src, true)?;
    // `classDef` styles keep the quotes of tags as written: read them from a second preparation
    // in which the quotes are marked (same length) so the rewrite leaves them alone
    let orig = (prepared.text.contains("classDef") && src.contains("=\"") && !src.contains('\u{1}')).then(|| crate::mindmap::prep::prepare(&src.replace("=\"", "=\u{1}"), true).ok().map(|p| p.text)).flatten();
    parse::parse_text(&prepared.text, orig.as_deref(), prepared.title, &parse::Limits { max_nodes: limits.max_nodes, max_depth: limits.max_depth })
}
