//! Generic box-and-edge input: anything that is boxes joined by lines, not just tables.
//!
//! ```json
//! { "format": "erd-graph",
//!   "nodes": [ "db", { "id": "api", "rows": ["GET /users", "POST /users"] } ],
//!   "edges": [ { "from": "api", "to": "db", "label": "reads", "directed": true } ] }
//! ```
//! Nodes may be bare strings. `id` is also the title drawn in the header. A row is a
//! string or `{"type": .., "name": .., "marks": ..}`. An edge may be written
//! `["from", "to", "label"]`. Ends are an arrowhead when `directed` is true (the
//! default) and plain otherwise; `from_cardinality` / `to_cardinality` accept
//! `none`, `arrow`, `one`, `zero-or-one`, `one-or-many`, `zero-or-many` to override.
//! Edges naming a node that was not declared create it.
use crate::parse::{Attr, Card, Entity, Model, Rel};
use serde_json::Value;
use std::collections::HashMap;

fn card(v: Option<&Value>, default: Card) -> Result<Card, String> {
    match v.and_then(Value::as_str) {
        None => Ok(default),
        Some("none") => Ok(Card::None),
        Some("arrow") => Ok(Card::Arrow),
        Some("one") => Ok(Card::One),
        Some("zero-or-one") => Ok(Card::ZeroOne),
        Some("one-or-many") => Ok(Card::OneMany),
        Some("zero-or-many") => Ok(Card::ZeroMany),
        Some(other) => Err(format!("unknown cardinality `{other}` (none, arrow, one, zero-or-one, one-or-many, zero-or-many)")),
    }
}

fn text(v: &Value, k: &str) -> String {
    v.get(k).and_then(Value::as_str).unwrap_or("").to_string()
}

pub fn parse(src: &str) -> Result<Model, String> {
    let doc: Value = serde_json::from_str(src).map_err(|e| format!("graph JSON: {e}"))?;
    if let Some(f) = doc.get("format").and_then(Value::as_str) {
        if f != "erd-graph" {
            return Err(format!("format is `{f}`, expected `erd-graph`"));
        }
    }
    let mut model = Model::default();
    let mut index = HashMap::<String, usize>::new();
    let mut ent = |model: &mut Model, id: &str| -> usize {
        *index.entry(id.to_string()).or_insert_with(|| {
            model.entities.push(Entity { name: id.to_string(), attrs: vec![], style: Default::default() });
            model.entities.len() - 1
        })
    };

    for (n, node) in doc.get("nodes").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]).iter().enumerate() {
        let id = match node {
            Value::String(s) => s.clone(),
            v => v.get("id").and_then(Value::as_str).map(String::from).ok_or(format!("nodes[{n}] has no `id`"))?,
        };
        let i = ent(&mut model, &id);
        for row in node.get("rows").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]) {
            model.entities[i].attrs.push(match row {
                Value::String(s) => Attr { ty: String::new(), name: s.clone(), marks: String::new(), comment: String::new() },
                v => Attr { ty: text(v, "type"), name: text(v, "name"), marks: text(v, "marks"), comment: text(v, "comment") },
            });
        }
    }

    for (n, edge) in doc.get("edges").and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[]).iter().enumerate() {
        let (from, to, label, obj) = match edge {
            Value::Array(a) => {
                let s = |i: usize| a.get(i).and_then(Value::as_str).map(String::from);
                (s(0), s(1), s(2).unwrap_or_default(), None)
            }
            v => (v.get("from").and_then(Value::as_str).map(String::from), v.get("to").and_then(Value::as_str).map(String::from), text(v, "label"), Some(v)),
        };
        let (Some(from), Some(to)) = (from, to) else { return Err(format!("edges[{n}] needs `from` and `to`")) };
        if from == to {
            continue; // a node joined to itself has no route to draw
        }
        let directed = obj.and_then(|v| v.get("directed")).and_then(Value::as_bool).unwrap_or(true);
        let dashed = obj.and_then(|v| v.get("dashed")).and_then(Value::as_bool).unwrap_or(false);
        let (a, b) = (ent(&mut model, &from), ent(&mut model, &to));
        let ca = card(obj.and_then(|v| v.get("from_cardinality")), Card::None)?;
        let cb = card(obj.and_then(|v| v.get("to_cardinality")), if directed { Card::Arrow } else { Card::None })?;
        model.rels.push(Rel { a, b, ca, cb, dashed, label });
    }
    if model.entities.is_empty() {
        return Err("graph has no nodes".into());
    }
    Ok(model)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nodes_edges_and_shorthands() {
        let m = parse(r#"{"nodes":["a",{"id":"b","rows":["x",{"type":"int","name":"y","marks":"PK"}]}],"edges":[["a","b","calls"],{"from":"b","to":"c","directed":false},{"from":"a","to":"a"}]}"#).unwrap();
        assert_eq!(m.entities.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["a", "b", "c"]); // c was created by an edge
        assert_eq!(m.entities[1].attrs.len(), 2);
        assert_eq!(m.entities[1].attrs[1].marks, "PK");
        assert_eq!(m.rels.len(), 2); // the self-edge is dropped
        assert!(matches!((m.rels[0].ca, m.rels[0].cb), (Card::None, Card::Arrow)));
        assert!(matches!((m.rels[1].ca, m.rels[1].cb), (Card::None, Card::None)));
    }

    #[test]
    fn errors_are_specific() {
        assert!(parse("{}").unwrap_err().contains("no nodes"));
        assert!(parse(r#"{"nodes":[{"rows":[]}]}"#).unwrap_err().contains("nodes[0]"));
        assert!(parse(r#"{"nodes":["a"],"edges":[{"from":"a"}]}"#).unwrap_err().contains("edges[0]"));
        assert!(parse(r#"{"nodes":["a","b"],"edges":[{"from":"a","to":"b","to_cardinality":"lots"}]}"#).unwrap_err().contains("lots"));
        assert!(parse(r#"{"format":"x","nodes":["a"]}"#).unwrap_err().contains("expected"));
    }
}
