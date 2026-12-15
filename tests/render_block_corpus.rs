//! Every block diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN), valid (resvg can read it) and inside its viewBox, in several themes;
//! and absurd inputs must neither panic nor overflow.

mod flows_common;

use serde_json::Value;

const THEMES: [&str; 4] = ["default", "dark", "forest", "midnight"];

#[test]
fn every_accepted_block_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/block.json")).unwrap();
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
            match diagrid::block::render(src, theme, k % 2 == 1) {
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
        "block-beta\n  a".into(),
        "block-beta\n  a --> a".into(),
        "block-beta\n  a[\"x\"]:1000 b".into(),
        "block-beta\n  columns 1\n  a b c".into(),
        "block-beta\n  columns 1000\n  a b c".into(),
        "block-beta\n  space:100000".into(),
        "block-beta\n  a[\"line one<br>line two<br>three\"] b<[\"long arrow label text\"]>(x, y, up, down)".into(),
        "block-beta\n  a<[\"x\"]>(right) b<[\"x\"]>(left) c<[\"x\"]>(up) d<[\"x\"]>(down) e<[\"x\"]>(x) f<[\"x\"]>(y) g<[\"x\"]>(right,up) h<[\"x\"]>(left,down) i<[\"x\"]>(left,up,down)".into(),
        "block-beta\n  block:a\n   block:b\n    c\n   end\n  end\n  a --> c\n  c --> a\n  b -- \"t\" --> a".into(),
        "---\nconfig:\n  block:\n    padding: 1e9\n---\nblock-beta\n a b".into(),
        "---\nconfig:\n  block:\n    padding: 0\n---\nblock-beta\n columns 2\n a b\n block:g\n c\n end".into(),
        "block-beta\n  a\n  b\n  a --- b\n  a --x b\n  a --o b\n  a <--> b\n  a ==> b\n  a -.-> b\n  b -- \"x\" --> a".into(),
        "block-beta\n  a(((\"d\"))) b[(\"c\")] c[[\"s\"]] d{{\"h\"}} e{\"x\"} f>\"o\"] g[/\"l\"/] h[\\\"l\"\\] i[/\"t\"\\] j[\\\"i\"/]\n  classDef k fill:#f96,color:#fff,stroke:#333,stroke-width:4px,stroke-dasharray: 5\n  class a,b k\n  style c fill:#0f0,bad:x".into(),
    ];
    // a deep nest, a long row, a wide fan of edges
    let mut deep = String::from("block-beta\n");
    for i in 0..90 { deep.push_str(&format!("block:n{i}\n")); }
    deep.push_str("leaf\n");
    for _ in 0..90 { deep.push_str("end\n"); }
    srcs.push(deep);
    srcs.push(std::iter::once("block-beta".to_string()).chain((0..3000).map(|i| format!("b{i}"))).collect::<Vec<_>>().join("\n"));
    srcs.push(std::iter::once("block-beta\ncolumns 20".to_string()).chain((0..2000).map(|i| format!("b{i} --> b{}", (i * 7 + 1) % 2000))).collect::<Vec<_>>().join("\n"));
    for (k, src) in srcs.iter().enumerate() {
        for theme in THEMES {
            let r = diagrid::block::render(src, theme, false).unwrap_or_else(|e| panic!("case {k}: {e}"));
            let p = flows_common::problems(&r.svg, &opt, 1.0);
            assert!(p.is_empty(), "case {k} [{theme}]: {p:?}");
        }
    }
}

#[test]
fn empty_and_broken_input_is_an_error_not_a_panic() {
    for src in ["", "x", "block-beta", "block-beta\n end", "block-beta\n a[\"x"] {
        assert!(diagrid::block::render(src, "default", false).is_err(), "{src:?}");
    }
}
