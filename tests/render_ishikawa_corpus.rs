//! Every ishikawa diagram Mermaid's parser accepts must also draw: parse, lay out and write an
//! SVG that is finite (no NaN), valid (resvg can read it) and has everything it draws inside its
//! viewBox, under several themes; and absurd inputs must not panic.

use serde_json::Value;

const THEMES: [&str; 5] = ["default", "dark", "midnight", "forest", "paper"];

fn corpus() -> Vec<Value> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/ishikawa.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

#[test]
fn every_accepted_ishikawa_diagram_draws_a_valid_svg() {
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &corpus() {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in THEMES {
            match diagrid::ishikawa::render(src, theme, false) {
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
    let inside = |x: f64, y: f64| x >= vb[0] - 0.01 && y >= vb[1] - 0.01 && x <= vb[0] + vb[2] + 0.01 && y <= vb[1] + vb[3] + 0.01;
    for tag_start in ["<tspan", "<line", "<rect"] {
        let mut at = 0;
        while let Some(p) = svg[at..].find(tag_start) {
            let s = at + p;
            let tag = &svg[s..s + svg[s..].find('>').unwrap()];
            for (xn, yn) in [("x", "y"), ("x1", "y1"), ("x2", "y2")] {
                if let (Some(x), Some(y)) = (num(tag, xn), num(tag, yn)) {
                    if !inside(x, y) {
                        out.push(format!("{tag_start} at {x},{y} outside the viewBox {vb:?}"));
                    }
                }
            }
            at = s + tag_start.len();
        }
    }
    let mut at = 0;
    while let Some(p) = svg[at..].find(" d=\"") {
        let s = at + p + 4;
        let e = s + svg[s..].find('"').unwrap();
        // a quadratic's control point is not on the curve: only its end counts
        let mut pts: Vec<f64> = vec![];
        let d = &svg[s..e];
        let mut cmd = ' ';
        let mut cur = String::new();
        let mut nums: Vec<f64> = vec![];
        let flush = |cmd: char, nums: &mut Vec<f64>, pts: &mut Vec<f64>| {
            let skip = if cmd == 'Q' { 2 } else { 0 };
            pts.extend(nums.iter().skip(skip));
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
        for xy in pts.chunks(2) {
            if xy.len() == 2 && !inside(xy[0], xy[1]) {
                out.push(format!("path point {},{} outside the viewBox {vb:?}", xy[0], xy[1]));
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
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b'Z') | None)
        })
    })
}

#[test]
fn absurd_inputs_do_not_panic_and_still_draw() {
    let opt = resvg::usvg::Options::default();
    let long = "word ".repeat(4000);
    let deep = (0..100).map(|i| format!("{}c{i}\n", " ".repeat(i + 2))).collect::<String>();
    let wide = (0..2000).map(|i| format!("  cause {i}\n    sub {i}\n")).collect::<String>();
    let cases: Vec<(&str, String)> = vec![
        ("header only line", "ishikawa-beta\n  x".into()),
        ("effect only", "ishikawa-beta\n  Effect".into()),
        ("blank body", "ishikawa-beta\n  \n".into()),
        ("one cause", "ishikawa-beta\n  E\n    c".into()),
        ("long effect", format!("ishikawa-beta\n  {long}\n    c")),
        ("long cause", format!("ishikawa-beta\n  E\n    {long}\n      {long}")),
        ("deeply nested", format!("ishikawa-beta\n  E\n{deep}")),
        ("many causes", format!("ishikawa-beta\n  E\n{wide}")),
        ("zero padding", "---\nconfig:\n  ishikawa:\n    diagramPadding: 0\n---\nishikawa-beta\n  E\n    c".into()),
        ("huge padding", "---\nconfig:\n  ishikawa:\n    diagramPadding: 1e9\n---\nishikawa-beta\n  E\n    c".into()),
        ("negative padding", "---\nconfig:\n  ishikawa:\n    diagramPadding: -5\n---\nishikawa-beta\n  E\n    c".into()),
        ("empty labels via br", "ishikawa-beta\n  <br>\n    <br>\n      <br>".into()),
        ("unicode", "ishikawa-beta\n  日本語 😀\n    é\n      \u{2028}x".into()),
    ];
    for (name, src) in cases {
        let r = match diagrid::ishikawa::render(&src, "default", false) {
            Ok(r) => r,
            Err(e) => {
                // a limit or a parse error is an answer, not a crash
                eprintln!("{name}: {e}");
                continue;
            }
        };
        let problems = check(&r.svg, &opt);
        assert!(problems.is_empty(), "{name}: {problems:?}");
    }
}
