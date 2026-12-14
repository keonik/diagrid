//! Mermaid `erDiagram` text -> the model that layout and rendering use. The grammar itself is
//! in `er.rs` (a port of Mermaid's); this keeps what the drawing needs and says what it cannot draw.

use crate::er;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Card {
    One,
    ZeroOne,
    OneMany,
    ZeroMany,
    /// plain line end (generic graphs)
    None,
    /// filled arrowhead (generic graphs)
    Arrow,
}

#[derive(Debug, Clone)]
pub struct Attr {
    pub ty: String,
    pub name: String,
    /// "PK", "FK", "UK" and "?" drawn in the marks column
    pub marks: String,
    /// the attribute's comment, drawn in the last column
    pub comment: String,
}

/// what `classDef` and `style` can change about a table (Mermaid's own set for ER diagrams)
#[derive(Debug, Clone, Default)]
pub struct Style {
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub name: String,
    pub attrs: Vec<Attr>,
    pub style: Style,
}

#[derive(Debug, Clone)]
pub struct Rel {
    pub a: usize,
    pub b: usize,
    pub ca: Card,
    pub cb: Card,
    pub dashed: bool,
    pub label: String,
}

#[derive(Debug, Default)]
pub struct Model {
    pub entities: Vec<Entity>,
    pub rels: Vec<Rel>,
    /// parts of the diagram that are read but not drawn, for the user
    pub notes: Vec<String>,
}

fn card(c: er::Cardinality) -> Card {
    match c {
        er::Cardinality::ZeroOrOne => Card::ZeroOne,
        er::Cardinality::ZeroOrMore => Card::ZeroMany,
        er::Cardinality::OneOrMore => Card::OneMany,
        // the parent end of a parent-child relationship is drawn as a single line
        er::Cardinality::OnlyOne | er::Cardinality::MdParent => Card::One,
    }
}

/// Mermaid markdown/HTML in an alias is not rendered; keep the readable text
fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut tag = false;
    for c in s.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    out.replace("**", "").replace('*', "").replace('`', "")
}

/// The marks column: the keys (`PK, FK`), and the generator's emoji in the comment (a key, a
/// unique constraint, a nullable column) as the same marks. What is left of the comment is text.
fn marks_and_comment(keys: &[String], comment: &str) -> (String, String) {
    let mut marks: Vec<String> = keys.iter().map(|k| k.to_uppercase()).collect();
    let mut add = |m: &str| {
        if !marks.iter().any(|x| x == m) {
            marks.push(m.to_string());
        }
    };
    if comment.contains('\u{1F5DD}') {
        add("PK");
    }
    if comment.contains('\u{1F512}') {
        add("UK");
    }
    if comment.contains('\u{2753}') {
        add("?");
    }
    // the emoji (and their variation selectors) are marks, not comment text
    let text: String = comment.chars().filter(|c| !matches!(*c, '\u{1F5DD}' | '\u{1F512}' | '\u{2753}' | '\u{FE0F}' | '\u{1F50D}')).collect();
    (marks.join(", "), plain(text.trim()))
}

/// a colour or length that is safe to put in an SVG attribute: `#f9f`, `red`, `rgb(1, 2, 3)`, `4px`
fn safe_value(v: &str) -> Option<String> {
    let v = v.trim();
    (!v.is_empty() && v.len() <= 40 && v.chars().all(|c| c.is_ascii_alphanumeric() || "#(),.% -".contains(c))).then(|| v.to_string())
}

