//! Mermaid `agentflow` (and `agentflow-beta`) text to a model, without a browser: a port of
//! Mermaid 13's own agentflow front end (`diagram-agentflow`'s lexer, which keeps the rules and
//! start conditions of Mermaid 12's `agentflow.jison`; its recursive-descent parser; and its model
//! builder, which does what v12's `AgentFlowDB` did), tested against Mermaid's parser on Mermaid's
//! own test corpus (`tests/conformance_agentflow.rs`).

mod draw;
mod json;
mod lex;
mod model;
mod parse;
mod prep;
mod yaml;

pub use draw::{Rendered, render};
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chains_flows_and_connectors() {
        let d = parse("agentflow-beta LR\n  connector api[\"LLM API\"]\n  flow team[\"Team\"]\n    a[\"A\"]@{ shape: tool }\n    a --> b\n    a --x c\n    a -.- d\n  end\n  global\n    g\n  end\n").unwrap();
        assert_eq!(d.direction, "LR");
        assert_eq!(d.connectors, ["api"]);
        assert_eq!(d.flows[0].nodes, ["a", "b", "c", "d"]);
        assert_eq!(d.vertices.iter().find(|v| v.id == "a").unwrap().kind, Kind::Tool);
        assert_eq!(d.vertices.iter().find(|v| v.id == "b").unwrap().parent.as_deref(), Some("team"));
        assert_eq!(d.edges[0].semantic, Some(Semantic::Sequence));
        assert_eq!(d.edges[1].semantic, Some(Semantic::Failure));
        assert_eq!(d.edges[2].semantic, Some(Semantic::Reference));
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("graph TD\n a --> b").is_err());
        assert!(parse("agentflow\n a ==> b").is_err());
        assert!(parse("agentflow\n flow f\n a").is_err());
        assert!(parse("agentflow\n end").is_err());
        assert!(parse("agentflow\n a@{ shape: nope }").is_err());
        assert!(parse("agentflow-alpha\n a").is_err());
        assert!(parse("---\n---\nagentflow\n a").is_ok());
    }

    #[test]
    fn json_is_mermaid_json() {
        let d = parse("agentflow\n a --> b").unwrap();
        let v = serde_json::to_value(&d).unwrap();
        assert_eq!(v["edges"][0]["id"], "L_a_b_0");
        assert_eq!(v["edges"][0]["semantic"], "sequence");
        assert_eq!(v["vertices"][0]["kind"], "task");
    }
}
