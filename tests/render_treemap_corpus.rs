//! Every treemap Mermaid's parser accepts must also draw: parse, lay out and write an SVG that
//! is finite (no NaN), valid (resvg can read it), with nothing outside its viewBox, under
//! several themes; and absurd inputs must not panic.

use serde_json::Value;

const THEMES: [&str; 4] = ["default", "dark", "forest", "neutral"];

fn attr(s: &str, k: &str) -> Option<f64> {
    let pat = format!(" {k}=\"");
    let i = s.find(&pat)? + pat.len();
    s[i..].split('"').next()?.parse().ok()
}

/// every `<rect ...>` is inside the viewBox (to a pixel of rounding)
fn check_svg(id: &str, svg: &str, opt: &resvg::usvg::Options, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    if let Err(e) = resvg::usvg::Tree::from_str(svg, opt, &Default::default()) {
        problems.push(format!("{id}: invalid svg: {e}"));
        return;
    }
    let vb: Vec<f64> = svg.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap().split(' ').map(|v| v.parse().unwrap()).collect();
    for r in svg.split("<rect ").skip(2) {
        let r = r.split("/>").next().unwrap();
        let (Some(x), Some(y), Some(w), Some(h)) = (attr(r, "x"), attr(r, "y"), attr(r, "width"), attr(r, "height")) else { continue };
        if x < vb[0] - 1.0 || y < vb[1] - 1.0 || x + w > vb[0] + vb[2] + 1.0 || y + h > vb[1] + vb[3] + 1.0 {
            problems.push(format!("{id}: a rect leaves the viewBox"));
            return;
        }
    }
}

#[test]
fn every_accepted_treemap_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/treemap.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::treemap::render(src, theme, false) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => {
                    drawn += 1;
                    check_svg(id, &r.svg, &opt, &mut problems);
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
    let mut srcs: Vec<(String, String)> = vec![
        ("empty".into(), "treemap-beta".into()),
        ("one leaf".into(), "treemap-beta\n\"A\": 1".into()),
        ("one section".into(), "treemap-beta\n\"A\"".into()),
        ("zero".into(), "treemap-beta\n\"A\": 0\n\"B\": 0".into()),
        ("nan".into(), "treemap-beta\n\"A\": .\n\"B\": 2".into()),
        ("huge value".into(), format!("treemap-beta\n\"A\": {}\n\"B\": 1", "9".repeat(320))),
        ("huge sum".into(), format!("treemap-beta
\"A\": 10
\"B\": 1{}
\"C\": 1{}", "0".repeat(200), "0".repeat(190))),
        ("tiny canvas".into(), "---\nconfig:\n  treemap:\n    nodeWidth: 1\n    nodeHeight: 1\n    padding: 100\n---\ntreemap-beta\n\"A\"\n  \"B\": 1\n  \"C\": 2".into()),
        ("zero canvas".into(), "---\nconfig:\n  treemap:\n    nodeWidth: 0\n    nodeHeight: 0\n    diagramPadding: 0\n    padding: 0\n---\ntreemap-beta\n\"A\": 1".into()),
        ("long label".into(), format!("treemap-beta\n\"{}\": 5\n\"{}\"\n  \"x\": 1", "w".repeat(5000), "s".repeat(5000))),
    ];
    // a thousand leaves, a deep chain and many sections
    srcs.push(("many leaves".into(), format!("treemap-beta\n{}", (0..3000).map(|i| format!("\"leaf {i}\": {}", i % 17 + 1)).collect::<Vec<_>>().join("\n"))));
    srcs.push(("deep".into(), format!("treemap-beta\n{}\n{}\"leaf\": 1", (0..99).map(|i| format!("{}\"s{i}\"", " ".repeat(i))).collect::<Vec<_>>().join("\n"), " ".repeat(99))));
    srcs.push(("many sections".into(), format!("treemap-beta\n{}", (0..500).map(|i| format!("\"s{i}\"\n  \"a\": {}\n  \"b\": 2", i + 1)).collect::<Vec<_>>().join("\n"))));
    for (id, src) in &srcs {
        let mut problems = vec![];
        let r = diagrid::treemap::render(src, "default", true).unwrap_or_else(|e| panic!("{id}: {e}"));
        check_svg(id, &r.svg, &opt, &mut problems);
        assert!(problems.is_empty(), "{problems:?}");
    }
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'>') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'<') | None)
        })
    })
}
