//! Every json diagram Mermaid's parser accepts must also draw, in every theme, as a valid and
//! finite SVG that stays inside its viewBox; absurd inputs must not panic.

mod misc_common;

use serde_json::Value;

const THEMES: [&str; 6] = ["default", "dark", "forest", "neutral", "midnight", "mono"];

#[test]
fn every_accepted_json_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/jsondiagram.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::jsondiagram::render(src, theme, false) {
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
    let flat = format!("json\n{{{}}}", (0..20_000).map(|i| format!("\"k{i}\": {i}")).collect::<Vec<_>>().join(","));
    let wide = format!("json\n[{}]", (0..5_000).map(|i| format!("{{\"a\": {{\"b\": {i}}}}}")).collect::<Vec<_>>().join(","));
    let deep = format!("json\n{}1{}", "[".repeat(250), "]".repeat(250));
    let deeper = format!("json\n{}1{}", "[".repeat(300), "]".repeat(300));
    let deep_obj = format!("json\n{}1{}", "{\"a\":".repeat(200), "}".repeat(200));
    let long = format!("json\n{{\"s\": \"{}\"}}", "word ".repeat(9_000));
    let unbroken = format!("json\n{{\"s\": \"{}\"}}", "W".repeat(40_000));
    for src in ["", "json", "json\n{}", "json\n[]", "json\n1", "json\n\"x\"", "json\nnull", "json\n[[]]", "json\n[{}]", "json\n{\"\": \"\"}", &flat, &wide, &deep, &deeper, &deep_obj, &long, &unbroken, "json\n{\"a\":\"\\u0000\\t\"}", "json\ndirection TB\n[1]"] {
        for theme in ["default", "dark"] {
            if let Ok(r) = diagrid::jsondiagram::render(src, theme, false) {
                if let Some(p) = misc_common::check_svg(&r.svg) {
                    panic!("{p}");
                }
            }
        }
    }
}

#[test]
fn every_direction_and_fold_draws() {
    let doc = r#"{"a": {"b": {"c": {"d": 1}}, "e": [{"x": 1}, {"x": 2}], "f": []}, "g": [[1], [2, [3]]]}"#;
    for dir in ["LR", "RL", "TB", "BT", "TD"] {
        for extra in ["", "a@{ view: collapsed }", "a.e[0]@{ view: collapsed }", "a.b@{ view: collapsed }\ng@{ view: expanded }", "class a hot\nclassDef hot fill:#fff5ad,stroke:#ca8a04", "style a.e[1].x fill:#0f0,stroke:#f00,stroke-width:3px"] {
            let src = format!("---\ntitle: T\nconfig:\n  json:\n    collapseDepth: 1\n---\njson\ndirection {dir}\n{extra}\n{doc}");
            let r = diagrid::jsondiagram::render(&src, "default", false).unwrap_or_else(|e| panic!("{src}: {e}"));
            if let Some(p) = misc_common::check_svg(&r.svg) {
                panic!("{dir} {extra}: {p}");
            }
        }
    }
}
