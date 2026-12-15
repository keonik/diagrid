//! Every yaml diagram Mermaid's parser accepts must also draw, in every theme, as a valid and
//! finite SVG that stays inside its viewBox; absurd inputs must not panic.

mod misc_common;

use serde_json::Value;

const THEMES: [&str; 6] = ["default", "dark", "forest", "neutral", "midnight", "mono"];

#[test]
fn every_accepted_yaml_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/yaml.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::yamldiagram::render(src, theme, false) {
                Err(e) => problems.push(format!("{id} ({theme}): {e}")),
                Ok(r) => {
                    drawn += 1;
                    if let Some(p) = misc_common::check_svg(&r.svg) {
                        problems.push(format!("{id} ({theme}): {p}"));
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
    let flat = format!("yaml\n{}", (0..20_000).map(|i| format!("k{i}: {i}")).collect::<Vec<_>>().join("\n"));
    let wide = format!("yaml\n{}", (0..5_000).map(|i| format!("- a:\n    b: {i}")).collect::<Vec<_>>().join("\n"));
    let flow_deep = format!("yaml\n{}1{}", "[".repeat(60), "]".repeat(60));
    let flow_deeper = format!("yaml\n{}1{}", "[".repeat(70), "]".repeat(70));
    let block_deep = format!("yaml\n{}", (0..60).map(|i| format!("{}a{i}:", "  ".repeat(i))).collect::<Vec<_>>().join("\n"));
    let long = format!("yaml\ns: {}", "word ".repeat(9_000));
    let unbroken = format!("yaml\ns: \"{}\"", "W".repeat(40_000));
    let aliases = format!("yaml\nbase: &b\n  x: 1\n{}", (0..3_000).map(|i| format!("r{i}: *b")).collect::<Vec<_>>().join("\n"));
    let cycle = "yaml\na: &a\n  b: *a\nc: &c [*c]";
    let anchors_only = "yaml\n&a\n";
    for src in ["", "yaml", "yaml\na: 1", "yaml\n[]", "yaml\n{}", "yaml\n- 1", "yaml\n\"x\"", "yaml\nnull", "yaml\n- []", "yaml\n- {}", "yaml\n\"\": \"\"", &flat, &wide, &flow_deep, &flow_deeper, &block_deep, &long, &unbroken, &aliases, cycle, anchors_only, "yaml\na: \"\\u0000\\t\"", "yaml\ndirection TB\n- 1", "yaml\na: &x 1\nb: *x\nc: &y\nd: *y", "yaml\nk: |\n  a\n\n  b\n\n\n", "yaml\nk: >+\n  a\n\n"] {
        for theme in ["default", "dark"] {
            if let Ok(r) = diagrid::yamldiagram::render(src, theme, false) {
                if let Some(p) = misc_common::check_svg(&r.svg) {
                    panic!("{p}");
                }
            }
        }
    }
}

#[test]
fn every_direction_and_fold_draws() {
    let doc = "a: &a\n  b:\n    c:\n      d: 1\n  e: [{x: 1}, {x: 2}]\n  f: []\n  g: *a\ng:\n  - [1]\n  - [2, [3]]\nh: *a\ni: |\n  x\n  y";
    for dir in ["LR", "RL", "TB", "BT", "TD"] {
        for extra in ["", "a@{ view: collapsed }", "a.e[0]@{ view: collapsed }", "a.b@{ view: collapsed }\ng@{ view: expanded }", "class a hot\nclassDef hot fill:#fff5ad,stroke:#ca8a04", "style a.e[1].x fill:#0f0,stroke:#f00,stroke-width:3px"] {
            let src = format!("---\ntitle: T\nconfig:\n  json:\n    collapseDepth: 1\n---\nyaml\ndirection {dir}\n{extra}\n{doc}");
            let r = diagrid::yamldiagram::render(&src, "default", false).unwrap_or_else(|e| panic!("{src}: {e}"));
            if let Some(p) = misc_common::check_svg(&r.svg) {
                panic!("{dir} {extra}: {p}");
            }
        }
    }
}
