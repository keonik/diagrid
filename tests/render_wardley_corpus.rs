//! Every Wardley map Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN), valid (resvg can read it) and has nothing outside its view box, in
//! several themes. Absurd inputs (empty, one element, huge counts, deep pipelines, extreme
//! sizes) must not panic or overflow.

use serde_json::Value;

const THEMES: [&str; 5] = ["default", "dark", "forest", "midnight", "paper"];

fn check(id: &str, src: &str, theme: &str, opt: &resvg::usvg::Options, problems: &mut Vec<String>) {
    match diagrid::wardley::render(src, theme, false) {
        Err(e) => problems.push(format!("{id}/{theme}: {e}")),
        Ok(r) => {
            if non_finite(&r.svg) {
                problems.push(format!("{id}/{theme}: non-finite number in the SVG"));
            } else if let Err(e) = resvg::usvg::Tree::from_str(&r.svg, opt, &Default::default()) {
                problems.push(format!("{id}/{theme}: invalid svg: {e}"));
            } else if let Some(m) = outside(&r.svg) {
                problems.push(format!("{id}/{theme}: {m}"));
            }
        }
    }
}

#[test]
fn every_accepted_wardley_map_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/wardley.json")).unwrap();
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
            drawn += 1;
            check(id, src, theme, &opt, &mut problems);
        }
    }
    eprintln!("drew {drawn} maps, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn absurd_inputs_do_not_panic() {
    let opt = resvg::usvg::Options::default();
    let mut problems = vec![];
    let mut big = String::from("wardley-beta\n");
    for i in 0..3000 {
        big.push_str(&format!("component C{i} [0.{:02}, 0.{:02}]\n", i % 100, (i * 7) % 100));
        if i > 0 {
            big.push_str(&format!("C{} -> C{i}\n", i - 1));
        }
    }
    let mut deep = String::from("wardley-beta\ncomponent P [0.5, 0.5]\n");
    for i in 0..200 {
        deep.push_str(&format!("pipeline P {{\n  component Q{i} [0.5]\n}}\n"));
    }
    let cases: Vec<(&str, String)> = vec![
        ("header only", "wardley-beta".into()),
        ("one node", "wardley-beta\ncomponent A [0.5, 0.5]".into()),
        ("one anchor on the corner", "wardley-beta\nanchor A [0.0, 0.0]".into()),
        ("tiny canvas", "wardley-beta\nsize [1, 1]\ncomponent A [1.0, 1.0]\nA -> A".into()),
        ("huge canvas", "wardley-beta\nsize [100000, 100000]\ncomponent A [1.0, 1.0]\ncomponent B [0.1, 0.1]\nA -> B".into()),
        ("overlapping nodes", "wardley-beta\ncomponent A [0.5, 0.5]\ncomponent B [0.5, 0.5]\nA -> B\nevolve A 0.5".into()),
        ("single stage boundaries backwards", "wardley-beta\nevolution A@0.9 -> B@0.2 -> C@0.5".into()),
        ("long names", format!("wardley-beta\ncomponent \"{}\" [0.5, 0.5]\nnote \"{}\" [0.9, 0.9]", "x".repeat(5000), "y ".repeat(500))),
        ("pipeline children on one point", "wardley-beta\ncomponent P [0.5, 0.5]\npipeline P {\n component A [0.5]\n component B [0.5]\n}\nP -> A".into()),
        ("many links", big),
        ("repeated pipelines", deep),
        ("config extremes", "---\nconfig:\n  wardley-beta:\n    width: 10\n    height: 10\n    padding: 100\n    nodeRadius: 0\n---\nwardley-beta\ncomponent A [0.5, 0.5]".into()),
        ("annotations without text", "wardley-beta\nannotations [0.5, 0.5]\nannotation 1, [0.5, 0.5] \"\"".into()),
    ];
    for (id, src) in &cases {
        for theme in ["default", "dark"] {
            check(id, src, theme, &opt, &mut problems);
        }
    }
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Z') | None)
        })
    })
}

fn attr(tag: &str, name: &str) -> Option<f64> {
    let pat = format!(" {name}=\"");
    let i = tag.find(&pat)? + pat.len();
    tag[i..].split('"').next()?.parse().ok()
}

/// shapes and text anchors that lie outside the view box (a stroke's half width is allowed)
fn outside(svg: &str) -> Option<String> {
    let vb = svg.split("viewBox=\"").nth(1)?.split('"').next()?;
    let v: Vec<f64> = vb.split(' ').filter_map(|x| x.parse().ok()).collect();
    if v.len() != 4 || v[2] <= 0.0 || v[3] <= 0.0 {
        return Some(format!("bad view box {vb}"));
    }
    let (x0, y0, x1, y1) = (v[0] - 1.0, v[1] - 1.0, v[0] + v[2] + 1.0, v[1] + v[3] + 1.0);
    for tag in svg.split('<').skip(1) {
        let pts: Vec<(f64, f64)> = if tag.starts_with("line ") {
            vec![(attr(tag, "x1")?, attr(tag, "y1")?), (attr(tag, "x2")?, attr(tag, "y2")?)]
        } else if tag.starts_with("circle ") {
            let r = attr(tag, "r")?;
            let (cx, cy) = (attr(tag, "cx")?, attr(tag, "cy")?);
            vec![(cx - r, cy - r), (cx + r, cy + r)]
        } else if tag.starts_with("rect ") && !tag.contains("wardley-background") {
            let (x, y) = (attr(tag, "x")?, attr(tag, "y")?);
            vec![(x, y), (x + attr(tag, "width")?, y + attr(tag, "height")?)]
        } else if tag.starts_with("text ") {
            vec![(attr(tag, "x")?, attr(tag, "y")?)]
        } else {
            continue;
        };
        for (x, y) in pts {
            if x < x0 || x > x1 || y < y0 || y > y1 {
                return Some(format!("{} lies outside the view box {vb}", &tag[..tag.len().min(80)]));
            }
        }
    }
    None
}
