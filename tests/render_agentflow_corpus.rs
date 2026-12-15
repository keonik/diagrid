//! Every agentflow Mermaid's parser accepts must also draw: parse, lay out and write an SVG that
//! is finite (no NaN), valid (resvg can read it) and has everything inside its viewBox, under
//! several themes and both layout modes. Absurd inputs must not panic or overflow.

use serde_json::Value;

fn check(id: &str, svg: &str, opt: &resvg::usvg::Options, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    match resvg::usvg::Tree::from_str(svg, opt, &Default::default()) {
        Err(e) => problems.push(format!("{id}: invalid svg: {e}")),
        Ok(tree) => {
            let size = tree.size();
            // the background rectangle is the whole canvas; everything else must lie inside it
            let Some(body) = tree.root().children().get(1) else { return };
            let Some(b) = body.abs_stroke_bounding_box() else { return };
            if b.left() < -1.0 || b.top() < -1.0 || b.right() > size.width() + 1.0 || b.bottom() > size.height() + 1.0 {
                problems.push(format!("{id}: drawing {:.1},{:.1} to {:.1},{:.1} leaves the {}x{} canvas", b.left(), b.top(), b.right(), b.bottom(), size.width(), size.height()));
            }
        }
    }
}

#[test]
fn every_accepted_agentflow_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/agentflow.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (fast, theme) in [(false, "default"), (true, "dark"), (false, "forest"), (true, "neutral")] {
            match diagrid::agentflow::render(src, theme, fast) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => {
                    drawn += 1;
                    check(id, &r.svg, &opt, &mut problems);
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn absurd_inputs_draw_or_fail_cleanly() {
    let opt = resvg::usvg::Options::default();
    let mut problems = vec![];
    let mut cases: Vec<(String, String)> = vec![
        ("header only".into(), "agentflow".into()),
        ("header and direction".into(), "agentflow LR\n".into()),
        ("one node".into(), "agentflow\n  a".into()),
        ("self loop".into(), "agentflow\n  a --> a".into()),
        ("empty flow".into(), "agentflow\n  flow f\n  end\n  f --> g".into()),
        ("edge to its own frame".into(), "agentflow\n  flow f\n    a\n  end\n  a --> f\n  f --> a".into()),
        ("edge between nested frames".into(), "agentflow\n  flow o\n    flow i\n      a\n    end\n    b\n  end\n  o --> i\n  i --> o\n  i --> b".into()),
        ("collapsed".into(), "agentflow\n  flow f@{ view: collapsed }\n    a --> b\n  end\n  f --> f\n  c --> f".into()),
        ("long word".into(), format!("agentflow\n  a[\"{}\"] --> b", "w".repeat(3000))),
        ("long label".into(), format!("agentflow\n  a[\"{}\"] -- {} --> b", "word ".repeat(400), "edge ".repeat(100))),
        ("unicode".into(), "agentflow RL\n  a[\"日本語 😀 é\"] --> b[\"<b>x</b>&amp;\"]".into()),
        ("styled".into(), "agentflow BT\n  a --> b\n  style a fill:#f00,stroke:#0f0,stroke-width:3px,color:#fff,stroke-dasharray:4\n  linkStyle 0 stroke:#00f,stroke-width:4px\n  classDef default fill:#eee\n  accTitle: t\n  accDescr: d".into()),
        ("many edges between a pair".into(), format!("agentflow\n{}", "  a --> b\n".repeat(200))),
        ("fan".into(), format!("agentflow\n  r --> {}", (0..300).map(|i| format!("n{i}")).collect::<Vec<_>>().join(" & "))),
    ];
    // a long chain, a wide fan, deep nesting
    cases.push(("chain".into(), format!("agentflow\n{}", (0..3000).map(|i| format!("  n{i} --> n{}\n", i + 1)).collect::<String>())));
    let mut deep = String::from("agentflow\n");
    for i in 0..90 {
        deep.push_str(&format!("{}flow f{i}\n", " ".repeat(i)));
    }
    deep.push_str("leaf\n");
    for i in (0..90).rev() {
        deep.push_str(&format!("{}end\n", " ".repeat(i)));
    }
    cases.push(("nesting".into(), deep));
    for (name, src) in &cases {
        for (fast, theme) in [(false, "default"), (true, "dark")] {
            match diagrid::agentflow::render(src, theme, fast) {
                Err(e) => problems.push(format!("{name}: {e}")),
                Ok(r) => check(name, &r.svg, &opt, &mut problems),
            }
        }
    }
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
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
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q' | b'V' | b'H' | b'A') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b'V' | b'H' | b'Z' | b'A') | None)
        })
    })
}
