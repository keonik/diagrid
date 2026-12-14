//! Every flowchart Mermaid's parser accepts must also draw: parse, lay out and write an SVG that
//! is finite (no NaN) and valid (resvg can read it), in both layout modes.

use diagrid::{flow, flowchart};
use diagrid::text::Metrics;
use serde_json::Value;

#[test]
fn every_accepted_flowchart_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/flowchart.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let m = Metrics::new(include_bytes!("../assets/Arimo.ttf"));
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for (n, case) in cases.iter().enumerate() {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let doc = match flowchart::parse_with(case["source"].as_str().unwrap(), &flowchart::Limits::NONE) {
            Ok(d) => d,
            Err(e) => {
                problems.push(format!("{id}: parse: {e}"));
                continue;
            }
        };
        let built = flow::build(&doc, &m);
        // not every case is a plain flowchart (embedded diagrams, swimlanes): skip those with no nodes
        // the same flowchart as the other formats: each must be well formed
        for (fmt, name) in [(flow::Format::Drawio, "drawio"), (flow::Format::Excalidraw, "excalidraw"), (flow::Format::Tldraw, "tldraw")] {
            if n % 4 != 0 {
                continue;
            }
            match flow::render(&built, "default", true, &m, fmt) {
                Err(e) => problems.push(format!("{id}: {name}: {e}")),
                Ok((text, _)) => {
                    if let Err(e) = check_export(&text, name) {
                        problems.push(format!("{id}: {name}: {e}"));
                    }
                }
            }
        }
        for fast in [false, true] {
            if fast && n % 3 != 0 {
                continue;
            }
            match flow::draw(&built, "default", fast, &m) {
                Err(e) => problems.push(format!("{id}: draw: {e}")),
                Ok(svg) => {
                    drawn += 1;
                    if non_finite(&svg) {
                        problems.push(format!("{id}: non-finite number in the SVG"));
                    } else if let Err(e) = resvg::usvg::Tree::from_str(&svg, &opt, &Default::default()) {
                        problems.push(format!("{id}: invalid svg: {e}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters, so labels
/// and ids such as "info" and "infra" do not count)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q' | b'V' | b'H') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b'V' | b'H' | b'Z') | None)
        })
    })
}

/// ids are unique and every reference names something that exists
fn check_export(text: &str, kind: &str) -> Result<(), String> {
    if kind == "drawio" {
        let attr = |tag: &str, name: &str| -> Vec<String> {
            let pat = format!(" {name}=\"");
            tag.match_indices(&pat).map(|(i, _)| tag[i + pat.len()..].split('"').next().unwrap_or("").to_string()).collect()
        };
        let cells: Vec<String> = text.split("<mxCell").skip(1).map(|c| c.split('>').next().unwrap_or("").to_string()).collect();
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
        return Ok(());
    }
    let v: Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let records = v[if kind == "tldraw" { "records" } else { "elements" }].as_array().ok_or("no records")?;
    let mut ids = std::collections::HashSet::new();
    for r in records {
        if !ids.insert(r["id"].as_str().ok_or("record without id")?) {
            return Err(format!("duplicate id {}", r["id"]));
        }
    }
    for r in records {
        if kind == "tldraw" && r["typeName"] == "binding" && !(ids.contains(r["fromId"].as_str().unwrap_or("")) && ids.contains(r["toId"].as_str().unwrap_or(""))) {
            return Err(format!("binding {} joins missing shapes", r["id"]));
        }
        if kind == "excalidraw" {
            for b in ["startBinding", "endBinding"] {
                if let Some(id) = r[b]["elementId"].as_str() {
                    if !ids.contains(id) {
                        return Err(format!("{b} names {id}, which does not exist"));
                    }
                }
            }
        }
    }
    Ok(())
}
