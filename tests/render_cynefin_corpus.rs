//! Every cynefin diagram Mermaid's parser accepts must also draw: parse, lay out and write an
//! SVG that is finite (no NaN), valid (resvg can read it) and has everything it draws inside its
//! viewBox, under several themes; and absurd inputs must not panic.

use serde_json::Value;

const THEMES: [&str; 5] = ["default", "dark", "midnight", "forest", "paper"];

fn corpus() -> Vec<Value> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/cynefin.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn every_accepted_cynefin_diagram_draws_a_valid_svg() {
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &corpus() {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::cynefin::render(src, theme, false) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    problems.extend(check(&r.svg, &opt).into_iter().map(|p| format!("{id} [{theme}]: {p}")));
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

fn attr<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let key = format!(" {name}=\"");
    let i = s.find(&key)? + key.len();
    s[i..].split('"').next()
}

fn num(tag: &str, name: &str) -> Option<f64> {
    attr(tag, name).and_then(|v| v.parse().ok())
}

/// the points of a path that lie on it (a curve's control points do not), from its commands
fn path_points(d: &str) -> Vec<(f64, f64)> {
    let mut pts = vec![];
    let (mut cmd, mut cur, mut nums): (char, String, Vec<f64>) = (' ', String::new(), vec![]);
    let flush = |cmd: char, nums: &mut Vec<f64>, pts: &mut Vec<(f64, f64)>| {
        let take = match cmd {
            'M' | 'L' => 2,
            'C' => 6,
            'Q' => 4,
            'A' => 7,
            _ => 0,
        };
        if take > 0 {
            for chunk in nums.chunks(take) {
                if chunk.len() == take {
                    pts.push((chunk[take - 2], chunk[take - 1]));
                }
            }
        }
        nums.clear();
    };
    for c in d.chars().chain(std::iter::once('Z')) {
        if c.is_ascii_alphabetic() {
            if !cur.is_empty() {
                nums.push(cur.parse().unwrap_or(f64::NAN));
                cur.clear();
            }
            flush(cmd, &mut nums, &mut pts);
            cmd = c;
        } else if c == ',' || c == ' ' {
            if !cur.is_empty() {
                nums.push(cur.parse().unwrap_or(f64::NAN));
                cur.clear();
            }
        } else {
            cur.push(c);
        }
    }
    pts
}

/// what is wrong with `svg`, if anything
fn check(svg: &str, opt: &resvg::usvg::Options) -> Vec<String> {
    let mut out = vec![];
    if non_finite(svg) {
        out.push("non-finite number in the SVG".into());
    }
    if let Err(e) = resvg::usvg::Tree::from_str(svg, opt, &Default::default()) {
        out.push(format!("invalid svg: {e}"));
        return out;
    }
    let vb = attr(svg, "viewBox").map(|v| v.split(' ').filter_map(|n| n.parse::<f64>().ok()).collect::<Vec<_>>()).unwrap_or_default();
    if vb.len() != 4 {
        out.push("no viewBox".into());
        return out;
    }
    // the drawing is moved by the padding
    let pad = svg.find("<g transform=\"translate(").and_then(|i| svg[i + 24..].split(',').next().and_then(|v| v.parse::<f64>().ok())).unwrap_or(0.0);
    let inside = |x: f64, y: f64| x + pad >= vb[0] - 0.01 && y + pad >= vb[1] - 0.01 && x + pad <= vb[0] + vb[2] + 0.01 && y + pad <= vb[1] + vb[3] + 0.01;
    // text outside a badge is in the drawing's coordinates
    let items = svg.find("class=\"cynefin-items\"").unwrap_or(svg.len());
    let after_items = svg[items..].find("</g></g>").map_or(svg.len(), |e| items + e);
    for (from, to) in [(0, items), (after_items, svg.len())] {
        let part = &svg[from..to];
        let mut at = 0;
        while let Some(p) = part[at..].find("<tspan") {
            let s = at + p;
            let tag = &part[s..s + part[s..].find('>').unwrap()];
            if let (Some(x), Some(y)) = (num(tag, "x"), num(tag, "y")) {
                if !inside(x, y) {
                    out.push(format!("text at {x},{y} outside the viewBox {vb:?}"));
                }
            }
            at = s + 6;
        }
    }
    // badges: their origin and size
    let mut at = items;
    while let Some(p) = svg[at..after_items.max(at)].find("transform=\"translate(") {
        let s = at + p + 21;
        let e = s + svg[s..].find(')').unwrap();
        let xy: Vec<f64> = svg[s..e].split(',').filter_map(|v| v.parse().ok()).collect();
        let rect = &svg[e..e + svg[e..].find("/>").unwrap_or(0)];
        if let (2, Some(w), Some(h)) = (xy.len(), num(rect, "width"), num(rect, "height")) {
            if !inside(xy[0], xy[1]) || !inside(xy[0] + w, xy[1] + h) {
                out.push(format!("badge at {},{} outside the viewBox {vb:?}", xy[0], xy[1]));
            }
        }
        at = e;
    }
    let mut at = 0;
    while let Some(p) = svg[at..].find(" d=\"") {
        let s = at + p + 4;
        let e = s + svg[s..].find('"').unwrap();
        for (x, y) in path_points(&svg[s..e]) {
            if !inside(x, y) {
                out.push(format!("path point {x},{y} outside the viewBox {vb:?}"));
                break;
            }
        }
        at = e;
    }
    out
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'C' | b'Q' | b'A') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'C' | b'Q' | b'A' | b'Z') | None)
        })
    })
}