/// the properties of `classDef` and `style` lines that change how a table is drawn; the count
/// of the others, which are not drawn
fn apply_styles(style: &mut Style, lines: &[String]) -> usize {
    let mut skipped = 0;
    for line in lines {
        let Some((k, v)) = line.split_once(':') else { continue };
        let value = safe_value(v);
        match (k.trim(), value) {
            ("fill", Some(v)) => style.fill = Some(v),
            ("stroke", Some(v)) => style.stroke = Some(v),
            ("stroke-width", Some(v)) => style.stroke_width = Some(v.trim_end_matches("px").to_string()),
            ("color", Some(v)) => style.color = Some(v),
            _ => skipped += 1,
        }
    }
    skipped
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

pub fn parse(src: &str) -> Result<Model, String> {
    let doc = er::parse(src)?;
    let mut model = Model::default();
    let mut index = std::collections::HashMap::<&str, usize>::new();
    let mut skipped = 0;
    for e in &doc.entities {
        // classes in the order they were given, then the entity's own `style` lines
        let mut style = Style::default();
        for class in &e.classes {
            if let Some(c) = doc.classes.iter().find(|c| &c.name == class) {
                skipped += apply_styles(&mut style, &c.styles);
            }
        }
        skipped += apply_styles(&mut style, &e.styles);
        let shown = if e.alias.is_empty() { e.name.clone() } else { plain(&e.alias) };
        index.insert(&e.name, model.entities.len());
        model.entities.push(Entity {
            name: shown,
            attrs: e
                .attributes
                .iter()
                .map(|a| {
                    let (marks, comment) = marks_and_comment(&a.keys, &a.comment);
                    Attr { ty: a.r#type.clone(), name: a.name.clone(), marks, comment }
                })
                .collect(),
            style,
        });
    }
    let mut dropped = 0;
    for r in &doc.relationships {
        match (index.get(r.from.name.as_str()), index.get(r.to.name.as_str())) {
            (Some(&a), Some(&b)) => model.rels.push(Rel { a, b, ca: card(r.from.cardinality), cb: card(r.to.cardinality), dashed: !r.identifying, label: plain(&r.label) }),
            _ => dropped += 1,
        }
    }
    if dropped > 0 {
        model.notes.push(format!("{} to a subgraph are not drawn", plural(dropped, "relation", "relations")));
    }
    if doc.direction != "TB" {
        model.notes.push(format!("direction {} is not applied (the layout has no direction)", doc.direction));
    }
    if !doc.subgraphs.is_empty() {
        model.notes.push(format!("{} drawn ungrouped", plural(doc.subgraphs.len(), "subgraph is", "subgraphs are")));
    }
    if skipped > 0 {
        model.notes.push(format!("{} in classDef/style lines are not drawn (fill, stroke, stroke-width and color are)", plural(skipped, "property", "properties")));
    }
    if let Some(t) = &doc.title {
        model.notes.push(format!("title \"{t}\" is not drawn"));
    }
    Ok(model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_cardinalities_and_optional_lines() {
        let m = parse("erDiagram\n  A only one to zero or more B : owns\n  B many optionally to one or more C : uses\n").unwrap();
        assert_eq!((m.rels[0].ca, m.rels[0].cb, m.rels[0].dashed), (Card::One, Card::ZeroMany, false));
        assert_eq!(m.rels[0].label, "owns");
        assert_eq!((m.rels[1].ca, m.rels[1].cb, m.rels[1].dashed), (Card::ZeroMany, Card::OneMany, true));
    }

    #[test]
    fn aliases_bare_names_inline_blocks_and_subgraphs() {
        let src = "erDiagram\n  subgraph shop\n    c[CUSTOMER]\n    BOOK { string title }\n    LONELY\n  end\n  c ||--o{ BOOK : buys\n";
        let m = parse(src).unwrap();
        let names: Vec<_> = m.entities.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["CUSTOMER", "BOOK", "LONELY"]);
        assert_eq!(m.entities[1].attrs.len(), 1);
        assert_eq!((m.rels[0].a, m.rels[0].b), (0, 1)); // `c` still resolves to CUSTOMER
        assert!(m.notes.iter().any(|n| n.contains("subgraph")));
    }

    #[test]
    fn numeric_cardinality_and_class_suffix() {
        let m = parse("erDiagram\n  A 1--1 B : x\n  C 1.-1 D : y\n  p[PERSON]:::blue\n").unwrap();
        assert_eq!((m.rels[0].ca, m.rels[0].cb), (Card::One, Card::One));
        assert!(m.rels[1].dashed);
        assert_eq!(m.entities.last().unwrap().name, "PERSON");
    }

    #[test]
    fn keys_comments_and_the_generators_emoji() {
        let m = parse("erDiagram\n  T {\n    int id PK, FK \"the key\"\n    string name \"\u{2753}\"\n    int n PK \"\u{1F5DD}\u{FE0F}\"\n  }\n").unwrap();
        let a = &m.entities[0].attrs;
        assert_eq!((a[0].marks.as_str(), a[0].comment.as_str()), ("PK, FK", "the key"));
        assert_eq!((a[1].marks.as_str(), a[1].comment.as_str()), ("?", ""));
        assert_eq!((a[2].marks.as_str(), a[2].comment.as_str()), ("PK", ""));
    }

    #[test]
    fn errors_say_where() {
        let e = parse("erDiagram\n  A ||--o{ B\n").unwrap_err();
        assert!(e.contains("A ||--o{ B"), "{e}");
    }
}
