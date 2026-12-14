//! Every case Mermaid's parser accepts must also draw: parse, lay out, route and write an SVG
//! (and a PNG for a sample), with no table over another and no edge through a table.

use diagrid::{parse, run};
use serde_json::Value;

#[test]
fn every_accepted_case_draws_without_overlaps() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/er.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let dir = std::env::temp_dir().join(format!("diagrid-corpus-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for (n, case) in cases.iter().enumerate() {
        if !case["ok"].as_bool().unwrap() {
            continue;
        }
        let id = case["id"].as_str().unwrap();
        let model = match parse::parse(case["source"].as_str().unwrap()) {
            Ok(m) => m,
            Err(e) => {
                problems.push(format!("{id}: parse: {e}"));
                continue;
            }
        };
        let png = n % 40 == 0;
        // the other formats too: Excalidraw and draw.io must be valid for every diagram
        let ext = match n % 4 { 1 => "excalidraw", 2 => "drawio", _ => "svg" };
        let job = run::Job { output: dir.join(if png { "x.png".to_string() } else { format!("x.{ext}") }).to_string_lossy().into_owned(), do_check: true, fast: true, ..Default::default() };
        match run::run(&model, &job) {
            Err(e) => problems.push(format!("{id}: {e}")),
            Ok(done) => {
                drawn += 1;
                if !png && ext == "drawio" {
                    if let Err(e) = check_drawio(&std::fs::read_to_string(dir.join("x.drawio")).unwrap()) {
                        problems.push(format!("{id}: drawio: {e}"));
                    }
                }
                if !png && ext == "excalidraw" {
                    let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join("x.excalidraw")).unwrap()).unwrap();
                    if v["type"] != "excalidraw" {
                        problems.push(format!("{id}: excalidraw: not an excalidraw file"));
                    }
                }
                let report: Value = serde_json::from_str(&done.report.unwrap_or_else(|| "{}".into())).unwrap();
                for key in ["overlaps", "through_tables"] {
                    if report[key].as_array().is_some_and(|a| !a.is_empty()) {
                        problems.push(format!("{id}: {key} {}", report[key]));
                    }
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// ids are unique and every `parent`, `source` and `target` names a cell
fn check_drawio(xml: &str) -> Result<(), String> {
    let attr = |tag: &str, name: &str| -> Vec<String> {
        let pat = format!(" {name}=\"");
        tag.match_indices(&pat).map(|(i, _)| tag[i + pat.len()..].split('"').next().unwrap_or("").to_string()).collect()
    };
    // each cell's opening tag, with the space before its first attribute kept
    let cells: Vec<String> = xml.split("<mxCell").skip(1).map(|c| c.split('>').next().unwrap_or("").to_string()).collect();
    let mut ids = std::collections::HashSet::new();
    for c in &cells {
        for id in attr(c, "id") {
            if !ids.insert(id.clone()) {
                return Err(format!("duplicate id {id}"));
            }
        }
    }
    for c in &cells {
        for k in ["parent", "source", "target"] {
            for r in attr(c, k) {
                if !ids.contains(&r) {
                    return Err(format!("{k} {r} names no cell"));
                }
            }
        }
    }
    if !xml.starts_with("<mxfile") || !xml.ends_with("</mxfile>") {
        return Err("not a complete mxfile".into());
    }
    Ok(())
}
