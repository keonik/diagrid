//! Every zenuml diagram Mermaid's parser accepts must also draw, in every theme, as a valid and
//! finite SVG that stays inside its viewBox; absurd inputs must not panic.

mod misc_common;

use serde_json::Value;

const THEMES: [&str; 6] = ["default", "dark", "forest", "neutral", "midnight", "mono"];

#[test]
fn every_accepted_zenuml_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/zenuml.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::zenuml::render(src, theme, false) {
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
    let many = format!("zenuml\n{}", (0..3000).map(|i| format!("P{}.m{i}()", i % 40)).collect::<Vec<_>>().join("\n"));
    let deep = format!("zenuml\n{}A.x(){}", "A.m() {\n".repeat(90), "\n}".repeat(90));
    let frag = format!("zenuml\n{}A.x(){}", "if(c) {\n".repeat(60), "\n}".repeat(60));
    let long = format!("zenuml\nA->B: {}", "word ".repeat(5000));
    let comments = format!("zenuml\n// {}\nA.m()", "c ".repeat(3000));
    for src in ["", "zenuml", "zenuml\nA", "zenuml\nA.m()", "zenuml\n@Starter(A)\nA.m()", "zenuml\nA->B: x\n== d ==\nref(A,B) r", "zenuml\nA.m() { return x }", "zenuml\nx = new A()", "zenuml\n@Database D\n@Actor E\n@Boundary F\n@Control G\n@Entity H\n@Queue Q\n@Collections C\n@Cloud K\nD->E: a", "zenuml\nA 5000", &many, &deep, &frag, &long, &comments] {
        for theme in ["default", "dark"] {
            if let Ok(r) = diagrid::zenuml::render(src, theme, false) {
                if let Some(p) = misc_common::check_svg(&r.svg) {
                    panic!("{p}");
                }
            }
        }
    }
}
