//! Mermaid `treeView-beta` text to a model, without a browser: a port of Mermaid 13's own
//! treeView front end (its Chevrotain-order lexer, the box-drawing pass for pasted `tree(1)`
//! output, the grammar and the model builder), tested against Mermaid's parser on Mermaid's own
//! corpus (`tests/conformance_treeview.rs`).
//!
//! ```
//! let doc = diagrid::treeview::parse("treeView-beta\n  src/\n    index.js :::highlight ## entry\n").unwrap();
//! assert_eq!(doc.roots[0].name, "src");
//! assert!(doc.roots[0].directory);
//! assert_eq!(doc.roots[0].children[0].css_class.as_deref(), Some("highlight"));
//! ```
//!
//! [`parse`] gives the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, source
//! ranges, warnings, the flat `nodes` list and `glyphIcons`). The error is a message, not
//! Mermaid's wording, and names the first problem only (Mermaid's recovery reports every
//! problem it can recover from; both reject the same texts).
//!
//! [`render`] draws the tree as SVG.

mod draw;
mod lex;
mod model;
mod parse;

pub use draw::{Rendered, render, render_document};
pub use model::{Document, Node};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, nodes, and levels.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 10,000 nodes, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000, max_depth: 100 };
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

/// Parse a Mermaid `treeView-beta` diagram with Mermaid's default [`Limits`].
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
    let prepared = crate::mindmap::prep::prepare(src, SEMIS)?;
    // the lexer reads `#name;` as written, not as the placeholder the preprocessing wrote
    let text = if prepared.text.contains('ﬂ') || prepared.text.contains("¶ß") {
        std::borrow::Cow::Owned(prepared.text.replace("ﬂ°°", "#").replace("ﬂ°", "#").replace("¶ß", ";"))
    } else {
        std::borrow::Cow::Borrowed(prepared.text.as_str())
    };
    let body = &text[..text.len() - 1];
    let lexed = match lex::box_drawing(body)? {
        Some(mut t) => {
            t.push('\n');
            std::borrow::Cow::Owned(t)
        }
        None => text,
    };
    let toks = lex::lex(&lexed);
    parse::parse_tokens(&lexed, &toks, limits, prepared.title)
}

/// whether the style-semicolon rewrite applies (Mermaid's shared source view runs it)
const SEMIS: bool = true;
