//! Every event model Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN), valid (resvg can read it) and keeps everything inside its viewBox,
//! in several themes; and absurd inputs must neither panic nor overflow.

use serde_json::Value;

fn check(id: &str, svg: &str, opt: &resvg::usvg::Options, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    match resvg::usvg::Tree::from_str(svg, opt, &Default::default()) {
        Err(e) => problems.push(format!("{id}: invalid svg: {e}")),
        Ok(tree) => {
            let vb = svg.split("viewBox=\"").nth(1).and_then(|r| r.split('"').next()).unwrap();
            let v: Vec<f32> = vb.split(' ').map(|n| n.parse().unwrap()).collect();
            // everything but the background rect (the first child) lies inside the viewBox
            for node in tree.root().children().iter().skip(1) {
                let Some(bb) = node.abs_bounding_box().into() else { continue };
                let bb: resvg::tiny_skia::Rect = bb;
                let eps = 0.5;
                if bb.left() < v[0] - eps || bb.top() < v[1] - eps || bb.right() > v[0] + v[2] + eps || bb.bottom() > v[1] + v[3] + eps {
                    problems.push(format!("{id}: drawing {:?} reaches outside the viewBox {vb}", (bb.left(), bb.top(), bb.right(), bb.bottom())));
                    break;
                }
            }
        }
    }
}

#[test]
fn every_accepted_event_model_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/eventmodeling.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in ["default", "dark", "forest", "neutral", "paper", "midnight", "blueprint", "sage", "ember", "mono", "base"] {
            match diagrid::eventmodeling::render(src, theme, false) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    check(&format!("{id} [{theme}]"), &r.svg, &opt, &mut problems);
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
    let mut many = String::from("eventmodeling\n");
    for i in 0..1000 {
        let kind = ["ui", "cmd", "evt", "rmo", "pcr"][i % 5];
        many.push_str(&format!("tf {:03} {kind} N{i} ->> {:03}\n", i, (i * 7) % (i + 1)));
    }
    let long = format!("eventmodeling\ntf 01 evt {}\ntf 02 cmd B ->> 01 {{ {} }}\n", "A".repeat(5000), "x ".repeat(20000));
    let mut ns = String::from("eventmodeling\n");
    for i in 0..300 {
        ns.push_str(&format!("tf {:03} evt N{i}.Frame{i}\n", i));
    }
    let mut data = String::from("eventmodeling\ntf 01 evt A [[D]]\ndata D {\n");
    for i in 0..3000 {
        data.push_str(&format!("{}line {i}\n", " ".repeat(i % 400)));
    }
    data.push_str("}\n");
    let cases: Vec<(&str, String)> = vec![
        ("empty", "eventmodeling".into()),
        ("one", "eventmodeling\ntf 01 evt A".into()),
        ("self", "eventmodeling\ntf 01 evt A ->> 01\ntf 02 cmd B ->> 02 ->> 01".into()),
        ("many", many),
        ("long", long),
        ("namespaces", ns),
        ("data", data),
        ("unicode", "eventmodeling\ntf 01 evt A { \"日本語 😀 é\" }".into()),
        ("tabs", "eventmodeling\ndata D {\n\t\ta\n\t\t\tb\n}\ntf 01 evt A [[D]]".into()),
    ];
    for (id, src) in cases {
        for theme in ["default", "midnight"] {
            match diagrid::eventmodeling::render(&src, theme, true) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => check(id, &r.svg, &opt, &mut problems),
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L') | None)
        })
    })
}
