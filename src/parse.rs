//! Parser for the Mermaid `erDiagram` subset that prisma-erd-generator emits
//! (plus the plain forms in Mermaid's own fixtures). Not a full Mermaid parser.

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
}

#[derive(Debug, Clone)]
pub struct Entity {
    pub name: String,
    pub attrs: Vec<Attr>,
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
}

/// Splits on whitespace, keeping "quoted strings" whole (quotes stripped).
fn tokens(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut quoted = false;
    let mut had_quote = false;
    for ch in line.chars() {
        match ch {
            '"' => {
                quoted = !quoted;
                had_quote = true;
            }
            c if c.is_whitespace() && !quoted => {
                if !cur.is_empty() || had_quote {
                    out.push(std::mem::take(&mut cur));
                    had_quote = false;
                }
            }
            c => cur.push(c),
        }
    }
    if !cur.is_empty() || had_quote {
        out.push(cur);
    }
    out
}

/// the word forms Mermaid accepts for a cardinality ("zero or more", "only one", ...)
fn card_words(words: &str) -> Option<Card> {
    match words.trim().to_lowercase().as_str() {
        "only one" | "1" | "one" => Some(Card::One),
        "zero or one" | "one or zero" | "0..1" => Some(Card::ZeroOne),
        "one or more" | "one or many" | "many(1)" | "1+" => Some(Card::OneMany),
        "zero or more" | "zero or many" | "many(0)" | "0+" | "many" => Some(Card::ZeroMany),
        _ => None,
    }
}

fn card(token: &str) -> Option<Card> {
    if let Some(c) = card_words(token) {
        return Some(c);
    }
    // Left tokens read `|o` `||` `}o` `}|`; right tokens are their mirror
    // (`o|` `||` `o{` `|{`). The generator also emits `o{` on the left.
    let many = token.contains('{') || token.contains('}');
    let zero = token.contains('o');
    let one = token.contains('|');
    match (many, zero, one) {
        (true, true, _) => Some(Card::ZeroMany),
        (true, false, true) => Some(Card::OneMany),
        (false, true, true) => Some(Card::ZeroOne),
        (false, false, true) => Some(Card::One),
        _ => None,
    }
}

fn mark_for(keys: &str, comment: &str) -> String {
    let mut m = Vec::new();
    for k in keys.split(',') {
        let k = k.trim();
        if matches!(k, "PK" | "FK" | "UK") {
            m.push(k.to_string());
        }
    }
    // The generator marks keys and nullables with emoji in the comment.
    if comment.contains('\u{1F5DD}') {
        m.push("PK".into());
    }
    if comment.contains('\u{1F512}') {
        m.push("UK".into());
    }
    if comment.contains('\u{2753}') {
        m.push("?".into());
    }
    if m.is_empty() && !comment.is_empty() && !comment.chars().any(|c| c as u32 > 0x2000) {
        m.push(comment.to_string());
    }
    m.join(" ")
}

