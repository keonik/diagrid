//! The comparison every conformance test of the board diagrams (journey, timeline, kanban) runs.
#![allow(dead_code)]

use serde_json::Value;

pub fn load(name: &str) -> Vec<Value> {
    // DIAGRID_CORPUS points the same comparison at another oracle dump (differential fuzzing)
    let path = std::env::var("DIAGRID_CORPUS").unwrap_or_else(|_| format!("{}/tests/corpus/{name}.json", env!("CARGO_MANIFEST_DIR")));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("corpus parses")
}

/// cases where the two parsers differ on purpose: id -> why. Keep this short.
fn divergences(name: &str) -> Vec<(String, String)> {
    let path = format!("{}/tests/corpus/{name}-divergences.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| "[]".into());
    let v: Vec<Value> = serde_json::from_str(&text).expect("divergences parses");
    v.iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string())).collect()
}

pub fn conformance(name: &str, parse: impl Fn(&str) -> Result<Value, String>) {
    let cases = load(name);
    let known = divergences(name);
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
        let ours = parse(source);
        if case["ok"].as_bool().unwrap() {
            accepted += 1;
            match ours {
                Err(e) => failures.push(format!("{id}: Mermaid accepts this, we reject it ({e})")),
                Ok(got) => {
                    if got != case["model"] {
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
pub fn truncations(name: &str, parse: impl Fn(&str)) {
    let mut n = 0;
    for case in load(name) {
        let src = case["source"].as_str().unwrap();
        let bounds: Vec<usize> = src.char_indices().map(|(i, _)| i).collect();
        let step = (bounds.len() / 120).max(1);
        for &at in bounds.iter().step_by(step) {
            parse(&src[..at]);
            parse(&src[at..]);
            n += 2;
        }
    }
    eprintln!("{n} truncations parsed");
}
