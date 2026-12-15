//! Every c4-beta diagram Mermaid's parser accepts must also draw: parse, lay out and write an
//! SVG that is finite (no NaN), valid (resvg can read it) and inside its viewBox, under several
//! themes and in both layout modes; and absurd inputs must not panic.

use serde_json::Value;

const THEMES: [&str; 5] = ["default", "dark", "paper", "midnight", "mono"];

#[test]
fn every_accepted_c4beta_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/c4beta.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (k, theme) in THEMES.iter().enumerate() {
            match diagrid::c4beta::render(src, theme, k % 2 == 1) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    if non_finite(&r.svg) {
                        problems.push(format!("{id} [{theme}]: non-finite number in the SVG"));
                    } else if let Err(e) = resvg::usvg::Tree::from_str(&r.svg, &opt, &Default::default()) {
                        problems.push(format!("{id} [{theme}]: invalid svg: {e}"));
                    } else if let Some(p) = outside(&r.svg) {
                        problems.push(format!("{id} [{theme}]: {p}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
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

fn attr(tag: &str, name: &str) -> Option<f64> {
    let k = format!(" {name}=\"");
    let i = tag.find(&k)? + k.len();
    tag[i..].split('"').next()?.parse().ok()
}

/// something drawn (a rect, or the anchor of a text) outside the viewBox
fn outside(svg: &str) -> Option<String> {
    let vb = svg.split("viewBox=\"").nth(1)?.split('"').next()?;
    let v: Vec<f64> = vb.split(' ').filter_map(|x| x.parse().ok()).collect();
    let (x0, y0, x1, y1) = (v[0] - 0.5, v[1] - 0.5, v[0] + v[2] + 0.5, v[1] + v[3] + 0.5);
    for part in svg.split('<').skip(1) {
        let tag = part.split('>').next().unwrap_or("");
        if tag.starts_with("rect") || tag.starts_with("text") {
            let (Some(x), Some(y)) = (attr(tag, "x"), attr(tag, "y")) else { continue };
            let (w, h) = (attr(tag, "width").unwrap_or(0.0), attr(tag, "height").unwrap_or(0.0));
            if x < x0 || y < y0 || x + w > x1 || y + h > y1 {
                return Some(format!("<{}> reaches outside the viewBox {vb}", &tag[..tag.len().min(80)]));
            }
        }
    }
    None
}

fn drawn(src: &str) {
    for fast in [false, true] {
        for theme in ["default", "midnight"] {
            let r = diagrid::c4beta::render(src, theme, fast).unwrap();
            assert!(!non_finite(&r.svg));
            assert!(outside(&r.svg).is_none(), "{:?}", outside(&r.svg));
        }
    }
}

#[test]
fn absurd_inputs_draw() {
    // one element, many elements, many relations, deep boundaries, long text, self relations
    drawn("c4-beta\nperson a \"A\"\n");
    drawn("c4-beta\n");
    drawn("c4-beta\nsoftwareSystem a \"A\"\na --> a : \"self\"\na <--> a : \"again\"\na --- a\n");
    let mut many = String::from("c4-beta container\n");
    for i in 0..400 {
        many.push_str(&format!("container c{i} \"C{i}\" \"d\" \"t\"\n"));
        if i > 0 {
            many.push_str(&format!("c{} --> c{i} : \"uses\"\nc{i} --> c0 : \"back\"\n", i / 2));
        }
    }
    drawn(&many);
    let long = format!("c4-beta\nsoftwareSystem a \"{}\" \"{}\"\n", "x".repeat(5000), "word ".repeat(2000));
    drawn(&long);
    let mut deep = String::from("c4-beta\n");
    for i in 0..60 {
        deep.push_str(&format!("group b{i} \"B{i}\" {{\n"));
    }
    deep.push_str("person s \"S\"\n");
    deep.push_str(&"}\n".repeat(60));
    drawn(&deep);
    drawn("c4-beta\ndirection RL\ngroup a \"A\" {\n person s \"S\"\n}\ngroup b \"B\" {\n person t \"T\"\n}\na --> b : \"between boundaries\"\ns --> t\nb <-- a\na --> s\ns --> a\n");
    drawn("c4-beta dynamic\ngroup a \"A\" {\n person s \"S\"\n}\n1: s --> a : \"in\"\n2: a --> a\n");
    drawn("c4-beta\nstyle x fill:#12\nstyle t fill:bogus, stroke:#abcd, shape:cylinder\nperson a \"A\" :::t\nlegend on\n");
    let mut big = String::from("c4-beta\n");
    for i in 0..3000 {
        big.push_str(&format!("softwareSystem e{i} \"E{i}\"\n"));
    }
    drawn(&big);
}
