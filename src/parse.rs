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

fn card(token: &str) -> Option<Card> {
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

pub fn parse(src: &str) -> Result<Model, String> {
    let mut model = Model::default();
    let mut index = std::collections::HashMap::<String, usize>::new();
    let mut current: Option<usize> = None;
    let mut in_front = false;

    fn ent(model: &mut Model, index: &mut std::collections::HashMap<String, usize>, name: &str) -> usize {
        if let Some(&i) = index.get(name) {
            return i;
        }
        model.entities.push(Entity { name: name.to_string(), attrs: vec![] });
        index.insert(name.to_string(), model.entities.len() - 1);
        model.entities.len() - 1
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
        if let Some(head) = line.strip_suffix('{') {
            let t = tokens(head.trim());
            if let Some(name) = t.first() {
                current = Some(ent(&mut model, &mut index, name));
                continue;
            }
        }
        // relation: A <card>--<card> B : label
        let t = tokens(line);
        if t.len() >= 3 {
            let rel = &t[1];
            let (dashed, pos) = if let Some(p) = rel.find("--") { (false, p) } else if let Some(p) = rel.find("..") { (true, p) } else { (false, usize::MAX) };
            if pos != usize::MAX && rel.len() == 6 {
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
