//! Mermaid `stateDiagram` / `stateDiagram-v2` text to a model, without a browser: a port of
//! Mermaid 13's state front end (its lexer, its recursive-descent parser and its model builder,
//! which do what Mermaid 12's jison grammar and `StateDB` did), tested against Mermaid's parser on
//! Mermaid's own test corpus (`tests/conformance_state.rs`).
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings
//! and source ranges). The error is a message, not Mermaid's wording.
//!
//! [`render`] draws a diagram (`stateDiagram` and `stateDiagram-v2` are one language and one
//! drawing in Mermaid 13) as SVG on the layered layout engine, and lists what it leaves out.
//!
//! ```
//! let r = eel::state::render("stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy : go\n  Busy --> [*]", "default", false).unwrap();
//! assert!(r.svg.starts_with("<svg"));
//! ```
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * The body of an embedded `mermaid id { … }` block is another diagram's text: it is found (and
//!   returned in [`Document::embeds`]) but not parsed, where Mermaid parses it with that
//!   diagram's own parser, so a block with a broken body is accepted here.
//! * The text of a note written as `note left of A:text` loses its first two characters, as in
//!   Mermaid (its lexer cuts them); when one of them is half of a surrogate pair, Mermaid's text
//!   holds a lone surrogate and this one holds neither.
//! * Of the front matter only `title` is read, and its YAML is validated.

use crate::shared::prep::{self, Opts};

mod lex;
mod model;
mod parse;
mod render;

pub use render::{Rendered, check, render, render_document, render_with, scene, scene_with};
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
    let prepared = prep::prepare(src, Opts::STANDARD.placeholders(false))?;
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_chain() {
        let d = parse("stateDiagram-v2\n  [*] --> Still\n  Still --> Moving : go\n  Moving --> [*]\n").unwrap();
        let ids: Vec<_> = d.states.iter().map(|s| (s.id.as_str(), s.kind)).collect();
        assert_eq!(ids, [("root_start", "start"), ("Still", "plain"), ("Moving", "plain"), ("root_end", "end")]);
        assert_eq!(d.transitions[1].label, "go");
        assert_eq!(d.transitions[2].id, "edge2");
        assert_eq!(d.direction, "TB");
    }

    #[test]
    fn composites_and_regions() {
        let d = parse("stateDiagram-v2\n  state A {\n    [*] --> B\n    --\n    C --> D\n  }\n  state \"Long name\" as L\n  L : more\n").unwrap();
        let a = d.states.iter().find(|s| s.id == "A").unwrap();
        assert_eq!(a.kind, "composite");
        assert_eq!(d.regions.iter().map(|r| r.id.as_str()).collect::<Vec<_>>(), ["A:region1", "A:region2"]);
        let b = d.states.iter().find(|s| s.id == "B").unwrap();
        assert_eq!(b.parent.as_deref(), Some("A:region1"));
        let l = d.states.iter().find(|s| s.id == "L").unwrap();
        assert_eq!(l.descriptions, ["Long name", "more"]);
    }

    #[test]
    fn styles_notes_pseudo_states() {
        let d = parse("stateDiagram\n  classDef hot fill:#f96,color:#000\n  class A hot\n  style B fill:#fff\n  note left of A : hi\n  state f <<fork>>\n  A --> f\n").unwrap();
        assert_eq!(d.classes[0].text_styles, ["fill:#000"]);
        assert_eq!(d.states.iter().find(|s| s.id == "A").unwrap().classes, ["hot"]);
        assert_eq!(d.states.iter().find(|s| s.id == "f").unwrap().kind, "fork");
        assert_eq!((d.notes[0].side, d.notes[0].text.as_str()), ("left", "hi"));
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("A --> B").is_err());
        assert!(parse("stateDiagram-v2\n  A -> B").is_err());
        assert!(parse("stateDiagram-v2\n  state Big State {\n  }").is_err());
        assert!(parse("stateDiagram-v2\n  state X {\n  A").is_err());
        assert!(parse("stateDiagram-v2\n  classDef default fill:#f00").is_err());
        assert!(parse("STATEDIAGRAM-V2\n  A --> B").is_err());
        // Mermaid reads the side of `Left Of` as the right one
        assert_eq!(parse("stateDiagram-v2\n  note Left Of A : x").unwrap().notes[0].side, "right");
    }

    #[test]
    fn json_is_mermaid_json() {
        let d = parse("stateDiagram-v2\n  A --> B\n").unwrap();
        let v = serde_json::to_value(&d).unwrap();
        assert_eq!(v["transitions"][0]["id"], "edge0");
        assert_eq!(v["states"][0]["kind"], "plain");
        assert_eq!(v["accTitle"], "");
        assert!(v.get("embeds").is_none());
    }
}
