//! Mermaid `gitGraph` text to a model, without a browser: a port of Mermaid 13's own gitGraph
//! front end (its lexer, which keeps the token rules of Mermaid 12's Chevrotain lexer, its
//! recursive-descent parser, and its model builder, which does what the git graph DB did),
//! tested against Mermaid's parser on Mermaid's own test corpus (`tests/conformance_gitgraph.rs`).
//!
//! ```
//! let doc = diagrid::gitgraph::parse("gitGraph\n  commit id: \"A\"\n  branch dev\n  commit\n  checkout main\n  merge dev\n").unwrap();
//! assert_eq!(doc.branches.len(), 2);
//! assert_eq!(doc.commits[2].r#type, "MERGE");
//! ```
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids and
//! warnings). The error is a message, not Mermaid's wording. [`render`] draws the graph as SVG
//! with Mermaid's own lane and commit geometry.
//!
//! ## What differs from Mermaid
//!
//! * Errors are one message at the first problem; Mermaid reports every problem it can recover
//!   from. Both reject the same texts.
//! * Config comes from the front matter's `config` and `%%{init}%%` directives: `mainBranchName`
//!   and `mainBranchOrder` shape the model; `showBranches`, `showCommitLabel`,
//!   `rotateCommitLabel`, `parallelCommits`, `titleTopMargin`, `diagramPadding` and
//!   `useMaxWidth` shape the drawing.

mod arimo;
mod draw;
mod lex;
mod model;
mod parse;
mod prep;
mod yaml;

pub use draw::{Rendered, render};
pub use model::{Branch, Commit, Document};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units and the commits and
/// branches it makes (the main branch included).
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 10,000 commits and branches.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX };
}

/// What the diagram's config says that matters here: the `gitGraph` options, the
/// `themeVariables` and the `theme` (front matter `config:`, then each `%%{init}%%` directive,
/// later ones winning key by key).
#[derive(Default)]
pub(crate) struct Config {
    pub git: serde_json::Map<String, serde_json::Value>,
    pub vars: serde_json::Map<String, serde_json::Value>,
    pub theme: Option<String>,
}

pub(crate) fn config(src: &str) -> Config {
    let mut out = Config::default();
    if !(src.contains("config") || src.contains("%%{")) {
        return out;
    }
    for c in crate::flowchart::configs(src) {
        for (key, into) in [("gitGraph", &mut out.git), ("themeVariables", &mut out.vars)] {
            if let Some(g) = c.get(key).and_then(|g| g.as_object()) {
                for (k, v) in g {
                    into.insert(k.clone(), v.clone());
                }
            }
        }
        if let Some(t) = c.get("theme").and_then(|t| t.as_str()) {
            out.theme = Some(t.to_string());
        }
    }
    out
}

/// Parse a Mermaid `gitGraph`, with Mermaid's default [`Limits`]. Use [`parse_with`] and
/// [`Limits::NONE`] for larger diagrams.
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
    let prepared = prep::prepare(src)?;
    let conf = if src.contains("mainBranch") { config(src).git } else { Default::default() };
    let toks = lex::lex(&prepared.text)?;
    let options = parse::Options {
        main_branch: conf.get("mainBranchName").and_then(|v| v.as_str()).unwrap_or("main").to_string(),
        main_order: conf.get("mainBranchOrder").and_then(|v| v.as_f64()).unwrap_or(0.0),
        max_nodes: limits.max_nodes,
    };
    parse::parse(&prepared.text, &toks, &options, prepared.title)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commits_branches_and_merges() {
        let d = parse("gitGraph\n  commit id: \"A\"\n  branch dev\n  commit\n  checkout main\n  merge dev\n").unwrap();
        assert_eq!(d.direction, "LR");
        assert_eq!(d.commits[0].id, "A");
        assert_eq!(d.commits[1].id, "1-3c6ef36");
        assert_eq!(d.commits[2].message, "merged branch dev into main");
        assert_eq!(d.commits[2].parents, ["A", "1-3c6ef36"]);
        assert_eq!(d.branches[1].name, "dev");
    }

    #[test]
    fn rejects_what_mermaid_rejects() {
        assert!(parse("gitGraph\ncommit\nbranch main").is_err());
        assert!(parse("gitGraph\ncommit\ncheckout nope").is_err());
        assert!(parse("gitGraph\ncommit; commit").is_err());
        assert!(parse("gitGraph TB\ncommit").is_err());
        assert!(parse("graph TD\n a-->b").is_err());
        assert!(parse("gitGraph\nmerge x").is_err());
    }

    #[test]
    fn direction_orders_and_titles() {
        let d = parse("gitGraph TB:\n title  Hello   there\n branch b order: 3\n branch a order: 1\n commit\n").unwrap();
        assert_eq!(d.direction, "TB");
        assert_eq!(d.title.as_deref(), Some("Hello there"));
        let names: Vec<_> = d.branches.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, ["main", "a", "b"]);
    }
}