/// `id`, `id[alias]` or `id["alias"]` -> (id, display name)
fn entity_ref(tok: &str) -> (String, String) {
    let tok = tok.split(":::").next().unwrap_or(tok); // `p[PERSON]:::blue`: style classes are not drawn
    match tok.find('[') {
        Some(i) if tok.ends_with(']') => {
            let alias = tok[i + 1..tok.len() - 1].trim().trim_matches('"').to_string();
            (tok[..i].to_string(), if alias.is_empty() { tok[..i].to_string() } else { alias })
        }
        _ => (tok.to_string(), tok.to_string()),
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
    out.replace("**", "").replace('*', "")
}

/// `A <words> to <words> B : label`, or `optionally to`; None if the line is not that form
fn word_relation(line: &str) -> Option<(String, String, Card, Card, bool, String)> {
    let (body, label) = match line.split_once(':') {
        Some((b, l)) => (b.trim(), l.trim().trim_matches('"').to_string()),
        None => (line, String::new()),
    };
    let (sep, dashed) = if let Some(i) = body.find(" optionally to ") { (i, true) } else { (body.find(" to ")?, false) };
    let sep_len = if dashed { " optionally to ".len() } else { " to ".len() };
    let (left, right) = (&body[..sep], &body[sep + sep_len..]);
    // left = `A <cardinality words>`, right = `<cardinality words> B`; try every split of the words
    let lw: Vec<&str> = left.split_whitespace().collect();
    let rw: Vec<&str> = right.split_whitespace().collect();
    for i in 1..lw.len() {
        let Some(ca) = card_words(&lw[i..].join(" ")) else { continue };
        for j in (1..rw.len()).rev() {
            let Some(cb) = card_words(&rw[..j].join(" ")) else { continue };
            return Some((lw[..i].join(" "), rw[j..].join(" "), ca, cb, dashed, label));
        }
    }
    None
}

pub fn parse(src: &str) -> Result<Model, String> {
    let mut model = Model::default();
    let mut index = std::collections::HashMap::<String, usize>::new();
    let mut current: Option<usize> = None;
    let mut in_front = false;

    fn ent(model: &mut Model, index: &mut std::collections::HashMap<String, usize>, tok: &str) -> usize {
        let (id, shown) = entity_ref(tok);
        let shown = plain(&shown);
        if let Some(&i) = index.get(&id) {
            // an alias given later (or on a definition line) names the table
            if shown != id {
                model.entities[i].name = shown.clone();
                index.insert(shown, i);
            }
            return i;
        }
        model.entities.push(Entity { name: shown.clone(), attrs: vec![] });
        let i = model.entities.len() - 1;
        index.insert(id, i);
        index.insert(shown, i);
        i
    }

    for (n, raw) in src.lines().enumerate() {
        let line = raw.trim();
        if line == "---" {
            in_front = !in_front;
            continue;
        }
        if in_front || line.is_empty() || line.starts_with("%%") || line == "erDiagram" {
            continue;
        }
        // subgraphs group entities in Mermaid 13; here the entities are drawn ungrouped
        if line.starts_with("subgraph") || (line == "end" && current.is_none()) {
            continue;
        }
        if line.starts_with("direction ") || line.starts_with("accTitle") || line.starts_with("accDescr") || line.starts_with("title ") || line.starts_with("style ") || line.starts_with("classDef ") || line.starts_with("class ") {
            continue;
        }
        if let Some(i) = current {
            if line == "}" {
                current = None;
            } else {
                let t = tokens(line);
                if t.len() >= 2 {
                    let keys = t.get(2).map(String::as_str).unwrap_or("");
                    // `Type name "comment"` or `Type name PK "comment"`
                    let (keys, comment) = if keys.chars().all(|c| c.is_ascii_uppercase() || c == ',') && !keys.is_empty() {
                        (keys, t.get(3).map(String::as_str).unwrap_or(""))
                    } else {
                        ("", keys)
                    };
                    model.entities[i].attrs.push(Attr { ty: t[0].clone(), name: t[1].clone(), marks: mark_for(keys, comment) });
                }
            }
            continue;
        }
        if let (Some(open), true) = (line.find('{'), line.ends_with('}')) {
            // `BOOK { string title }`: a block on one line (not a relation such as `A ||--o{ B`)
            let head = line[..open].trim();
            if !head.is_empty() && !head.contains(' ') && !head.contains("--") && !head.contains("..") {
                let i = ent(&mut model, &mut index, head);
                let body = tokens(line[open + 1..line.len() - 1].trim());
                if body.len() >= 2 {
                    let keys = body.get(2).map(String::as_str).unwrap_or("");
                    model.entities[i].attrs.push(Attr { ty: body[0].clone(), name: body[1].clone(), marks: mark_for(keys, "") });
                }
                continue;
            }
        }
        if let Some(head) = line.strip_suffix('{') {
            let t = tokens(head.trim());
            if let Some(name) = t.first() {
                current = Some(ent(&mut model, &mut index, name));
                continue;
            }
        }
        // word form: `A one or zero to one or more B : label` (`optionally to` is a dashed line)
        if let Some(r) = word_relation(line) {
            let a = ent(&mut model, &mut index, &r.0);
            let b = ent(&mut model, &mut index, &r.1);
            model.rels.push(Rel { a, b, ca: r.2, cb: r.3, dashed: r.4, label: r.5 });
            continue;
        }
        // relation: A <card>--<card> B : label
        let t = tokens(line);
        // a lone name declares an entity with no attributes
        if t.len() == 1 && !t[0].split(":::").next().unwrap_or("").contains(':') && !line.contains('{') {
            ent(&mut model, &mut index, &t[0]);
            continue;
        }
        if t.len() >= 3 {
            let rel = &t[1];
            let (dashed, pos) = if let Some(p) = rel.find("--") { (false, p) } else if let Some(p) = rel.find("..").or_else(|| rel.find(".-")).or_else(|| rel.find("-.")) { (true, p) } else { (false, usize::MAX) };
            if pos != usize::MAX {
                let (l, r) = (&rel[..pos], &rel[pos + 2..]);
                if let (Some(ca), Some(cb)) = (card(l), card(r)) {
                    let a = ent(&mut model, &mut index, &t[0]);
                    let b = ent(&mut model, &mut index, &t[2]);
                    let label = if t.len() > 4 { t[4..].join(" ") } else { String::new() };
                    model.rels.push(Rel { a, b, ca, cb, dashed, label });
                    continue;
                }
            }
        }
        return Err(format!("line {}: cannot parse `{}`", n + 1, line));
    }
    Ok(model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_cardinalities_and_optional_lines() {
        let m = parse("erDiagram\n  A only one to zero or more B : owns\n  B many optionally to one or more C\n").unwrap();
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
    }

    #[test]
    fn numeric_cardinality_and_class_suffix() {
        let m = parse("erDiagram\n  A 1--1 B\n  C 1.-1 D\n  p[PERSON]:::blue\n").unwrap();
        assert_eq!((m.rels[0].ca, m.rels[0].cb), (Card::One, Card::One));
        assert!(m.rels[1].dashed);
        assert_eq!(m.entities.last().unwrap().name, "PERSON");
    }
}
