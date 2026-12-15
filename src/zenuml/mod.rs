//! Mermaid `zenuml` diagrams. In Mermaid 13 ZenUML is not the external `@zenuml/core` runtime any
//! more: `packages/diagram-zenuml` is a native lexer, parser, layout and renderer for it, and
//! this module is a port of those. [`parse`] gives the same accept/reject decision and the same
//! model as Mermaid's `prepare()` (a [`Document`] serialized with `serde`, minus its warnings).

mod draw;
mod lex;
mod letters;
mod model;
mod parse;

use std::collections::HashMap;

pub use draw::{Rendered, render};
pub use model::{Document, Group, PKind, Participant, Section, Stmt};

use crate::shared::prep;

const MAX_TEXT: usize = 50_000;

/// Parse a Mermaid `zenuml` diagram, with Mermaid's default limits (50,000 characters, 5,000
/// messages, 10,000 participants, 100 levels of nesting).
pub fn parse(src: &str) -> Result<Document, String> {
    if src.len() > MAX_TEXT {
        let n = src.encode_utf16().count();
        if n > MAX_TEXT {
            return Err(format!("The diagram text is {n} characters long, over the limit of {MAX_TEXT}."));
        }
    }
    parse_unlimited(src)
}

pub(crate) fn parse_unlimited(src: &str) -> Result<Document, String> {
    let (body_start, title, _, _) = prep::front_matter(src)?;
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
        return Err("No diagram type detected: a zenuml diagram starts with `zenuml`.".into());
    }
    let toks = lex::lex(src, body_start, &directives);
    parse::Parser::new(src, &toks).parse(title)
}

/// Mermaid's detector: after the front matter, directives and `%%` comments, the text starts
/// with `zenuml` as a whole word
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
    let Some(after) = src[i..].strip_prefix("zenuml") else { return false };
    !after.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}
