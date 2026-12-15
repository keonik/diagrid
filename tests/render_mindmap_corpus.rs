//! Every mindmap Mermaid's parser accepts must also draw: parse, lay out and write an SVG that
//! is finite (no NaN), valid (resvg can read it), and whose content stays inside its viewBox,
//! in several themes, light and dark; and absurd inputs must neither panic nor overflow.

use serde_json::Value;

const FONT: &[u8] = include_bytes!("../assets/Arimo.ttf");
const THEMES: [&str; 7] = ["default", "dark", "midnight", "neutral", "forest", "blueprint", "mono"];

fn check(id: &str, svg: &str, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    let mut opt = resvg::usvg::Options::default();
    opt.font_family = "Arimo".to_string();
    let fonts = resvg::usvg::FontdbResolver::new(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_font_data(FONT.to_vec());
        db
    });
    let resolvers = resvg::usvg::Resolvers { font: &fonts, ..Default::default() };
    match resvg::usvg::Tree::from_str(svg, &opt, &resolvers) {
        Err(e) => problems.push(format!("{id}: invalid svg: {e}")),
        Ok(tree) => {
            let s = tree.size();
            let Some(b) = tree.root().abs_layer_bounding_box() else { return };
            // text is measured without kerning: allow a thousandth for very long lines
            let eps = 0.5 + 0.001 * s.width().max(s.height());
            if b.left() < -eps || b.top() < -eps || b.right() > s.width() + eps || b.bottom() > s.height() + eps {
                problems.push(format!("{id}: content {:.1},{:.1}..{:.1},{:.1} reaches outside the {:.1} x {:.1} viewBox", b.left(), b.top(), b.right(), b.bottom(), s.width(), s.height()));
            }
        }
    }
}

#[test]
fn every_accepted_mindmap_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/mindmap.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        // the texts at Mermaid's size limit are drawn in two themes only: they take long to rasterise
        let themes = if src.len() > 10_000 { &THEMES[..2] } else { &THEMES[..] };
        for theme in themes {
            match diagrid::mindmap::render(src, theme, false) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => {
                    drawn += 1;
                    check(id, &r.svg, &mut problems);
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn absurd_inputs_draw() {
    let flat = format!("mindmap\n  root\n{}", (0..5000).map(|i| format!("    node{i}\n")).collect::<String>());
    let deep: String = format!("mindmap\n{}", (0..90).map(|i| format!("{}n{i}\n", " ".repeat(i + 1))).collect::<String>());
    let long = format!("mindmap\n  root\n    {}\n    b[{}]\n", "x".repeat(20_000), "word ".repeat(3_000));
    let shapes = "mindmap\n  r\n    a[x]\n    b(x)\n    c((x))\n    d))x((\n    e)x(\n    f{{x}}\n    g\n      ::icon(fa fa-x)\n    h((i))\n      ::icon(a\nb)\n    ::icon(q)\n";
    let cases: Vec<(&str, String)> = vec![
        ("empty", "mindmap\n".into()),
        ("one", "mindmap\n  a".into()),
        ("one-shape-only", "mindmap\n  ((a))".into()),
        ("flat 5000", flat),
        ("deep 90", deep),
        ("long", long),
        ("shapes", shapes.into()),
        ("breaks", "mindmap\n  r\n    \"a<br>b<br/>c\"\n    x\\ny\n    <b>t</b> <i>u</i>\n".into()),
        ("md", "mindmap\n  r\n    \"`a **b** _c_ *d*`\"\n    a[\"`- x\n- y`\"]\n".into()),
        ("config", "%%{init: {\"mindmap\": {\"padding\": 0, \"maxNodeWidth\": 1, \"colorBy\": \"depth\"}}}%%\nmindmap\n  a\n    b\n".into()),
        ("bad config", "%%{init: {\"mindmap\": {\"padding\": -3, \"maxNodeWidth\": \"x\"}}}%%\nmindmap\n  a\n    b\n".into()),
        ("unicode", "mindmap\n  日本語\n    😀 \u{a0}x\n".into()),
    ];
    let mut problems = vec![];
    for (id, src) in &cases {
        for theme in THEMES {
            match diagrid::mindmap::render(src, theme, false) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => {
                    if !id.starts_with("flat") && !id.starts_with("deep") && !id.starts_with("long") {
                        check(id, &r.svg, &mut problems);
                    } else if non_finite(&r.svg) {
                        problems.push(format!("{id}: non-finite"));
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{}", problems.join("\n"));
}

/// a number written as NaN or inf (a standalone word, so labels such as "info" do not count)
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
