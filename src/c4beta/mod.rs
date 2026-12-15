//! Mermaid `c4-beta` diagrams: the second C4 syntax of Mermaid 13's `diagram-c4` package
//! (`c4-beta` and a kind, elements as `person a "A" "d"`, relations as `a --> b : "uses"`). A
//! port of its lexer, recursive-descent parser and model builder, tested against Mermaid's parser
//! on Mermaid's own fixtures (`tests/conformance_c4beta.rs`). It shares nothing with the `c4`
//! module but its look: it is a different language, laid out with the layered engine (a boundary
//! is a frame around its members at any depth) and drawn with legacy C4's shapes.
//!
//! ```
//! let doc = diagrid::c4beta::parse("c4-beta container\n  person a \"A\"\n  container b \"B\"\n  a --> b : \"uses\"").unwrap();
//! assert_eq!(doc.elements.len(), 2);
//! assert_eq!(doc.relations[0].description, "uses");
//! ```
//!
//! [`parse`] gives the same accept/reject decision and the same model as Mermaid's `prepare()`
//! (a [`Document`] serialized with `serde` is the JSON Mermaid builds, minus AST ids, warnings and
//! source ranges). The error is a message, not Mermaid's wording.

mod draw;
mod lex;
mod model;
mod parse;

use std::collections::HashMap;

pub use draw::{Rendered, render};
pub use model::{Document, Element, Entry, Relation, Style};

use crate::shared::prep;

/// Mermaid's default limit on the length of a diagram's text, in UTF-16 units
const MAX_TEXT: usize = 50_000;

/// Parse a Mermaid `c4-beta` diagram.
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
    let (body_start, _title, _, _) = prep::front_matter(src)?;
    // every `%%{...}%%` directive of the body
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
    let start = diagram_start(src, body_start, &directives);
    if !detect(src, start, &directives) {
        return Err("No diagram type detected: a c4-beta diagram starts with `c4-beta`.".into());
    }
    let toks = lex::lex(src, body_start, &directives);
    parse::parse(src, &toks)
}

/// where the diagram's keyword is: after the front matter, directives and `%%` comments
fn diagram_start(src: &str, body_start: usize, directives: &HashMap<usize, usize>) -> usize {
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
    i
}

/// Mermaid's detector, `^\s*c4-beta(?![\w-])`, tried on the text from where the diagram
/// starts and, when that holds a `%%`, on the same text with its directives and `%%` comments cut
/// (`firstPartyDetects`)
fn detect(src: &str, start: usize, directives: &HashMap<usize, usize>) -> bool {
    let test = |t: &str| {
        let rest = &t[prep::spaces(t, 0)..];
        rest.strip_prefix("c4-beta").is_some_and(|r| !r.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
    };
    let body = &src[start..];
    test(body) || (body.contains("%%") && test(&detect_text(src, start, directives)))
}

/// the text from `start` with directives removed by their ranges and each `%%` comment cut from
/// its line, a comment on the last line (with no line break after it) kept (`detectText`)
fn detect_text(src: &str, start: usize, directives: &HashMap<usize, usize>) -> String {
    let mut ds: Vec<(usize, usize)> = directives.iter().map(|(&s, &e)| (s, e)).collect();
    ds.sort_unstable();
    let mut text = String::new();
    let mut at = start;
    for (s, e) in ds {
        if e <= at {
            continue;
        }
        text.push_str(&src[at..s.max(at)]);
        at = e;
    }
    text.push_str(&src[at..]);
    let mut out = String::new();
    let mut from = 0;
    let mut search = 0;
    while let Some(p) = text[search..].find("%%") {
        let c = search + p;
        let Some(eol) = text[c..].find('\n').map(|x| c + x) else { break };
        let line = text[..c].rfind('\n').map_or(0, |x| x + 1);
        out.push_str(&text[from..line]);
        out.push_str(text[line..c].trim_end_matches(lex::is_js_space));
        from = eol;
        search = from;
    }
    if from == 0 {
        text
    } else {
        out.push_str(&text[from..]);
        out
    }
}
