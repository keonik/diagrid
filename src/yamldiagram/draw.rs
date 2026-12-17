//! YAML diagrams end to end. The picture is the JSON diagram's: boxes of rows, one box per
//! object or array, joined by stepped lines. What YAML adds is drawn here as Mermaid 13 draws it:
//! a literal block is a row of several lines, and an alias is a row that reads `*name`, with a
//! dashed edge to the box of its anchor, or, for an anchored scalar or an empty collection (which
//! have no box), the anchored value with `(*name)` after it.

use std::collections::HashMap;

use super::model::{Document, Value};
use super::parse::parse_unlimited;
use crate::jsondiagram::draw::{CellKind, RowCell, draw_doc, drawn};
use crate::jsondiagram::model as json;
use crate::look::Look;

pub use crate::jsondiagram::Rendered;

fn count(n: usize, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

fn fans_out(v: &Value) -> bool {
    matches!(v, Value::Array { items, .. } if !items.is_empty() && items.iter().all(Value::nested))
}

/// the text and kind of a value's row, as `cell` in Mermaid's `boxes.ts` makes them
fn cell(v: &Value) -> (String, CellKind) {
    match v {
        Value::String { value, multiline, .. } => {
            if *multiline {
                let raw = value.strip_suffix('\n').unwrap_or(value);
                (raw.split('\n').map(drawn).collect::<Vec<_>>().join("\n"), CellKind::String)
            } else {
                (drawn(value), CellKind::String)
            }
        }
        Value::Number { text, .. } => (text.clone(), CellKind::Number),
        Value::Boolean { value, .. } => (value.to_string(), CellKind::Boolean),
        Value::Null { .. } => ("null".into(), CellKind::Null),
        Value::Object { members, .. } if members.is_empty() => ("{ }".into(), CellKind::Empty),
        Value::Object { members, .. } => (format!("{{{}}}", count(members.len(), "key")), CellKind::Summary),
        Value::Array { items, .. } if items.is_empty() => ("[ ]".into(), CellKind::Empty),
        Value::Array { items, .. } => (format!("[{}]", count(items.len(), "item")), CellKind::Summary),
        Value::Alias { name, .. } => (format!("*{name}"), CellKind::Alias),
    }
}

/// a scalar or an empty collection with its `(*name)` marker
fn marked(target: &Value, name: &str) -> RowCell {
    let (text, kind) = cell(target);
    let marker = format!("(*{name})");
    let text = match text.rsplit_once('\n') {
        Some((head, last)) => format!("{head}\n{}", if last.is_empty() { marker } else { format!("{last} {marker}") }),
        None if text.is_empty() => marker,
        None => format!("{text} {marker}"),
    };
    let swatch = match target {
        Value::String { value, multiline: false, .. } => Some(value.clone()),
        _ => None,
    };
    RowCell { text, kind, targets: Vec::new(), swatch }
}

struct Convert<'a> {
    by_ast: HashMap<&'a str, &'a Value>,
    cells: HashMap<String, RowCell>,
}

impl<'a> Convert<'a> {
    fn index(&mut self, v: &'a Value) {
        self.by_ast.insert(v.ast(), v);
        match v {
            Value::Object { members, .. } => members.iter().for_each(|m| self.index(&m.value)),
            Value::Array { items, .. } => items.iter().for_each(|i| self.index(i)),
            _ => {}
        }
    }

    fn alias(&self, name: &str, target: &str, scalar: &Option<Box<Value>>) -> RowCell {
        if let Some(sc) = scalar {
            return marked(sc, name);
        }
        let plain = RowCell { text: format!("*{name}"), kind: CellKind::Alias, targets: Vec::new(), swatch: None };
        match self.by_ast.get(target) {
            None | Some(Value::Alias { .. }) => plain,
            Some(t) if !t.nested() => marked(t, name),
            Some(t) => {
                let mut targets = vec![t.ast().to_string()];
                if fans_out(t) {
                    if let Value::Array { items, .. } = t {
                        targets.extend(items.iter().map(|i| i.ast().to_string()));
                    }
                }
                RowCell { targets, ..plain }
            }
        }
    }

    fn value(&mut self, v: &'a Value) -> json::Value {
        match v {
            Value::String { value, multiline, path, ast } => {
                if *multiline {
                    let (text, kind) = cell(v);
                    self.cells.insert(ast.clone(), RowCell { text, kind, targets: Vec::new(), swatch: None });
                }
                json::Value::String { value: value.clone(), path: path.clone(), ast: ast.clone() }
            }
            Value::Number { text, path, ast } => json::Value::Number { text: text.clone(), path: path.clone(), ast: ast.clone() },
            Value::Boolean { value, path, ast } => json::Value::Boolean { value: *value, path: path.clone(), ast: ast.clone() },
            Value::Null { path, ast } => json::Value::Null { path: path.clone(), ast: ast.clone() },
            Value::Object { members, path, ast } => json::Value::Object { members: members.iter().map(|m| json::Member { key: m.key.clone(), value: self.value(&m.value) }).collect(), path: path.clone(), ast: ast.clone() },
            Value::Array { items, path, ast } => json::Value::Array { items: items.iter().map(|i| self.value(i)).collect(), path: path.clone(), ast: ast.clone() },
            Value::Alias { name, target, scalar, path, ast } => {
                let c = self.alias(name, target, scalar);
                self.cells.insert(ast.clone(), c);
                // a row with no box: the cell says what it draws
                json::Value::Null { path: path.clone(), ast: ast.clone() }
            }
        }
    }
}

/// the JSON diagram's document for `doc`, and the rows whose text YAML decides
fn convert(doc: &Document) -> (json::Document, HashMap<String, RowCell>) {
    let mut c = Convert { by_ast: HashMap::new(), cells: HashMap::new() };
    if let Some(r) = &doc.root {
        c.index(r);
    }
    let root = doc.root.as_ref().map(|r| c.value(r));
    let d = json::Document {
        root,
        title: doc.title.clone(),
        direction: doc.direction,
        class_defs: doc.class_defs.clone(),
        styled: doc.styled.clone(),
        folded: doc.folded.clone(),
        expanded: doc.expanded.clone(),
        acc_title: doc.acc_title.clone(),
        acc_descr: doc.acc_descr.clone(),
    };
    (d, c.cells)
}

/// parse, lay out and draw a YAML diagram. `theme` is a preset name or a theme file (see
/// [`crate::look`]), with the diagram's own `themeVariables` on top; `json.collapseDepth` and
/// `json.maxValueWidth` are read from the front matter's `config` and `init` directives.
pub fn render(src: &str, theme: &str, _fast: bool) -> Result<Rendered, String> {
    let t0 = crate::clock::Instant::now();
    let look = Look::resolve(Some(theme), Some(src), "paper")?;
    let doc = parse_unlimited(src)?;
    let (jdoc, cells) = convert(&doc);
    let mut r = draw_doc(src, &look, &jdoc, &cells, "yaml", t0)?;
    r.notes.push("alias edges are dashed lines that go round the boxes in the gaps between ranks; Mermaid's router also steers clear of the boxes in between".into());
    Ok(r)
}