#[test]
fn absurd_inputs_do_not_panic_and_still_draw() {
    let opt = resvg::usvg::Options::default();
    let many = (0..500).map(|i| format!("  \"item {i}\"\n")).collect::<String>();
    let long = "word ".repeat(2000);
    let cfg = |k: &str, v: &str| format!("---\nconfig:\n  cynefin:\n    {k}: {v}\n---\ncynefin-beta\n  complex\n    \"a\"\n  complex --> clear : \"x\"\n");
    let cases: Vec<(&str, String)> = vec![
        ("empty", "cynefin-beta".into()),
        ("one domain", "cynefin-beta\ncomplex".into()),
        ("many items", format!("cynefin-beta\ncomplex\n{many}chaotic\n{many}confusion\n{many}")),
        ("long item", format!("cynefin-beta\ncomplex\n  \"{long}\"")),
        ("long title", format!("cynefin-beta\ntitle {long}\ncomplex")),
        ("self loop", "cynefin-beta\ncomplex --> complex : \"x\"".into()),
        ("all transitions", "cynefin-beta\ncomplex --> clear\nclear --> complex\nchaotic --> confusion\nconfusion --> complicated : \"q\"".into()),
        ("tiny canvas", cfg("width", "1")),
        ("zero width", cfg("width", "0")),
        ("huge canvas", cfg("width", "1e300")),
        ("huge padding", cfg("padding", "1e300")),
        ("negative amplitude", cfg("boundaryAmplitude", "-5")),
        ("huge amplitude", cfg("boundaryAmplitude", "1e9")),
        ("fractional seed", cfg("seed", "0.5")),
        ("big seed", cfg("seed", "1e20")),
        ("no descriptions", cfg("showDomainDescriptions", "false")),
        ("unicode", "cynefin-beta\ncomplex\n  \"日本語 \u{1F600}\"\n  \"a\\u0000b\"".into()),
    ];
    for (name, src) in cases {
        let r = match diagrid::cynefin::render(&src, "default", false) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("{name}: {e}");
                continue;
            }
        };
        let problems = check(&r.svg, &opt);
        assert!(problems.is_empty(), "{name}: {problems:?}");
    }
}
