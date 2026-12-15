//! Every railroad diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN), valid (resvg can read it) and keeps its drawing inside its viewBox,
//! in several themes; and absurd inputs draw or are refused without a panic.

use serde_json::Value;

const THEMES: [&str; 5] = ["default", "dark", "midnight", "mono", "ember"];

fn corpus() -> Vec<Value> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/railroad.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn every_accepted_railroad_diagram_draws_a_valid_svg() {
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &corpus() {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::railroad::render(src, theme, false) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => {
                    drawn += 1;
                    if non_finite(&r.svg) {
                        problems.push(format!("{id}: non-finite number in the SVG"));
                    } else if let Some(p) = outside(&r.svg, &opt) {
                        problems.push(format!("{id} ({theme}): {p}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// a problem with the SVG: it does not parse, or something it draws lies outside its viewBox
fn outside(svg: &str, opt: &resvg::usvg::Options) -> Option<String> {
    // the background rectangle is the viewBox itself
    let start = svg.find("<rect")?;
    let end = start + svg[start..].find("/>")? + 2;
    let bare = format!("{}{}", &svg[..start], &svg[end..]);
    let tree = match resvg::usvg::Tree::from_str(&bare, opt, &Default::default()) {
        Ok(t) => t,
        Err(e) => return Some(format!("invalid svg: {e}")),
    };
    let size = tree.size();
    let b = tree.root().abs_stroke_bounding_box();
    let b = b?;
    let tol = 0.01;
    (b.left() < -tol || b.top() < -tol || b.right() > size.width() + tol || b.bottom() > size.height() + tol).then(|| format!("drawing {b:?} outside {}x{}", size.width(), size.height()))
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L')) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'A'))
        })
    })
}

fn draws(src: &str) {
    let opt = resvg::usvg::Options::default();
    match diagrid::railroad::render(src, "default", false) {
        Ok(r) => {
            assert!(!non_finite(&r.svg));
            assert_eq!(outside(&r.svg, &opt), None);
        }
        Err(_) => {} // refused (a limit, or a parse error): fine, but no panic
    }
}

#[test]
fn absurd_inputs_do_not_panic() {
    draws("");
    draws("railroad-beta");
    draws("railroad-beta\na = terminal(\"x\") ;");
    draws("railroad-beta\na = terminal(\"\") ;\nb = terminal(\"   \") ;");
    // many rules
    let many: String = (0..3000).map(|i| format!("r{i} = terminal(\"t{i}\") ;\n")).collect();
    draws(&format!("railroad-beta\n{many}"));
    // a wide choice and a long sequence
    let alts: Vec<String> = (0..1500).map(|i| format!("terminal(\"a{i}\")")).collect();
    draws(&format!("railroad-beta\na = choice({}) ;", alts.join(", ")));
    draws(&format!("railroad-beta\na = sequence({}) ;", alts.join(", ")));
    // nested as deep as Mermaid allows, and deeper (refused)
    for depth in [50, 99, 100, 101, 400] {
        let open = "optional(".repeat(depth);
        draws(&format!("railroad-beta\na = {open}terminal(\"x\"){} ;", ")".repeat(depth)));
        let open = "choice(terminal(\"y\"), ".repeat(depth);
        draws(&format!("railroad-beta\na = {open}terminal(\"x\"){} ;", ")".repeat(depth)));
    }
    // groups that draw nothing, nested far
    for n in [100, 499, 501, 5000] {
        draws(&format!("railroad-peg-beta\nA <- {}\"x\"{} ;", "(".repeat(n), ")".repeat(n)));
        draws(&format!("railroad-ebnf-beta\nA = {}\"x\"{} ;", "(".repeat(n), ")".repeat(n)));
    }
    // unusual text and lengths
    draws("railroad-beta\n%%{init: {\"railroad\": {\"padding\": 0, \"arcRadius\": 0, \"strokeWidth\": 0, \"markerRadius\": 0}}}%%\na = choice(terminal(\"x\"), terminal(\"y\")) ;");
    draws("railroad-beta\n%%{init: {\"railroad\": {\"padding\": 9999, \"verticalSeparation\": 9999}}}%%\na = choice(terminal(\"x\"), terminal(\"y\")) ;");
    draws("railroad-beta\na = special(\"<b>x</b> &amp; \\n é 日本 😀\") ;");
    draws("railroad-abnf-beta\na = 99999999999999999999*99999999999999999999b ;\n");
}
