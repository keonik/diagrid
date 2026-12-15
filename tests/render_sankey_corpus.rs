//! Every sankey diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN), valid (resvg can read it) and inside its viewBox, in several themes;
//! and absurd inputs must neither panic nor overflow.

mod flows_common;

use serde_json::Value;

const THEMES: [&str; 4] = ["default", "dark", "forest", "midnight"];

#[test]
fn every_accepted_sankey_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/sankey.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = flows_common::options();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (k, theme) in THEMES.iter().enumerate() {
            match diagrid::sankey::render(src, theme, k % 2 == 1) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    for p in flows_common::problems(&r.svg, &opt, 1.0) {
                        problems.push(format!("{id} [{theme}]: {p}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn absurd_inputs_do_not_panic() {
    let opt = flows_common::options();
    let mut srcs: Vec<String> = vec![
        "sankey\na,b,1".into(),
        "sankey\na,b,0".into(),
        "sankey\na,b,1e308\nb,c,1e308\nb,d,1e308".into(),
        "sankey\na,b,1e-320".into(),
        "sankey\na,b,1\na,b,2\na,b,3".into(),
        "sankey\n\" \",b,1".into(),
        "sankey\n\"a\nb\nc\",d,1".into(),
        "---\nconfig:\n  sankey:\n    width: 0\n    height: 0\n---\nsankey\na,b,1".into(),
        "---\nconfig:\n  sankey:\n    width: 1e300\n    height: -5\n    nodeWidth: 99999999\n    nodePadding: 1e30\n    nodeAlignment: nope\n    linkColor: 12\n    nodeColors: 5\n---\nsankey\na,b,1\nb,c,2".into(),
        "---\nconfig:\n  sankey:\n    linkColor: '#f00'\n    nodeColors:\n      a: '#0f0'\n    labelStyle: outlined\n    showValues: false\n    prefix: '$'\n    suffix: ' k'\n    nodeAlignment: center\n---\nsankey\na,b,1\nb,c,2".into(),
    ];
    // a long chain, a wide fan, a dense bipartite graph
    srcs.push(std::iter::once("sankey".to_string()).chain((0..3000).map(|i| format!("n{i},n{},1", i + 1))).collect::<Vec<_>>().join("\n"));
    srcs.push(std::iter::once("sankey".to_string()).chain((0..4000).map(|i| format!("hub,n{i},{}", i % 7))).collect::<Vec<_>>().join("\n"));
    srcs.push(std::iter::once("sankey".to_string()).chain((0..60).flat_map(|i| (0..60).map(move |j| format!("a{i},b{j},{}", (i * j) % 5 + 1)))).collect::<Vec<_>>().join("\n"));
    for (k, src) in srcs.iter().enumerate() {
        for theme in THEMES {
            let r = diagrid::sankey::render(src, theme, false).unwrap_or_else(|e| panic!("case {k}: {e}"));
            let p = flows_common::problems(&r.svg, &opt, 1.0);
            assert!(p.is_empty(), "case {k} [{theme}]: {p:?}");
        }
    }
}

#[test]
fn empty_and_broken_input_is_an_error_not_a_panic() {
    for src in ["", "sankey", "sankey\n", "x", "sankey\na,b", "sankey\na,b,1\nb,a,1"] {
        assert!(diagrid::sankey::render(src, "default", false).is_err(), "{src:?}");
    }
}
