//! The sankey layout against Mermaid 13's own: every accepted corpus case is drawn by Mermaid
//! (`scripts/mermaid_layout_sankey.mjs` writes `tests/corpus/sankey-layout.json`) and each node
//! box and link breadth of ours must match what its SVG says, to the two decimals it prints.

use serde_json::Value;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 0.0101
}

#[test]
fn layout_equals_d3_sankey_as_mermaid_draws_it() {
    // DIAGRID_LAYOUT points the same comparison at another dump (random graphs)
    let path = std::env::var("DIAGRID_LAYOUT").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/sankey-layout.json").to_string());
    let text = std::fs::read_to_string(path).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let mut problems = vec![];
    for c in &cases {
        let id = c["id"].as_str().unwrap();
        let (nodes, links) = match diagrid::sankey::layout_boxes(c["source"].as_str().unwrap()) {
            Ok(x) => x,
            Err(e) => {
                problems.push(format!("{id}: {e}"));
                continue;
            }
        };
        let want_nodes = c["nodes"].as_array().unwrap();
        let want_links = c["links"].as_array().unwrap();
        if nodes.len() != want_nodes.len() || links.len() != want_links.len() {
            problems.push(format!("{id}: {} nodes and {} links, Mermaid draws {} and {}", nodes.len(), links.len(), want_nodes.len(), want_links.len()));
            continue;
        }
        for (i, (got, want)) in nodes.iter().zip(want_nodes).enumerate() {
            let w: Vec<f64> = want.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            if !got.iter().zip(&w).all(|(a, b)| close(*a, *b)) {
                problems.push(format!("{id}: node {i} is {got:?}, Mermaid {w:?}"));
                break;
            }
        }
        for (i, (got, want)) in links.iter().zip(want_links).enumerate() {
            let w: Vec<f64> = want.as_array().unwrap().iter().map(|v| v.as_f64().unwrap()).collect();
            if !got.iter().zip(&w).all(|(a, b)| close(*a, *b)) {
                problems.push(format!("{id}: link {i} is {got:?}, Mermaid {w:?}"));
                break;
            }
        }
    }
    eprintln!("compared {} layouts, {} differ", cases.len(), problems.len());
    assert!(problems.is_empty(), "{} layouts differ:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}
