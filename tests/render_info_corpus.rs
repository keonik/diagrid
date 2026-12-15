//! Every info diagram Mermaid's parser accepts must also draw, in every theme, as a valid and
//! finite SVG that stays inside its viewBox; absurd inputs must not panic.

mod misc_common;

use serde_json::Value;

const THEMES: [&str; 6] = ["default", "dark", "forest", "neutral", "midnight", "mono"];

#[test]
fn every_accepted_info_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/info.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::info::render(src, theme, false) {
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
    let many = format!("info\n{}", "title x\n".repeat(50_000));
    let long = format!("info\naccDescr {{ {} }}", "word ".repeat(20_000));
    for src in ["", "info", "\n\n\n", &many, &long, &"info ".repeat(10_000), &"%%".repeat(100_000), "info\u{0}\u{ffff}", "---\n---\ninfo"] {
        let _ = diagrid::info::render(src, "default", false);
    }
}
