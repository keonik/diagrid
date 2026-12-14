//! Prisma datamodel (DMMF) -> `parse::Model`, mirroring what prisma-erd-generator's
//! `renderDml` writes as Mermaid, so both draw the same diagram.

use crate::parse::{Attr, Card, Entity, Model, Rel};
use serde_json::Value;
use std::collections::HashMap;

#[derive(Debug, Default, Clone)]
pub struct Opts {
    pub table_only: bool,
    pub ignore_enums: bool,
    pub ignore_views: bool,
    pub ignore_patterns: Vec<String>,
    pub include_relation_from_fields: bool,
    pub sort_fields: bool,
    pub use_prisma_names: bool,
    pub show_unique: bool,
}

fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or("")
}
fn b(v: &Value, k: &str) -> bool {
    v.get(k).and_then(Value::as_bool).unwrap_or(false)
}
fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map(Vec::as_slice).unwrap_or(&[])
}
fn db_name<'a>(v: &'a Value) -> Option<&'a str> {
    v.get("dbName").and_then(Value::as_str).filter(|x| !x.is_empty())
}
fn nonempty(v: &Value, k: &str) -> bool {
    !arr(v, k).is_empty()
}

/// `*` any run, `?` one character, everything else literal
pub fn glob(pattern: &str, text: &str) -> bool {
    fn go(p: &[char], t: &[char]) -> bool {
        match p.first() {
            None => t.is_empty(),
            Some('*') => (0..=t.len()).any(|i| go(&p[1..], &t[i..])),
            Some('?') => !t.is_empty() && go(&p[1..], &t[1..]),
            Some(c) => t.first() == Some(c) && go(&p[1..], &t[1..]),
        }
    }
    go(&pattern.chars().collect::<Vec<_>>(), &text.chars().collect::<Vec<_>>())
}

/// names of `view X {` blocks, which the DMMF does not distinguish from models
pub fn view_names(schema: &str) -> Vec<String> {
    schema
        .lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("view")?;
            if !rest.starts_with(char::is_whitespace) {
                return None;
            }
            let name: String = rest.trim_start().chars().take_while(|c| c.is_alphanumeric() || *c == '_').collect();
            let after = rest.trim_start()[name.len()..].trim_start();
            (!name.is_empty() && after.starts_with('{')).then_some(name)
        })
        .collect()
}

fn mapped_field_name(f: &Value, o: &Opts) -> String {
    let name = if !o.use_prisma_names { db_name(f).unwrap_or(s(f, "name")) } else { s(f, "name") };
    let name: String = if !o.use_prisma_names && db_name(f).is_some() { name.split_whitespace().collect() } else { name.to_string() };
    match name.strip_prefix('_') {
        Some(rest) => format!("z_{rest}"),
        None => name,
    }
}

fn mult(list: bool, required: bool) -> Card {
    if list {
        Card::ZeroMany
    } else if !required {
        Card::ZeroOne
    } else {
        Card::One
    }
}

