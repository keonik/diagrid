//! Every quadrant chart Mermaid's parser accepts must also draw: parse, lay out and write an SVG that is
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
fn every_accepted_quadrant_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/quadrant.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (i, theme) in THEMES.iter().enumerate() {
            match diagrid::quadrant::render(src, theme, i % 2 == 1) {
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
    let mut sources: Vec<String> = vec!["quadrantChart".into(), "quadrantChart\nA: [0.5, 0.5]".into(), "quadrantChart\nx-axis a --> b\ny-axis c --> d\nquadrant-1 q1\nquadrant-2 q2\ntitle t".into(), "quadrantChart\ntitle t\nA: [0.5, 0.5] radius: 99999, stroke-width: 99999px, stroke-color: #fff".into(), "quadrantChart\nA: [2, 3]\nB: [0x1, 0.5]".into(), format!("quadrantChart\ntitle {}\nx-axis {} --> {}\nA: [0.5, 0.5]", "long title ".repeat(80), "wide ".repeat(100), "wider ".repeat(100)), "quadrantChart\nx-axis a<br>b<br>c --> d<br>e\ny-axis f<br>g --> h\ntitle x<br>y\nquadrant-1 a<br>b\nA<br>B: [0.9, 0.9]".into(), "%%{init: {\"quadrantChart\": {\"chartWidth\": 20, \"chartHeight\": 10, \"pointRadius\": 400}}}%%\nquadrantChart\nA: [0.5, 0.5]\nx-axis a --> b".into(), "quadrantChart\nA: [0.00000000000000000000001, 1]".into()];
    sources.extend(huge());
    let mut problems = vec![];
    let mut drawn = 0;
    for (i, src) in sources.iter().enumerate() {
        for theme in ["default", "midnight"] {
            if let Ok(r) = diagrid::quadrant::render(src, theme, false) {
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
    let mut s = String::from("quadrantChart\ntitle big\n");
    for i in 0..5000 {
        s.push_str(&format!("P{i}: [0.{}, 0.{}]\n", i % 97 + 1, (i * 7) % 89 + 1));
    }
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
