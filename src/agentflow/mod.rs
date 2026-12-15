//! Mermaid `agentflow` (and `agentflow-beta`) text to a model, without a browser: a port of
//! Mermaid 13's own agentflow front end (`diagram-agentflow`'s lexer, which keeps the rules and
//! start conditions of Mermaid 12's `agentflow.jison`; its recursive-descent parser; and its model
//! builder, which does what v12's `AgentFlowDB` did), tested against Mermaid's parser on Mermaid's
//! own test corpus (`tests/conformance_agentflow.rs`).

mod json;
mod lex;
mod model;
mod parse;
mod prep;
mod yaml;

pub use model::{Callback, Class, Document, Edge, Finding, Flow, Kind, LabelType, Limits, Link, Pin, Semantic, Shape, Vertex};

/// Parse a Mermaid `agentflow`, with Mermaid's default [`Limits`]. Use [`parse_with`] and
/// [`Limits::NONE`] for larger diagrams.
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
    prep::detected(&prepared.text)?;
    let toks = lex::lex(&prepared.text)?;
    let mut builder = model::Builder::new(*limits, prepared.inherit_dir);
    builder.reserve(toks.len());
    let mut parser = parse::Parser::new(&prepared.text, &toks, builder, limits.max_depth);
    parser.header()?;
    parser.document()?;
    Ok(parser.b.into_document(prepared.title))
}
