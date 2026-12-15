//! Conformance with Mermaid's Wardley map parser, on Mermaid's own test corpus.
//!
//! `tests/corpus/wardley.json` holds every case (Mermaid's conformance corpus and recovery set,
//! its e2e fixtures, its dev diagrams and the docs' examples) with what Mermaid 13's parser
//! makes of it: rejected (with the code and line of every error it reports), or the model and
//! the codes of its warnings. This test parses each case with `diagrid`'s port and compares.
//! Regenerate the file with `scripts/mermaid_oracle_wardley.mjs` (see `tests/corpus/NOTICE.md`).

use serde_json::Value;

use diagrid::wardley;

fn load() -> Vec<Value> {
    // DIAGRID_CORPUS points the same comparison at another oracle dump (differential fuzzing)
    let path = std::env::var("DIAGRID_CORPUS").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/wardley.json").to_string());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("corpus parses")
}

/// cases where the two parsers differ on purpose: id -> why. Keep this short.
fn divergences() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/wardley-divergences.json")).unwrap_or_else(|_| "[]".into());
    let v: Vec<Value> = serde_json::from_str(&text).expect("wardley-divergences.json parses");
    v.iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string())).collect()
}

#[test]
fn matches_mermaid_on_the_whole_corpus() {
    let cases = load();
    let known = divergences();
    let mut failures = vec![];
    let mut checked = 0;
    let (mut accepted, mut rejected, mut recovered) = (0, 0, 0);
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        if known.iter().any(|(k, _)| k == id) {
            continue;
        }
        checked += 1;
        let source = case["source"].as_str().unwrap();
        let ours = wardley::parse(source);
        if case["ok"].as_bool().unwrap() {
            accepted += 1;
            match ours {
                Err(e) => failures.push(format!("{id}: Mermaid accepts this, we reject it ({e})")),
                Ok(doc) => {
                    let got = serde_json::to_value(&doc).unwrap();
                    if got != case["model"] {
                        failures.push(format!("{id}: models differ\n   ours:     {}\n   mermaid:  {}", trunc(&got), trunc(&case["model"])));
                    }
                    let codes: Vec<&str> = doc.warnings.iter().map(|w| w.code).collect();
                    let want: Vec<&str> = case["warnings"].as_array().map(|a| a.iter().map(|c| c.as_str().unwrap()).collect()).unwrap_or_default();
                    if codes != want {
                        failures.push(format!("{id}: warnings differ\n   ours:     {codes:?}\n   mermaid:  {want:?}"));
                    }
                }
            }
        } else {
            rejected += 1;
            if ours.is_ok() {
                failures.push(format!("{id}: Mermaid rejects this ({}), we accept it", case["error"].as_str().unwrap_or("")));
                continue;
            }
            // Mermaid recovers and reports every error: the same codes on the same lines
            if let Some(want) = case["diagnostics"].as_array().filter(|a| !a.is_empty()) {
                recovered += 1;
                let want: Vec<(String, u64)> = want.iter().map(|d| (d[0].as_str().unwrap().to_string(), d[1].as_u64().unwrap())).collect();
                match wardley::parse_recovering(source, &wardley::Limits::MERMAID) {
                    Err(e) => failures.push(format!("{id}: we reject the text outright ({e}); Mermaid reports {want:?}")),
                    Ok(r) => {
                        let got: Vec<(String, u64)> = r.errors.iter().map(|d| (d.code.to_string(), d.line as u64)).collect();
                        if got != want {
                            failures.push(format!("{id}: errors differ\n   ours:     {got:?}\n   mermaid:  {want:?}"));
                        }
                        if let Some(keeps) = case["keeps"].as_array() {
                            for k in keeps {
                                let k = k.as_str().unwrap();
                                if !r.doc.nodes.iter().any(|n| n.id == k) {
                                    failures.push(format!("{id}: node {k} did not survive recovery"));
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!("checked {checked} cases ({accepted} accepted, {rejected} rejected by Mermaid, {recovered} with their errors compared), {} diverge on purpose, {} fail", known.len(), failures.len());
    if !failures.is_empty() {
        let shown: Vec<_> = failures.iter().take(std::env::var("DIAGRID_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(40)).cloned().collect();
        panic!("{} of {checked} cases differ from Mermaid:\n{}", failures.len(), shown.join("\n"));
    }
}

fn trunc(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 900 { format!("{}…", &s[..s.char_indices().nth(900).map_or(s.len(), |(i, _)| i)]) } else { s }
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
            let _ = wardley::parse(&src[..at]);
            let _ = wardley::parse(&src[at..]);
            n += 2;
        }
    }
    eprintln!("{n} truncations parsed");
}
