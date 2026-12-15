//! Every radar chart Mermaid's parser accepts must also draw: parse, lay out and write an SVG that is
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
fn every_accepted_radar_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/radar.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (i, theme) in THEMES.iter().enumerate() {
            match diagrid::radar::render(src, theme, i % 2 == 1) {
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
    let mut sources: Vec<String> = vec!["radar-beta".into(), "radar-beta\naxis a\ncurve c{1}".into(), "radar-beta\naxis a, b\ncurve c{1, 2}".into(), "radar-beta\naxis a, b, c\ncurve c{0, 0, 0}\ngraticule polygon".into(), "radar-beta\naxis a, b, c\ncurve c{1, 2, 3}\nmax 1 min 5".into(), "radar-beta\ntitle t\naxis a, b, c\ncurve c{1, 2}\nticks 0".into(), "radar-beta\naxis a, b, c\ncurve c{99999999999999999999999999999999999999, 2, 3}".into(), "radar-beta\naxis a, b, c\ncurve c{1, 2, 3}\nticks 1000\nmax 0".into(), format!("radar-beta\ntitle {}\naxis {}\ncurve {}{{{}}}", "long title ".repeat(50), (0..40).map(|i| format!("axis{i}[\"A fairly long axis label {i}\"]")).collect::<Vec<_>>().join(", "), "c", (0..40).map(|i| i.to_string()).collect::<Vec<_>>().join(", ")), "radar-beta\naxis a[\"x<br>y\"], b, c\ncurve c[\"p<br>q\"]{1, 2, 3}\ntitle t<br>u".into(), "%%{init: {\"radar\": {\"width\": 10, \"height\": 5, \"axisScaleFactor\": 9}}}%%\nradar-beta\naxis a, b, c\ncurve c{1, 2, 3}".into()];
    sources.extend(huge());
    let mut problems = vec![];
    let mut drawn = 0;
    for (i, src) in sources.iter().enumerate() {
        for theme in ["default", "midnight"] {
            if let Ok(r) = diagrid::radar::render(src, theme, false) {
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
    let mut s = String::from("radar-beta\naxis ");
    s.push_str(&(0..1500).map(|i| format!("a{i}")).collect::<Vec<_>>().join(", "));
    for c in 0..8 {
        s.push_str(&format!("\ncurve c{c}{{"));
        s.push_str(&(0..1500).map(|i| ((i * 7 + c) % 31).to_string()).collect::<Vec<_>>().join(", "));
        s.push('}');
    }
    s.push('\n');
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
