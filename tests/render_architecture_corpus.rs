//! Every architecture diagram Mermaid's parser accepts must also draw: parse, lay out and write an
//! SVG that is finite (no NaN), valid (resvg can read it) and whose elements all lie inside its
//! viewBox, in every theme; and absurd inputs must not panic.

use diagrid::architecture;
use serde_json::Value;

const THEMES: [&str; 11] = ["paper", "midnight", "blueprint", "sage", "ember", "mono", "base", "default", "forest", "dark", "neutral"];

fn corpus() -> Vec<Value> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/architecture.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn every_accepted_architecture_diagram_draws_a_valid_svg() {
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for (n, case) in corpus().iter().enumerate() {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        // every case in two themes, rotating so every theme meets a share of the corpus
        for k in 0..2 {
            let theme = THEMES[(n + k * 5) % THEMES.len()];
            match architecture::render(src, theme, k == 1) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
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

/// every theme draws the same diagram
#[test]
fn every_theme_draws() {
    let src = "architecture-beta\n  group g(cloud)[G]\n  service a(server)[A] in g\n  service b(database)[B] in g\n  junction j\n  a:R -[x]-> L:b\n  b:B -- T:j\n  j:L <-- R:a";
    let opt = resvg::usvg::Options::default();
    let mut problems = vec![];
    for t in THEMES {
        match architecture::render(src, t, false) {
            Ok(r) => check(t, &r.svg, &opt, &mut problems),
            Err(e) => problems.push(format!("{t}: {e}")),
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
    assert!(architecture::render(src, "nope", false).is_err());
}

fn check(id: &str, svg: &str, opt: &resvg::usvg::Options, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    if let Err(e) = resvg::usvg::Tree::from_str(svg, opt, &Default::default()) {
        problems.push(format!("{id}: invalid svg: {e}"));
        return;
    }
    if let Some(p) = outside(svg) {
        problems.push(format!("{id}: {p}"));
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
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q' | b'(') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b')') | None)
        })
    })
}

fn attr(tag: &str, name: &str) -> Option<f64> {
    let key = format!(" {name}=\"");
    let at = tag.find(&key)? + key.len();
    tag[at..].split('"').next()?.parse().ok()
}

/// the first element placed outside the viewBox: rects, translated groups, path points
fn outside(svg: &str) -> Option<String> {
    let vb = svg.split("viewBox=\"").nth(1)?.split('"').next()?;
    let v: Vec<f64> = vb.split(' ').filter_map(|n| n.parse().ok()).collect();
    let (x0, y0, x1, y1) = (v[0] - 0.01, v[1] - 0.01, v[0] + v[2] + 0.01, v[1] + v[3] + 0.01);
    let inside = |x: f64, y: f64| x >= x0 && x <= x1 && y >= y0 && y <= y1;
    // the icon art in `<defs>` is drawn in its own 80 px square and scaled where it is used
    let body = match (svg.find("<defs>"), svg.find("</defs>")) {
        (Some(a), Some(b)) => format!("{}{}", &svg[..a], &svg[b + 7..]),
        _ => svg.to_string(),
    };
    for tag in body.split('<').skip(1) {
        if tag.starts_with("rect ") {
            let (Some(x), Some(y), Some(w), Some(h)) = (attr(tag, "x"), attr(tag, "y"), attr(tag, "width"), attr(tag, "height")) else { continue };
            if !inside(x, y) || !inside(x + w, y + h) {
                return Some(format!("rect {x},{y} {w}x{h} outside the viewBox {vb}"));
            }
        }
        if let Some(t) = tag.split("translate(").nth(1) {
            let nums: Vec<f64> = t.split(')').next().unwrap_or("").split([',', ' ']).filter_map(|n| n.parse().ok()).collect();
            if nums.len() == 2 && !inside(nums[0], nums[1]) {
                return Some(format!("translate({},{}) outside the viewBox {vb}", nums[0], nums[1]));
            }
        }
        if tag.starts_with("path ") && tag.contains("class=\"edge\"") {
            let d = tag.split(" d=\"").nth(1)?.split('"').next()?;
            for pt in d.split(['M', 'L']).filter(|s| !s.is_empty()) {
                let nums: Vec<f64> = pt.split(',').filter_map(|n| n.parse().ok()).collect();
                if nums.len() == 2 && !inside(nums[0], nums[1]) {
                    return Some(format!("edge point {},{} outside the viewBox {vb}", nums[0], nums[1]));
                }
            }
        }
    }
    None
}

fn must_draw(what: &str, src: &str) {
    let r = architecture::render(src, "default", false).unwrap_or_else(|e| panic!("{what}: {e}"));
    let mut problems = vec![];
    check(what, &r.svg, &resvg::usvg::Options::default(), &mut problems);
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

#[test]
fn absurd_inputs_draw() {
    // nothing but the header
    must_draw("empty", "architecture-beta");
    // one element
    must_draw("one service", "architecture-beta\nservice a");
    must_draw("one junction", "architecture-beta\njunction j");
    must_draw("one empty group", "architecture-beta\ngroup g");
    must_draw("one empty group with title", "architecture-beta\ngroup g(cloud)[A rather long group title that is wider than the group]");
    // a chain of 3000 services joined side to side
    let mut chain = String::from("architecture-beta\n");
    for i in 0..3000 {
        chain.push_str(&format!("service s{i}(server)[S {i}]\n"));
    }
    for i in 1..3000 {
        chain.push_str(&format!("s{}:R -- L:s{i}\n", i - 1));
    }
    must_draw("chain of 3000", &chain);
    // 400 groups nested one in the next, with a service at the bottom
    let mut nested = String::from("architecture-beta\n");
    for i in 0..400 {
        if i == 0 {
            nested.push_str("group g0(cloud)[g0]\n");
        } else {
            nested.push_str(&format!("group g{i}(cloud)[g{i}] in g{}\n", i - 1));
        }
    }
    nested.push_str("service leaf(server)[Leaf] in g399\n");
    must_draw("nested groups", &nested);
    // a long label and a long word, an empty label, markdown and entities
    must_draw("labels", &format!("architecture-beta\nservice a(server)[{}]\nservice b(database)[{}]\nservice c[ ]\nservice d \"{}\"\nservice e[`**x**`]\nservice f[a &amp; b #copy; &#35; &bogus;]\na:R -[{}]- L:b", "word ".repeat(80), "x".repeat(300), "t".repeat(200), "edge label ".repeat(20)));
    // every pair of sides, self loops, parallel edges and edges in a group
    let mut sides = String::from("architecture-beta\ngroup g\nservice a(server) in g\nservice b(server) in g\nservice c(server)\njunction j\n");
    for x in ["L", "R", "T", "B"] {
        for y in ["L", "R", "T", "B"] {
            sides.push_str(&format!("a:{x} -[{x}{y}]-> {y}:b\nb:{x} <-- {y}:c\nc:{x} -- {y}:j\na:{x} -- {y}:a\n"));
        }
    }
    sides.push_str("a{group}:R -- L:c\nc:B -- T:b{group}\nalign row a c\nalign column b j\n");
    must_draw("sides", &sides);
    // a huge icon size and zero padding
    must_draw("icon size", "---\nconfig:\n  architecture:\n    iconSize: 10000\n    padding: 0\n---\narchitecture-beta\ngroup g(cloud)[G]\nservice a(server)[A] in g\nservice b(server)[B] in g\na:R -[x]-> L:b");
    must_draw("tiny icon size", "---\nconfig:\n  architecture:\n    iconSize: 0\n    padding: 0\n---\narchitecture-beta\nservice a(server)[A]\nservice b(server)[B]\na:R <--> L:b");
    // a font size that is not a number
    must_draw("font", "---\nconfig:\n  themeVariables:\n    fontSize: huge\n---\narchitecture-beta\nservice a[A]");
}

#[test]
fn rejects_what_mermaid_rejects() {
    assert!(architecture::render("architecture-beta\nservice a\nservice a", "default", false).is_err());
    assert!(architecture::render("flowchart TD\n a-->b", "default", false).is_err());
}