pub fn model_from_dmmf(datamodel: &Value, schema_text: &str, o: &Opts) -> Model {
    let views = view_names(schema_text);
    let display = |e: &Value| -> String {
        if o.use_prisma_names { s(e, "name").to_string() } else { db_name(e).unwrap_or(s(e, "name")).to_string() }
    };

    let models: Vec<&Value> = arr(datamodel, "models")
        .iter()
        .filter(|m| !(o.ignore_views && views.iter().any(|v| v == s(m, "name"))))
        .filter(|m| !o.ignore_patterns.iter().any(|p| glob(p, s(m, "name"))))
        .collect();
    let types = arr(datamodel, "types");
    let likes: Vec<&Value> = models.iter().copied().chain(types.iter()).collect();
    let enums = arr(datamodel, "enums");

    let mut model = Model::default();
    let mut index = HashMap::<String, usize>::new();
    let mut ent = |model: &mut Model, name: &str| -> usize {
        if let Some(&i) = index.get(name) {
            return i;
        }
        model.entities.push(Entity { name: name.to_string(), attrs: vec![], style: Default::default() });
        index.insert(name.to_string(), model.entities.len() - 1);
        model.entities.len() - 1
    };

    if !(o.table_only || o.ignore_enums) {
        for e in enums {
            let i = ent(&mut model, &display(e));
            for v in arr(e, "values") {
                let name = if s(v, "name").is_empty() { s(v, "dbName") } else { s(v, "name") };
                let db = db_name(v).unwrap_or(s(v, "name"));
                model.entities[i].attrs.push(Attr { ty: name.to_string(), name: db.to_string(), marks: String::new(), comment: String::new() });
            }
        }
    }

    for m in &likes {
        let i = ent(&mut model, &display(m));
        if o.table_only {
            continue;
        }
        let mut fields: Vec<&Value> = arr(m, "fields")
            .iter()
            .filter(|f| {
                if s(f, "kind") == "object" {
                    return false;
                }
                o.include_relation_from_fields
                    || !arr(m, "fields").iter().any(|g| arr(g, "relationFromFields").iter().any(|x| x.as_str() == Some(s(f, "name"))))
            })
            .collect();
        if o.sort_fields {
            fields.sort_by(|a, c| s(a, "name").cmp(s(c, "name")));
        }
        let pk: Vec<&str> = m.get("primaryKey").map(|p| arr(p, "fields").iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        for f in fields {
            let mut marks: Vec<&str> = vec![];
            if b(f, "isId") || pk.contains(&s(f, "name")) {
                marks.push("PK");
            }
            if !b(f, "isRequired") {
                marks.push("?");
            }
            if o.show_unique && b(f, "isUnique") {
                marks.push("UK");
            }
            model.entities[i].attrs.push(Attr { ty: s(f, "type").trim_start().to_string(), name: mapped_field_name(f, o), marks: marks.join(" "), comment: String::new() });
        }
    }

    let find_like = |ty: &str| likes.iter().copied().find(|m| s(m, "name") == ty || db_name(m) == Some(ty));
    let find_enum = |ty: &str| enums.iter().find(|e| s(e, "name") == ty || db_name(e) == Some(ty));

    for (mi, m) in likes.iter().enumerate() {
        for f in arr(m, "fields") {
            let is_enum = s(f, "kind") == "enum";
            if is_enum && (o.table_only || o.ignore_enums) {
                continue;
            }
            let label = format!("{}{}", if is_enum { "enum:" } else { "" }, mapped_name_for_label(f, o));
            let ty = s(f, "type");
            let other_entity = find_like(ty).map(&display).or_else(|| find_enum(ty).map(&display)).unwrap_or_else(|| ty.to_string());
            let this = display(m);

            if nonempty(f, "relationFromFields") || is_enum {
                let other_field = find_like(ty).and_then(|om| arr(om, "fields").iter().find(|x| s(x, "relationName") == s(f, "relationName")));
                let ca = mult(other_field.map_or(false, |x| b(x, "isList")), other_field.map_or(false, |x| b(x, "isRequired")));
                let cb = mult(b(f, "isList"), b(f, "isRequired"));
                let (a_i, b_i) = (ent(&mut model, &this), ent(&mut model, &other_entity));
                model.rels.push(Rel { a: a_i, b: b_i, ca, cb, dashed: false, label });
            } else if let (Some(om), true) = (find_like(ty), f.get("relationFromFields").map_or(false, |x| x.as_array().map_or(false, Vec::is_empty))) {
                let other_field = arr(om, "fields").iter().find(|x| s(x, "relationName") == s(f, "relationName"));
                let other_owns = other_field.map_or(false, |x| nonempty(x, "relationFromFields"));
                if !other_owns {
                    let oi = likes.iter().position(|x| std::ptr::eq(*x, om)).unwrap_or(usize::MAX);
                    if mi < oi {
                        let (a_i, b_i) = (ent(&mut model, &this), ent(&mut model, &other_entity));
                        model.rels.push(Rel { a: a_i, b: b_i, ca: Card::ZeroMany, cb: Card::ZeroMany, dashed: false, label: String::new() });
                    }
                }
            } else if s(f, "kind") == "object" {
                let composite = types.iter().find(|t| s(t, "name").replacen('_', "z_", 1).split_whitespace().collect::<String>() == ty);
                if let Some(ct) = composite {
                    let first = mult(b(f, "isList"), b(f, "isRequired"));
                    let other_field = arr(ct, "fields").iter().find(|x| s(x, "relationName") == s(f, "relationName"));
                    let ca = match other_field {
                        Some(x) if b(x, "isList") => Card::ZeroMany,
                        Some(x) if !b(x, "isRequired") => Card::ZeroOne,
                        None => Card::ZeroOne,
                        _ => first,
                    };
                    let (a_i, b_i) = (ent(&mut model, &this), ent(&mut model, &display(ct)));
                    model.rels.push(Rel { a: a_i, b: b_i, ca, cb: first, dashed: false, label });
                }
            }
        }
    }
    model
}

/// relationship names use the field's (possibly mapped) name, like `mapPrismaToDb` leaves it
fn mapped_name_for_label(f: &Value, o: &Opts) -> String {
    if !o.use_prisma_names {
        if let Some(db) = db_name(f) {
            let n: String = db.split_whitespace().collect();
            return match n.strip_prefix('_') {
                Some(r) => format!("z_{r}"),
                None => n,
            };
        }
    }
    s(f, "name").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn field(name: &str, ty: &str, kind: &str) -> Value {
        json!({"name": name, "type": ty, "kind": kind, "isRequired": true, "isList": false, "relationFromFields": [], "relationName": ""})
    }

    fn sample() -> Value {
        let mut author = field("author", "User", "object");
        author["relationName"] = json!("PostToUser");
        author["relationFromFields"] = json!(["authorId"]);
        let mut posts = field("posts", "Post", "object");
        posts["relationName"] = json!("PostToUser");
        posts["isList"] = json!(true);
        let mut id = field("id", "Int", "scalar");
        id["isId"] = json!(true);
        let mut bio = field("bio", "String", "scalar");
        bio["isRequired"] = json!(false);
        let mut role = field("role", "Role", "enum");
        role["isRequired"] = json!(true);
        json!({
            "models": [
                {"name": "User", "dbName": "users", "fields": [id.clone(), bio, posts, role]},
                {"name": "Post", "dbName": null, "fields": [id, field("authorId", "Int", "scalar"), author]},
            ],
            "enums": [{"name": "Role", "dbName": null, "values": [{"name": "ADMIN", "dbName": null}]}],
            "types": [],
        })
    }

    #[test]
    fn one_to_many_reads_like_the_mermaid_generator() {
        let m = model_from_dmmf(&sample(), "", &Opts::default());
        let names: Vec<_> = m.entities.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["Role", "users", "Post"]); // enums first, @@map wins
        // Post -> users: many posts per user, exactly one user per post
        let r = m.rels.iter().find(|r| r.label == "author").expect("author relation");
        assert_eq!((m.entities[r.a].name.as_str(), m.entities[r.b].name.as_str()), ("Post", "users"));
        assert_eq!((r.ca, r.cb), (Card::ZeroMany, Card::One));
    }

    #[test]
    fn foreign_key_columns_are_hidden_unless_asked() {
        let rows = |o: &Opts| model_from_dmmf(&sample(), "", o).entities[2].attrs.len();
        assert_eq!(rows(&Opts::default()), 1);
        assert_eq!(rows(&Opts { include_relation_from_fields: true, ..Default::default() }), 2);
    }

    #[test]
    fn marks_and_enum_rows() {
        let m = model_from_dmmf(&sample(), "", &Opts::default());
        assert_eq!(m.entities[1].attrs[0].marks, "PK");
        assert_eq!(m.entities[1].attrs[1].marks, "?");
        assert_eq!(m.entities[0].attrs[0].name, "ADMIN");
    }

    #[test]
    fn filters() {
        let o = Opts { ignore_patterns: vec!["Po*".into()], ignore_enums: true, ..Default::default() };
        let m = model_from_dmmf(&sample(), "", &o);
        // Post is filtered but users still has its relation row to it, as in the TS generator
        assert!(m.entities.iter().all(|e| e.name != "Role"));
        assert!(glob("sys_*", "sys_logs") && !glob("sys_*", "x_sys") && glob("temp_?", "temp_1"));
        assert_eq!(view_names("view Foo {\n}\nmodel Bar {\n}\nviewer x {"), ["Foo"]);
    }
}
