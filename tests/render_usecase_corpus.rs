//! Every use case diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN) and valid (resvg can read it), in both layout modes and in several
//! themes, with everything inside the viewBox. Absurd inputs must not panic.

use diagrid::usecase;
use serde_json::Value;

const THEMES: [&str; 5] = ["default", "forest", "dark", "neutral", "paper"];

fn options() -> resvg::usvg::Options {
    let mut opt = resvg::usvg::Options::default();
    opt.font_family = "Arimo".into();
    opt
}

fn parse_svg(svg: &str, opt: &resvg::usvg::Options) -> Result<resvg::usvg::Tree, String> {
    let fonts = resvg::usvg::FontdbResolver::new(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_font_data(include_bytes!("../assets/Arimo.ttf").to_vec());
        db
    });
    let resolvers = resvg::usvg::Resolvers { font: &fonts, ..Default::default() };
    resvg::usvg::Tree::from_str(svg, opt, &resolvers).map_err(|e| e.to_string())
}

/// the problems with one drawing: invalid XML, non-finite numbers, anything outside the viewBox
fn check(svg: &str, opt: &resvg::usvg::Options) -> Option<String> {
    if non_finite(svg) {
        return Some("non-finite number in the SVG".into());
    }
    match parse_svg(svg, opt) {
        Err(e) => Some(format!("invalid svg: {e}")),
        Ok(tree) => {
            let (w, h) = (tree.size().width(), tree.size().height());
            let Some(b) = tree.root().abs_stroke_bounding_box().into() else { return None };
            let b: resvg::tiny_skia::Rect = b;
            let slack = 1.5;
            if b.left() < -slack || b.top() < -slack || b.right() > w + slack || b.bottom() > h + slack {
                Some(format!("content ({:.1},{:.1})-({:.1},{:.1}) outside the {w:.1}x{h:.1} viewBox", b.left(), b.top(), b.right(), b.bottom()))
            } else {
                None
            }
        }
    }
}

#[test]
fn every_accepted_usecase_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/usecase.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = options();
    let (mut drawn, mut problems) = (0, vec![]);
    for (n, case) in cases.iter().enumerate() {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for fast in [false, true] {
            let theme = THEMES[(n + fast as usize) % THEMES.len()];
            match usecase::render(src, theme, fast) {
                Err(e) => problems.push(format!("{id}: render: {e}")),
                Ok(r) => {
                    drawn += 1;
                    if let Some(p) = check(&r.svg, &opt) {
                        problems.push(format!("{id} ({theme}): {p}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// every theme, and every direction
#[test]
fn every_theme_and_direction_draws() {
    let opt = options();
    let body = "  actor User\n  actor Admin@{ type: hollow } <<Staff>>\n  systemBoundary Shop(\"The shop\")\n    Login(Sign in)\n    Pay[Pay now]\n  end\n  User -- uses --> Login\n  Login ..> : include Pay\n  Admin --|> User\n  note for Pay \"a note\"\n  json J@{ \"a\": [1, 2], \"b\": { \"c\": true } }\n  Pay --> J\n";
    for dir in ["LR", "RL", "TB", "BT"] {
        for theme in THEMES {
            let src = format!("usecase-beta\n  direction {dir}\n{body}");
            let r = usecase::render(&src, theme, false).unwrap();
            assert_eq!(check(&r.svg, &opt), None, "{dir} {theme}");
        }
    }
}

#[test]
fn absurd_inputs_do_not_panic() {
    let opt = options();
    let mut cases: Vec<(String, String)> = vec![
        ("header only".into(), "usecase-beta".into()),
        ("one actor".into(), "usecase-beta\nactor A".into()),
        ("one use case".into(), "usecase-beta\nA".into()),
        ("self loop".into(), "usecase-beta\nA --> A".into()),
        ("empty boundary".into(), "usecase-beta\nsystemBoundary S\nend".into()),
        ("long label".into(), format!("usecase-beta\nA(\"{}\") --> B", "word ".repeat(2000))),
        ("one huge word".into(), format!("usecase-beta\nactor A(\"{}\")", "x".repeat(5000))),
        ("many relations".into(), format!("usecase-beta\n{}", (0..400).map(|i| format!("A --> U{i}\n")).collect::<String>())),
        ("parallel relations".into(), format!("usecase-beta\n{}", "A --> B\n".repeat(300))),
        ("many boundaries".into(), format!("usecase-beta\n{}", (0..100).map(|i| format!("systemBoundary S{i}\n  U{i}\nend\nU{i} --> V{i}\n")).collect::<String>())),
        ("many actors".into(), format!("usecase-beta\n{}", (0..500).map(|i| format!("actor P{i}\nP{i} --> Hub\n")).collect::<String>())),
        ("title".into(), "---\ntitle: A title\n---\nusecase-beta\nactor A\nA --> B".into()),
        ("notes on nothing".into(), "usecase-beta\nactor A\nnote for A \"x\"\nnote for A \"y\"".into()),
        ("big json".into(), format!("usecase-beta\njson J@{{ {} }}\nA --> J", (0..200).map(|i| format!("\"k{i}\": [{i}, \"v\"]")).collect::<Vec<_>>().join(", "))),
        ("long chain".into(), format!("usecase-beta\n{}", (0..300).map(|i| format!("N{i} --> N{}\n", i + 1)).collect::<String>())),
        ("minlen".into(), "usecase-beta\nA ------> B\nA --> B".into()),
    ];
    for dir in ["LR", "TB"] {
        cases.push((format!("dir {dir}"), format!("usecase-beta\ndirection {dir}\nactor A\nA -- l --> B\nB --> A")));
    }
    for (name, src) in &cases {
        for fast in [false, true] {
            let r = usecase::render(src, "default", fast).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(check(&r.svg, &opt), None, "{name}");
        }
    }
}

#[test]
fn draws_what_the_text_says() {
    let r = usecase::render("usecase-beta\n  actor User\n  User -- pays --> Checkout\n  Checkout ..> : include Pay\n  note for Pay \"hello\"\n", "default", false).unwrap();
    assert!(r.svg.starts_with("<svg") && r.svg.ends_with("</svg>"));
    assert_eq!(r.svg.matches("class=\"node usecase-").count(), 4);
    assert!(r.svg.contains(">pays<") && r.svg.contains("«include»") && r.svg.contains(">hello<"));
    assert!(r.phases.0 >= 0.0 && r.phases.1 >= 0.0 && r.phases.2 >= 0.0);
    assert!(usecase::render("usecase-beta\nA -> B", "default", true).is_err());
    assert!(usecase::render("flowchart TD\n A --> B", "default", true).is_err());
    assert!(usecase::render("usecase-beta\nA --> B", "nope", true).is_err());
}

/// a number written as NaN or inf (a standalone word whose neighbours are not letters)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q' | b'V' | b'H' | b'C') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b'V' | b'H' | b'Z' | b'C') | None)
        })
    })
}
