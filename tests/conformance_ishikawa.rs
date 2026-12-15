//! Conformance with Mermaid's ishikawa diagram parser, on Mermaid's own test corpus.
//!
//! `tests/corpus/ishikawa.json` holds every case (Mermaid's conformance corpus, its e2e
//! fixtures, its dev diagrams and the docs' examples) with what Mermaid 13's parser makes of it:
//! rejected, or the model. This test parses each case with `diagrid`'s port of the ishikawa diagram
//! grammar and compares. Regenerate the file with `scripts/mermaid_oracle_ishikawa.mjs` (see
//! `tests/corpus/NOTICE.md`).

use serde_json::Value;

use diagrid::ishikawa;

fn load() -> Vec<Value> {
    // DIAGRID_CORPUS points the same comparison at another oracle dump (differential fuzzing)
    let path = std::env::var("DIAGRID_CORPUS").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/ishikawa.json").to_string());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("corpus parses")
}

/// cases where the two parsers differ on purpose: id -> why. Keep this short.
fn divergences() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/ishikawa-divergences.json")).unwrap_or_else(|_| "[]".into());
    let v: Vec<Value> = serde_json::from_str(&text).expect("ishikawa-divergences.json parses");
    v.iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string())).collect()
}

#[test]
fn matches_mermaid_on_the_whole_corpus() {
    let cases = load();
    let known = divergences();
    let mut failures = vec![];
    let mut checked = 0;
    let (mut accepted, mut rejected) = (0, 0);
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        if known.iter().any(|(k, _)| k == id) {
            continue;
        }
        checked += 1;
        let source = case["source"].as_str().unwrap();
        let ours = ishikawa::parse(source);
        if case["ok"].as_bool().unwrap() {
            accepted += 1;
            match ours {
                Err(e) => failures.push(format!("{id}: Mermaid accepts this, we reject it ({e})")),
                Ok(doc) => {
                    let got = serde_json::to_value(&doc).unwrap();
                    if !same(&got, &case["model"]) {
                        failures.push(format!("{id}: models differ\n   ours:     {}\n   mermaid:  {}", trunc(&got), trunc(&case["model"])));
                    }
                }
            }
        } else {
            rejected += 1;
            if ours.is_ok() {
                failures.push(format!("{id}: Mermaid rejects this ({}), we accept it", case["error"].as_str().unwrap_or("")));
            }
        }
    }
    eprintln!("checked {checked} cases ({accepted} accepted, {rejected} rejected by Mermaid), {} diverge on purpose, {} fail", known.len(), failures.len());
    if !failures.is_empty() {
        let shown: Vec<_> = failures.iter().take(std::env::var("DIAGRID_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(40)).cloned().collect();
        panic!("{} of {checked} cases differ from Mermaid:\n{}", failures.len(), shown.join("\n"));
    }
}

fn trunc(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 700 { format!("{}…", &s[..s.char_indices().nth(700).map_or(s.len(), |(i, _)| i)]) } else { s }
}

/// The parser never panics, whatever the text: every corpus source cut short at many places.
#[test]
fn never_panics_on_truncated_text() {
    let mut n = 0;
    for case in load() {
        let src = case["source"].as_str().unwrap();
        let bounds: Vec<usize> = src.char_indices().map(|(i, _)| i).collect();
        let step = (bounds.len() / 120).max(1);
        for &at in bounds.iter().step_by(step) {
            let _ = ishikawa::parse(&src[..at]);
            let _ = ishikawa::parse(&src[at..]);
            n += 2;
        }
    }
    eprintln!("{n} truncations parsed");
}

/// JSON equality, except that numbers match to a relative 1e-12: serde_json reads long decimals a
/// unit in the last place off, so a size such as `1e-32` would otherwise differ from itself
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => match (x.as_f64(), y.as_f64()) {
            (Some(x), Some(y)) => x == y || (x - y).abs() <= 1e-12 * x.abs().max(y.abs()),
            _ => x == y,
        },
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(a, b)| same(a, b)),
        (Value::Object(x), Value::Object(y)) => x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w))),
        _ => a == b,
    }
}
