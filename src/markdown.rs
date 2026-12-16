//! `.md` output: the diagram as Mermaid text in a code block, which GitHub, GitLab and most
//! Markdown viewers draw themselves. Nothing is laid out, so it takes no theme or layout.

use crate::parse::{Card, Model};
use std::fmt::Write;

/// `text` in a ```` ```mermaid ```` block, with a longer fence if the text has one of its own
pub fn fence(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(3.max(longest + 1));
    format!("{ticks}mermaid\n{}\n{ticks}\n", text.trim_end())
}

/// write `text` as Markdown to `output`, making its folder if needed
pub fn write(text: &str, output: &str) -> Result<(), String> {
    if let Some(dir) = std::path::Path::new(output).parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(output, fence(text)).map_err(|e| format!("{output}: {e}"))
}

/// A Prisma model as `erDiagram` text, with the emoji prisma-erd-generator writes for a key, a
/// nullable column and a unique one (`parse` reads them back as marks).
pub fn er(model: &Model) -> String {
    let mut out = String::from("erDiagram\n");
    for e in &model.entities {
        let _ = writeln!(out, "\n  \"{}\" {{", e.name);
        for a in &e.attrs {
            let marks: Vec<&str> = a
                .marks
                .split([' ', ','])
                .filter_map(|m| match m {
                    "PK" => Some("\u{1F5DD}\u{FE0F}"),
                    "?" => Some("\u{2753}"),
                    "UK" => Some("\u{1F512}"),
                    _ => None,
                })
                .collect();
            let _ = write!(out, "    {} {}", a.ty, a.name);
            if !marks.is_empty() {
                let _ = write!(out, " \"{}\"", marks.join(" "));
            }
            out.push('\n');
        }
        out += "  }\n";
    }
    out.push('\n');
    for r in &model.rels {
        let (left, right) = (end(r.ca).0, end(r.cb).1);
        let _ = writeln!(out, "  \"{}\" {left}--{right} \"{}\" : \"{}\"", model.entities[r.a].name, model.entities[r.b].name, r.label);
    }
    out
}

/// a cardinality at the left and right end of a line
fn end(c: Card) -> (&'static str, &'static str) {
    match c {
        Card::ZeroOne => ("|o", "o|"),
        Card::ZeroMany => ("}o", "o{"),
        Card::OneMany => ("}|", "|{"),
        // the last two are for generic graphs, which have no Mermaid text
        Card::One | Card::None | Card::Arrow => ("||", "||"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{self, Attr, Entity, Rel};

    #[test]
    fn er_text_parses_back_to_the_same_model() {
        let attr = |ty: &str, name: &str, marks: &str| Attr { ty: ty.into(), name: name.into(), marks: marks.into(), comment: String::new() };
        let rel = |ca, cb, label: &str| Rel { a: 0, b: 1, ca, cb, dashed: false, label: label.into() };
        let model = Model {
            entities: vec![
                Entity { name: "users".into(), attrs: vec![attr("Int", "id", "PK"), attr("String", "bio", "? UK")], style: Default::default() },
                Entity { name: "Post".into(), attrs: vec![], style: Default::default() },
            ],
            rels: vec![rel(Card::One, Card::ZeroMany, "posts"), rel(Card::ZeroOne, Card::OneMany, "enum:role"), rel(Card::ZeroMany, Card::ZeroOne, ""), rel(Card::OneMany, Card::One, "x")],
            notes: vec![],
        };
        let back = parse::parse(&er(&model)).unwrap();
        let shape = |m: &Model| {
            let entities: Vec<_> = m.entities.iter().map(|e| (e.name.clone(), e.attrs.iter().map(|a| (a.ty.clone(), a.name.clone(), a.marks.replace(',', ""))).collect::<Vec<_>>())).collect();
            let rels: Vec<_> = m.rels.iter().map(|r| (r.a, r.b, r.ca, r.cb, r.dashed, r.label.clone())).collect();
            (entities, rels)
        };
        // a unique, nullable column: the parser lists UK before ?
        let mut want = shape(&model);
        want.0[0].1[1].2 = "UK ?".into();
        assert_eq!(shape(&back), want);
    }

    #[test]
    fn fence_outgrows_backticks_in_the_text() {
        assert_eq!(fence("graph TD\n  A-->B\n"), "```mermaid\ngraph TD\n  A-->B\n```\n");
        assert!(fence("a ``` b").starts_with("````mermaid\n"));
    }
}
