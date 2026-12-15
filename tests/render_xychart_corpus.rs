//! Every xy chart Mermaid's parser accepts must also draw: parse, lay out and write an SVG that is
//! finite (no NaN), valid (resvg reads it), and keeps everything inside its viewBox, under
//! several themes (light and dark); and absurd inputs must neither panic nor overflow.

use serde_json::Value;

const THEMES: [&str; 5] = ["default", "dark", "midnight", "paper", "forest"];

fn tree(svg: &str) -> Result<resvg::usvg::Tree, String> {
    let mut opt = resvg::usvg::Options::default();
    opt.font_family = "Arimo".into();
    let fonts = resvg::usvg::FontdbResolver::new(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_font_data(include_bytes!("../assets/Arimo.ttf").to_vec());
        db
    });
    let resolvers = resvg::usvg::Resolvers { font: &fonts, ..Default::default() };
    resvg::usvg::Tree::from_str(svg, &opt, &resolvers).map_err(|e| e.to_string())
}

fn check(id: &str, svg: &str, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    match tree(svg) {
        Err(e) => problems.push(format!("{id}: invalid svg: {e}")),
        Ok(t) => {
            let s = t.size();
            let Some(b) = t.root().abs_bounding_box() else { return };
            let tol = 1.5;
            if b.left() < -tol || b.top() < -tol || b.right() > s.width() + tol || b.bottom() > s.height() + tol {
                problems.push(format!("{id}: drawn outside the viewBox: {:.1},{:.1} to {:.1},{:.1} in {:.1} x {:.1}", b.left(), b.top(), b.right(), b.bottom(), s.width(), s.height()));
            }
        }
    }
}

#[test]
fn every_accepted_xychart_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/xychart.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (i, theme) in THEMES.iter().enumerate() {
            match diagrid::xychart::render(src, theme, i % 2 == 1) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => {
                    drawn += 1;
                    check(&format!("{id} [{theme}]"), &r.svg, &mut problems);
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// Huge counts, one element, nothing at all, absurd numbers: no panic, no overflow, a valid SVG
/// when the text is accepted.
#[test]
fn absurd_inputs_do_not_break_the_drawing() {
    let mut sources: Vec<String> = vec!["xychart-beta\nbar [1]".into(), "xychart-beta\nbar [0]".into(), "xychart-beta\nline [5, 5, 5]".into(), "xychart-beta horizontal\ntitle t\nx-axis [a, b, c]\ny-axis y 0 --> 10\nbar n [1, 2, 3]\nline m [3, 2, 1]".into(), "xychart-beta\nx-axis [a, b]\nbar [1, 2, 3, 4]\nline [1]".into(), "xychart-beta\nbar [-5, 3, -2]\nline [1]".into(), "xychart-beta\nx-axis 5 --> 5\ny-axis 3 --> 3\nbar [3, 3]".into(), "xychart-beta\ny-axis 10 --> 0\nbar [1, 5]\nx-axis 9 --> 1".into(), "xychart-beta\nbar [99999999999999999999999999999999999999999999999999999999, 1]".into(), "xychart-beta\nbar [1, 2, 3]\nline [0.0000001, 0.0000002, 0.0000003]".into(), format!("xychart-beta\ntitle {}\nx-axis {} [{}]\nbar {} [1, 2, 3, 4, 5]", "long ".repeat(100), "axis ".repeat(50), (0..30).map(|i| format!("category number {i}")).collect::<Vec<_>>().join(", "), "legend ".repeat(60)), "%%{init: {\"xyChart\": {\"width\": 30, \"height\": 20, \"showDataLabel\": true, \"xAxis\": {\"labelRotation\": 45}}}}%%\nxychart-beta\nx-axis [aaaaaaaaaa, bbbbbbbbbbb]\nbar [1, 2]".into(), "xychart-beta\nx-axis a<br>b [c<br>d, e]\ny-axis y<br>z 0 --> 5\nline n<br>m [1 \"p<br>q\", 2]\ntitle t<br>u".into()];
    sources.extend(huge());
    let mut problems = vec![];
    let mut drawn = 0;
    for (i, src) in sources.iter().enumerate() {
        for theme in ["default", "midnight"] {
            if let Ok(r) = diagrid::xychart::render(src, theme, false) {
                drawn += 1;
                check(&format!("absurd #{i} [{theme}]"), &r.svg, &mut problems);
            }
        }
    }
    eprintln!("drew {drawn} absurd diagrams, {} problems", problems.len());
    assert!(drawn > 0);
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

fn huge() -> Vec<String> {
    let mut s = String::from("xychart-beta\ntitle big\nx-axis [");
    s.push_str(&(0..2000).map(|i| format!("c{i}")).collect::<Vec<_>>().join(", "));
    s.push_str("]\nbar [");
    s.push_str(&(0..2000).map(|i| ((i * 37) % 101).to_string()).collect::<Vec<_>>().join(", "));
    s.push_str("]\nline [");
    s.push_str(&(0..2000).map(|i| ((i * 53) % 97).to_string()).collect::<Vec<_>>().join(", "));
    s.push_str("]\n");
    vec![s]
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
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q' | b'V' | b'H') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b'V' | b'H' | b'Z') | None)
        })
    })
}
