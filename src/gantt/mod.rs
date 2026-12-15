//! Mermaid `gantt` text to a model, without a browser: a port of Mermaid 13's own gantt front
//! end (its lexer, which keeps the rules and start conditions of Mermaid 12's jison lexer, its
//! recursive-descent parser and the model v12's gantt DB built), tested against Mermaid's parser
//! on Mermaid's own test corpus (`tests/conformance_gantt.rs`).
//!
//! [`parse`] returns the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus the source text, AST
//! ids, warnings and source ranges). The error is a message, not Mermaid's wording.

use crate::shared::prep::Opts;

mod axis;
mod dates;
mod draw;
mod jsdate;
mod lex;
mod model;
mod parse;
mod prep;
mod sched;

/// The date and time code Mermaid's gantt chart uses (dayjs, d3-time-format and d3-time, in UTC),
/// public so a conformance test can check it against the real libraries.
pub mod time {
    pub use super::axis::{TickUnit, auto_ticks, interval_ticks, time_format};
    pub use super::dates::{format, parse_strict};
    pub use super::jsdate::parse as js_date_parse;
}

pub use draw::{Rendered, render, render_at};
pub use model::{Call, Click, Document, Section, Task};

/// The limits Mermaid puts on a diagram: the text's length in UTF-16 units, and sections plus
/// tasks.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    pub max_source_length: usize,
    pub max_nodes: usize,
}

impl Limits {
    /// Mermaid's defaults: 50,000 characters, 10,000 sections and tasks.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_nodes: 10_000 };
    /// no limits
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_nodes: usize::MAX };
}

/// Parse a Mermaid `gantt` chart with Mermaid's default [`Limits`].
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
    if !prep::detect(src)? {
        return Err("No diagram type detected: a gantt chart starts with `gantt`".into());
    }
    let prepared = crate::shared::prep::prepare(src, Opts::STANDARD)?;
    let toks = lex::lex(&prepared.text);
    parse::parse(&prepared.text, &toks, limits, prepared.title)
}
