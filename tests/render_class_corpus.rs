//! Every class diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN) and valid (resvg can read it), in both layout modes.

use serde_json::Value;

#[test]
fn every_accepted_class_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/class.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (fast, theme) in [(false, "default"), (true, "dark")] {
            match diagrid::class::render(src, theme, fast) {
                Err(e) => problems.push(format!("{id}: {e}")),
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
