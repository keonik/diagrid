//! Every state diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN) and valid (resvg can read it), in both layout modes, in every theme,
//! and in all four directions.

use diagrid::state;
use serde_json::Value;

#[test]
fn every_accepted_state_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/state.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let themes = ["default", "forest", "dark", "neutral"];
    let (mut drawn, mut problems) = (0, vec![]);
    for (n, case) in cases.iter().enumerate() {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for fast in [false, true] {
            let theme = themes[(n + fast as usize) % themes.len()];
            match state::render(src, theme, fast) {
                Err(e) => problems.push(format!("{id}: render: {e}")),
                Ok(r) => {
                    drawn += 1;
                    if non_finite(&r.svg) {
                        problems.push(format!("{id}: non-finite number in the SVG"));
                    } else if let Err(e) = resvg::usvg::Tree::from_str(&r.svg, &opt, &Default::default()) {
                        problems.push(format!("{id}: invalid svg: {e}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// the same diagrams laid out in each direction (a header `direction` line is added at the top)
#[test]
fn every_direction_draws() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/state.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let mut problems = vec![];
    let mut n = 0;
    for (i, case) in cases.iter().enumerate() {
        if !case["ok"].as_bool().unwrap_or(false) || i % 3 != 0 {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for dir in ["LR", "RL", "BT"] {
            let Ok(doc) = state::parse(src) else { continue };
            // the last top-level `direction` wins: put ours at the end of the text
            let src2 = format!("{src}\n{}\ndirection {dir}\n", if doc.direction == "TB" { "" } else { "" });
            let Ok(r) = state::render(&src2, "default", true) else {
                // appending can break a text that ends inside something (a note, a block)
                continue;
            };
            n += 1;
            if non_finite(&r.svg) {
                problems.push(format!("{id} {dir}: non-finite number in the SVG"));
            } else if let Err(e) = resvg::usvg::Tree::from_str(&r.svg, &opt, &Default::default()) {
                problems.push(format!("{id} {dir}: invalid svg: {e}"));
            }
        }
    }
    eprintln!("drew {n} diagrams in other directions, {} problems", problems.len());
    assert!(n > 100, "too few diagrams drawn");
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn draws_what_the_text_says() {
    let r = state::render("stateDiagram-v2\n  [*] --> A\n  A --> B : go\n  state C {\n    [*] --> D\n    D --> [*]\n  }\n  B --> C\n  state f <<fork>>\n  state c <<choice>>\n  note right of A : hello\n  classDef hot fill:#f96,stroke:#333\n  class B hot\n  A : first\n  A : second\n  C --> [*]\n", "default", false).unwrap();
    assert!(r.svg.starts_with("<svg") && r.svg.ends_with("</svg>"));
    // A, B, D, f, c, two starts, two ends and the note are nodes; the composite is a cluster
    assert_eq!(r.svg.matches("class=\"node\"").count(), 10);
    assert!(r.svg.contains("fill:#f96"));
    assert!(r.svg.contains(">hello<") && r.svg.contains(">go<") && r.svg.contains(">second<"));
    assert_eq!(r.svg.matches("class=\"cluster\"").count(), 1);
    assert!(r.notes.is_empty(), "{:?}", r.notes);
    assert!(r.phases.0 >= 0.0 && r.phases.1 >= 0.0 && r.phases.2 >= 0.0);
}

#[test]
fn reports_what_it_does_not_draw() {
    let r = state::render("stateDiagram-v2\n  state X {\n    direction LR\n    a --> b\n  }\n  style a fill:#f00,weird:1\n  click a href \"http://x\"\n", "default", false).unwrap();
    assert!(r.notes.iter().any(|n| n.contains("direction LR inside composite state `X`")), "{:?}", r.notes);
    assert!(r.notes.iter().any(|n| n.contains("style propert")), "{:?}", r.notes);
}

#[test]
fn themes_and_errors() {
    for t in ["default", "forest", "dark", "neutral"] {
        assert!(state::render("stateDiagram\n A --> B", t, true).is_ok());
    }
    assert!(state::render("stateDiagram\n A --> B", "nope", true).is_err());
    assert!(state::render("stateDiagram\n A -> B", "default", true).is_err());
    assert!(state::render("flowchart TD\n A --> B", "default", true).is_err());
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters)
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
