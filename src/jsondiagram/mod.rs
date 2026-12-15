//! Mermaid `json` diagrams (`json` and `json-beta`): a port of Mermaid 13's `diagram-json` front
//! end (its lexer, recursive-descent parser and model builder), tested against Mermaid's parser
//! on Mermaid's own test corpus (`tests/conformance_jsondiagram.rs`). A JSON document is drawn as
//! boxes of rows: an object is a box with one row per key, and a nested value has a box of its own,
//! joined to its row by an edge.
//!
//! [`parse`] gives the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde`, minus source ranges and warnings). [`render`] draws it.
//!
//! The YAML diagram (`yaml`, which Mermaid ships in the same package) is a different language: it
//! is `crate::yamldiagram`, which draws on this module's renderer.

pub(crate) mod draw;
pub(crate) mod lex;
pub(crate) mod model;
pub(crate) mod parse;

use std::collections::HashMap;

pub use draw::{Rendered, render};
pub use model::{ClassDef, Document, Member, Styled, Value};

use crate::shared::prep;

/// Mermaid's default limit on the length of a diagram's text, in UTF-16 units
const MAX_TEXT: usize = 50_000;

/// Parse a Mermaid `json` diagram.
pub fn parse(src: &str) -> Result<Document, String> {
    if src.len() > MAX_TEXT {
        let n = src.encode_utf16().count();
        if n > MAX_TEXT {
            return Err(format!("The diagram text is {n} characters long, over the limit of {MAX_TEXT}."));
        }
    }
    parse_unlimited(src)
}

/// [`parse`] without the limit on the text's length, which [`render`] uses as Mermaid's CLI does
/// when it lifts `maxTextSize`
pub(crate) fn parse_unlimited(src: &str) -> Result<Document, String> {
    let (body_start, title, _, _) = prep::front_matter(src)?;
    // every `%%{...}%%` directive of the body: the lexer reads each as trivia where it starts
    let mut directives: HashMap<usize, usize> = HashMap::new();
    let mut at = body_start;
    while let Some(p) = src[at..].find("%%{") {
        let open = at + p;
        match prep::directive_end(src, open) {
            Some(end) => {
                directives.insert(open, end);
                at = end;
            }
            None => at = open + 3,
        }
    }
    if !detect(src, body_start, &directives) {
        return Err("No diagram type detected: a json diagram starts with `json` or `json-beta`.".into());
    }
    let toks = lex::lex(src, body_start, &directives);
    parse::Parser::new(src, &toks).parse(title)
}

/// Mermaid's detector: after the front matter, directives and `%%` comments, the text starts with
/// `json` or `json-beta` as a whole word
fn detect(src: &str, body_start: usize, directives: &HashMap<usize, usize>) -> bool {
    let skip_trivia = |mut i: usize| -> usize {
        loop {
            i = prep::spaces(src, i);
            if !src[i..].starts_with("%%") || (src[i..].starts_with("%%{") && directives.contains_key(&i)) {
                return i;
            }
            match src[i..].find('\n') {
                Some(p) => i += p,
                None => return src.len(),
            }
        }
    };
    let mut i = skip_trivia(body_start);
    // directives, in source order, that the text still sits before or inside
    let mut ds: Vec<(usize, usize)> = directives.iter().map(|(&s, &e)| (s, e)).collect();
    ds.sort_unstable();
    for (s, e) in ds {
        if e <= i {
            continue;
        }
        if s > i {
            break;
        }
        i = skip_trivia(e);
    }
    let rest = &src[i..];
    let Some(after) = rest.strip_prefix("json") else { return false };
    let after = after.strip_prefix("-beta").unwrap_or(after);
    // `(?![\w-])`; `json-` fails because of the `-`, as does `json-betax`
    let after_plain = &rest["json".len()..];
    let next = |s: &str| s.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-');
    // the regex tries `-beta` first, then plain `json`
    (rest.starts_with("json-beta") && !next(after)) || !next(after_plain)
}
