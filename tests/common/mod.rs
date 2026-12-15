//! The comparison every conformance test of the board diagrams (journey, timeline, kanban) runs.
#![allow(dead_code)]

use serde_json::Value;

pub fn load(name: &str) -> Vec<Value> {
    // DIAGRID_CORPUS points the same comparison at another oracle dump (differential fuzzing)
    let path = std::env::var("DIAGRID_CORPUS").unwrap_or_else(|_| format!("{}/tests/corpus/{name}.json", env!("CARGO_MANIFEST_DIR")));
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).expect("corpus parses")
}

/// cases where the two parsers differ on purpose: id -> why. Keep this short.
fn divergences(name: &str) -> Vec<(String, String)> {
    let path = format!("{}/tests/corpus/{name}-divergences.json", env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(path).unwrap_or_else(|_| "[]".into());
    let v: Vec<Value> = serde_json::from_str(&text).expect("divergences parses");
    v.iter().map(|d| (d["id"].as_str().unwrap().to_string(), d["reason"].as_str().unwrap().to_string())).collect()
}

pub fn conformance(name: &str, parse: impl Fn(&str) -> Result<Value, String>) {
    let cases = load(name);
    let known = divergences(name);
    let mut failures = vec![];
    let mut checked = 0;
    let (mut accepted, mut rejected) = (0, 0);
    for case in &cases {
        let id = case["id"].as_str().unwrap();
        if known.iter().any(|(k, _)| k == id) {
            continue;
        }
        checked += 1;
        let source = case["source"].as_str().unwrap();
        let ours = parse(source);
        if case["ok"].as_bool().unwrap() {
            accepted += 1;
            match ours {
                Err(e) => failures.push(format!("{id}: Mermaid accepts this, we reject it ({e})")),
                Ok(got) => {
                    if got != case["model"] {
                        failures.push(format!("{id}: models differ\n   ours:     {}\n   mermaid:  {}", trunc(&got), trunc(&case["model"])));
                    }
                }
            }
        } else {
            rejected += 1;
            if ours.is_ok() {
                failures.push(format!("{id}: Mermaid rejects this ({}), we accept it", case["error"].as_str().unwrap_or("")));
            }
        }
    }
    eprintln!("checked {checked} cases ({accepted} accepted, {rejected} rejected by Mermaid), {} diverge on purpose, {} fail", known.len(), failures.len());
    if !failures.is_empty() {
        let shown: Vec<_> = failures.iter().take(std::env::var("DIAGRID_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(40)).cloned().collect();
        panic!("{} of {checked} cases differ from Mermaid:\n{}", failures.len(), shown.join("\n"));
    }
}

fn trunc(v: &Value) -> String {
    let s = v.to_string();
    if s.len() > 700 { format!("{}…", &s[..s.char_indices().nth(700).map_or(s.len(), |(i, _)| i)]) } else { s }
}

/// The parser never panics, whatever the text: every corpus source cut short at many places.
pub fn truncations(name: &str, parse: impl Fn(&str)) {
    let mut n = 0;
    for case in load(name) {
        let src = case["source"].as_str().unwrap();
        let bounds: Vec<usize> = src.char_indices().map(|(i, _)| i).collect();
        let step = (bounds.len() / 120).max(1);
        for &at in bounds.iter().step_by(step) {
            parse(&src[..at]);
            parse(&src[at..]);
            n += 2;
        }
    }
    eprintln!("{n} truncations parsed");
}

/// `NaN` or `inf` written as a number (a standalone word whose neighbours are not letters, so
/// labels and ids such as "info" and "infra" do not count)
pub fn non_finite(svg: &str) -> bool {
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

fn fonts() -> resvg::usvg::FontdbResolver {
    resvg::usvg::FontdbResolver::new(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../assets/Arimo.ttf").to_vec());
        db
    })
}

/// The SVG is valid, finite and holds everything it draws inside its view box.
pub fn check_svg(id: &str, svg: &str, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    let mut opt = resvg::usvg::Options::default();
    opt.font_family = "Arimo".into();
    let font = fonts();
    let resolvers = resvg::usvg::Resolvers { font: &font, ..Default::default() };
    let tree = match resvg::usvg::Tree::from_str(svg, &opt, &resolvers) {
        Ok(t) => t,
        Err(e) => {
            problems.push(format!("{id}: invalid svg: {e}"));
            return;
        }
    };
    // the view box: `viewBox="x y w h"`
    let vb: Vec<f32> = svg.split("viewBox=\"").nth(1).and_then(|r| r.split('"').next()).map(|v| v.split(' ').filter_map(|n| n.parse().ok()).collect()).unwrap_or_default();
    if vb.len() != 4 || !(vb[2] > 0.0 && vb[3] > 0.0) {
        problems.push(format!("{id}: bad viewBox"));
        return;
    }
    let Some(bb) = tree.root().abs_stroke_bounding_box() else {
        problems.push(format!("{id}: draws nothing"));
        return;
    };
    // usvg moves the view box to the origin
    let (w, h) = (tree.size().width() + 0.5, tree.size().height() + 0.5);
    if bb.left() < -0.5 || bb.top() < -0.5 || bb.right() > w || bb.bottom() > h {
        problems.push(format!("{id}: drawing {:?} sticks out of the view box {w}x{h}", (bb.left(), bb.top(), bb.right(), bb.bottom())));
    }
}

/// Every accepted corpus case draws, in several themes.
pub fn render_corpus(name: &str, render: impl Fn(&str, &str) -> Result<String, String>) {
    let (mut drawn, mut problems) = (0, vec![]);
    for case in load(name) {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in ["default", "dark", "midnight", "blueprint", "mono", "forest"] {
            match render(src, theme) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(svg) => {
                    drawn += 1;
                    check_svg(&format!("{id} [{theme}]"), &svg, &mut problems);
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// Absurd inputs draw or are refused, never panic, and what they draw is sound.
pub fn render_absurd(head: &str, line: impl Fn(usize) -> String, render: impl Fn(&str, &str) -> Result<String, String>) {
    let big = |n: usize| {
        let mut s = String::from(head);
        s.push('\n');
        for i in 0..n {
            s.push_str(&line(i));
            s.push('\n');
        }
        s
    };
    let mut cases: Vec<(String, String)> = vec![("head only".into(), head.to_string()), ("empty".into(), String::new()), ("one".into(), big(1)), ("many".into(), big(1500))];
    let words = "supercalifragilisticexpialidocious".repeat(40);
    cases.push(("long word".into(), format!("{head}\n{}", line(0).replace("{}", &words))));
    cases.push(("long text".into(), format!("{head}\n{}", line(1).replace('x', &"word ".repeat(2000)))));
    cases.push(("config".into(), format!("---\nconfig:\n  kanban:\n    sectionWidth: 0\n    padding: 99999\n  journey:\n    width: 0\n    height: 0\n    taskMargin: 0\n  timeline:\n    padding: 0\n    leftMargin: 0\n---\n{head}\n{}", line(2))));
    let mut problems = vec![];
    for (what, src) in &cases {
        for theme in ["default", "dark"] {
            match render(src, theme) {
                Ok(svg) => check_svg(&format!("{what} [{theme}]"), &svg, &mut problems),
                Err(e) => {
                    // refusing is fine; a panic is not (it would have aborted the test)
                    let _ = e;
                }
            }
        }
    }
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}
