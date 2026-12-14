//! Mermaid `stateDiagram` / `stateDiagram-v2` text to a model, without a browser: a port of
//! Mermaid 13's state front end (its lexer, its recursive-descent parser and its model builder,
//! which do what Mermaid 12's jison grammar and `StateDB` did), tested against Mermaid's parser on
//! Mermaid's own test corpus (`tests/conformance_state.rs`).
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings
//! and source ranges). The error is a message, not Mermaid's wording.

mod lex;
mod model;
mod parse;
mod prep;
mod render;
mod yaml;

pub use render::{Rendered, render, render_document};
pub use model::{Class, Document, Embed, Limits, Link, Note, Region, State, Transition};

/// Parse a Mermaid `stateDiagram` / `stateDiagram-v2`, with Mermaid's default [`Limits`] (50,000
/// characters, 5,000 transitions, 10,000 states, 100 levels of composite states).
pub fn parse(src: &str) -> Result<Document, String> {
    parse_with(src, &Limits::MERMAID)
}

/// [`parse`] with other limits.
pub fn parse_with(src: &str, limits: &Limits) -> Result<Document, String> {
    // the text's length in UTF-16 units: no more than its length in bytes
    if src.len() > limits.max_source_length {
        let n = src.encode_utf16().count();
        if n > limits.max_source_length {
            return Err(format!("The diagram text is {n} characters long, over the limit of {}.", limits.max_source_length));
        }
    }
    let prepared = prep::prepare(src)?;
    let toks = lex::lex(&prepared.text)?;
    let builder = model::Builder::new(*limits);
    let mut p = parse::Parser::new(&prepared.text, &toks, builder, limits.max_depth);
    p.header()?;
    let mut items = Vec::new();
    p.document(0, &mut items)?;
    p.apply_folds()?;
    let embeds = std::mem::take(&mut p.embeds);
    let blocks = std::mem::take(&mut p.blocks);
    let mut b = p.b;
    b.blocks = blocks;
    let mut doc = b.build(items, prepared.title)?;
    doc.embeds = embeds;
    Ok(doc)
}
