//! Conformance with Mermaid's railroad diagram parsers (IR, EBNF, ABNF and PEG notations), on
//! Mermaid's own test corpus.
//!
//! `tests/corpus/railroad.json` holds every case (Mermaid's conformance corpus with its recovery
//! set, its e2e fixtures, its dev diagrams and the docs' examples) with what Mermaid 13's parser
//! makes of it: the model, or the rejection with every error's code and line. This test parses
//! each case with `diagrid`'s port and compares accept or reject, the model, and, for a
//! rejection, the codes and lines of the errors and the rules read around them. Regenerate the
//! file with `scripts/mermaid_oracle_railroad.mjs` (see `tests/corpus/NOTICE.md`).

use serde_json::Value;

use diagrid::railroad;

fn load() -> Vec<Value> {
    // DIAGRID_CORPUS points the same comparison at another oracle dump (differential fuzzing)
    let path = std::env::var("DIAGRID_CORPUS").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/railroad.json").to_string());
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("corpus parses")
}

/// cases where the two parsers differ on purpose: id -> why. Keep this short.
fn divergences() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/railroad-divergences.json")).unwrap_or_else(|_| "[]".into());
    let v: Vec<Value> = serde_json::from_str(&text).expect("railroad-divergences.json parses");
    v.iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string())).collect()
}

#[test]
fn matches_mermaid_on_the_whole_corpus() {
    let cases = load();
    let known = divergences();
    let mut failures = vec![];
    let mut checked = 0;
    let (mut accepted, mut rejected, mut diagnosed) = (0, 0, 0);
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        if known.iter().any(|(k, _)| k == id) {
            continue;
        }
        checked += 1;
        let source = case["source"].as_str().unwrap();
        let ours = railroad::parse(source);
        if case["ok"].as_bool().unwrap() {
            accepted += 1;
            match ours {
                Err(e) => failures.push(format!("{id}: Mermaid accepts this, we reject it ({e})")),
                Ok(doc) => {
                    let got = serde_json::to_value(&doc).unwrap();
                    if got != case["model"] {
                        failures.push(format!("{id}: models differ\n   ours:     {}\n   mermaid:  {}", trunc(&got), trunc(&case["model"])));
                    }
                }
            }
        } else {
            rejected += 1;
            if ours.is_ok() {
                failures.push(format!("{id}: Mermaid rejects this ({}), we accept it", case["error"].as_str().unwrap_or("")));
                continue;
            }
            let Some(expected) = case.get("errors") else { continue };
            let want: Vec<(String, u64)> = expected.as_array().unwrap().iter().map(|e| (e[0].as_str().unwrap().to_string(), e[1].as_u64().unwrap())).collect();
            // a text Mermaid does not detect as a railroad diagram has no diagnostics to compare,
            // and the codes of the front matter's and the directives' own errors are not ported
            const PORTED: [&str; 5] = ["UNEXPECTED", "UNEXPECTED_CHARACTER", "UNCLOSED_STRING", "UNCLOSED_COMMENT", "DEPTH_LIMIT"];
            if want.is_empty() || want.iter().any(|(c, _)| !PORTED.contains(&c.as_str())) {
                continue;
            }
            diagnosed += 1;
            let got = railroad::parse_recovering(source, &railroad::Limits::MERMAID);
            // the front matter's own errors are one `FRONT_MATTER` error here
            if got.errors.first().is_some_and(|e| e.code == "FRONT_MATTER") {
                continue;
            }
            let have: Vec<(String, u64)> = got.errors.iter().map(|d| (d.code.to_string(), d.line as u64)).collect();
            if have != want {
                failures.push(format!("{id}: errors differ\n   ours:     {have:?}\n   mermaid:  {want:?}"));
            }
            if let Some(keeps) = case.get("keeps").and_then(|k| k.as_array()) {
                let names: Vec<&str> = got.document.iter().flat_map(|d| d.rules.iter().map(|r| r.name.as_str())).collect();
                for k in keeps {
                    if !names.contains(&k.as_str().unwrap()) {
                        failures.push(format!("{id}: the rule {k} is lost to recovery (kept: {names:?})"));
                    }
                }
            }
        }
    }
    eprintln!("checked {checked} cases ({accepted} accepted, {rejected} rejected by Mermaid, {diagnosed} with their errors compared), {} diverge on purpose, {} fail", known.len(), failures.len());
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
            let _ = railroad::parse_recovering(&src[..at], &railroad::Limits::MERMAID);
            let _ = railroad::parse_recovering(&src[at..], &railroad::Limits::MERMAID);
            n += 2;
        }
    }
    eprintln!("{n} truncations parsed");
}
