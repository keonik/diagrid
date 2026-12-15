//! Mermaid `wardley-beta` text to a model, without a browser: a port of Mermaid 13's Wardley
//! front end (its lexer, which keeps the token rules of v12's Langium grammar in order, its
//! recursive-descent parser with error recovery, and its model builder), tested against
//! Mermaid's parser on Mermaid's own test corpus (`tests/conformance_wardley.rs`).
//!
//! ```
//! let doc = diagrid::wardley::parse("wardley-beta\ncomponent Tea [0.8, 0.5]\ncomponent Cup [0.5, 0.3]\nTea -> Cup").unwrap();
//! assert_eq!(doc.nodes.len(), 2);
//! assert_eq!(doc.links[0].target, "Cup");
//! assert_eq!(doc.nodes[0].x, 50.0);
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings
//! and source ranges). [`parse_recovering`] also gives the model of what parsed around the
//! errors, with every error's code and line, as Mermaid 13's parser reports them.
//!
//! [`render`] draws the map as SVG on Mermaid's own layout (the canvas, the axes, the stages,
//! pipelines, links, trends, nodes, annotations, notes and (de)accelerators).
//!
//! ## What differs from Mermaid
//!
//! * The wording of error messages (and some of their hints) differs; the codes, lines and
//!   number of errors are the same.
//! * The front matter's YAML is validated and its `title` read; its `config:` and `%%{init}%%`
//!   directives are read for `theme`, `themeVariables` and the `wardley-beta` section's sizes.
//! * Diagnostics from the front matter itself (unclosed, invalid) are one error each.

#[path = "../class/yaml.rs"]
#[allow(dead_code)]
mod yaml;

mod conv;
mod draw;
mod lex;
mod model;
mod parse;
mod prep;

pub use draw::{Rendered, render};
pub use model::{Accelerator, Annotation, Diagnostic, Document, Evolution, Label, Link, Node, Note, Pipeline, Point, Size, Trend};
pub use parse::Recovered;

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, links and anchors
/// and components.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_edges: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 5,000 links, 10,000 anchors and components.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX };
}

/// the 1-based line of the source offset `at` (a `\r\n`, `\n` or `\r` ends a line)
pub(crate) fn line_of(src: &str, at: usize) -> usize {
    let b = src.as_bytes();
    let at = at.min(b.len());
    let mut line = 1;
    let mut i = 0;
    while i < at {
        match b[i] {
            b'\n' => line += 1,
            b'\r' => {
                if b.get(i + 1) == Some(&b'\n') {
                    if i + 1 < at {
                        i += 1;
                        line += 1;
                    }
                } else {
                    line += 1;
                }
            }
            _ => {}
        }
        i += 1;
    }
    line
}

fn is_wardley(text: &str) -> bool {
    text.as_bytes().get(..12).is_some_and(|h| h.eq_ignore_ascii_case(b"wardley-beta"))
}

/// Parse a Mermaid `wardley-beta` map with Mermaid's default [`Limits`]; an error text when
/// Mermaid's parser rejects it.
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, &Limits::MERMAID)
}

/// [`parse`] with other limits.
pub fn parse_with(src: &str, limits: &Limits) -> Result<Document, String> {
    let r = parse_recovering(src, limits)?;
    match r.errors.first() {
        None => Ok(r.doc),
        Some(e) => Err(format!("Error at line {}: {}{}", e.line, e.message, if r.errors.len() > 1 { format!(" ({} more errors)", r.errors.len() - 1) } else { String::new() })),
    }
}

/// Parse, recovering from errors as Mermaid's parser does: the model of what parsed and every
/// error (unreadable front matter is the one error, with an empty model). The outer error is a
/// text that is no Wardley map at all or a text over the limit.
pub fn parse_recovering(src: &str, limits: &Limits) -> Result<Recovered, String> {
    if src.len() > limits.max_source_length {
        let n = src.encode_utf16().count();
        if n > limits.max_source_length {
            return Err(format!("The diagram text is {n} characters long, over the limit of {}.", limits.max_source_length));
        }
    }
    let prepared = match prep::prepare(src) {
        Ok(p) => p,
        // Mermaid reports the front matter's error and nothing else
        Err(e) => {
            let diag = Diagnostic { error: true, code: e.code, message: e.message, line: line_of(src, e.at), at: e.at };
            return Ok(Recovered { doc: parse::empty_document(), errors: vec![diag] });
        }
    };
    if !is_wardley(&prepared.text) {
        return Err("not a wardley-beta diagram".into());
    }
    Ok(parse::parse_prepared(src, &prepared, limits))
}
