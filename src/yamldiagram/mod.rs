//! Mermaid `yaml` diagrams (`yaml` and `yaml-beta`): a port of the YAML half of Mermaid 13's
//! `diagram-json` package (its header and statement lexer, its tree-mode YAML reader with
//! anchors, aliases and duplicate keys, and its model builder), tested against Mermaid's parser
//! on Mermaid's own fixtures (`tests/conformance_yamldiagram.rs`). A YAML document is drawn like
//! the JSON diagram draws JSON: boxes of rows, with a dashed edge from an alias to its anchor.
//!
//! [`parse`] gives the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde`, minus source ranges and warnings).

mod draw;
mod lex;
mod model;
mod parse;
mod reader;

pub use model::{ClassDef, Document, Member, Styled, Value};
pub use draw::{Rendered, render};
pub use parse::parse;
