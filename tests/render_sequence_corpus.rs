//! Every sequence diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN), valid (resvg can read it), and has nothing outside its viewBox, in
//! several themes (both the redux and the classic geometry, light and dark); and absurd inputs
//! (huge counts, empty, one element, deeply nested) neither panic nor overflow.

use serde_json::Value;

struct Opts {
    opt: resvg::usvg::Options,
    fonts: resvg::usvg::FontdbResolver,
}

fn options() -> Opts {
    let mut opt = resvg::usvg::Options::default();
    opt.font_family = "Arimo".into();
    let fonts = resvg::usvg::FontdbResolver::new(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_font_data(include_bytes!("../assets/Arimo.ttf").to_vec());
        db
    });
    Opts { opt, fonts }
}

/// a number written as NaN or inf
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'C')) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'C' | b'Z'))
        })
    })
}

fn check(id: &str, svg: &str, o: &Opts, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id}: non-finite number in the SVG"));
        return;
    }
    match resvg::usvg::Tree::from_str(svg, &o.opt, &resvg::usvg::Resolvers { font: &o.fonts, ..Default::default() }) {
        Err(e) => problems.push(format!("{id}: invalid svg: {e}")),
        Ok(tree) => {
            let size = tree.size();
            let Some(b) = tree.root().abs_bounding_box() else { return };
            // the viewBox begins at the tree's origin; allow a pixel for anti-aliasing and strokes
            let eps = 1.5;
            if b.left() < -eps || b.top() < -eps || b.right() > size.width() + eps || b.bottom() > size.height() + eps {
                problems.push(format!("{id}: drawing {:.1},{:.1} to {:.1},{:.1} leaves the {:.1} x {:.1} view box", b.left(), b.top(), b.right(), b.bottom(), size.width(), size.height()));
            }
        }
    }
}

#[test]
fn every_accepted_sequence_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/sequence.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = options();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in ["default", "dark", "forest", "midnight", "paper", "mono"] {
            match diagrid::sequence::render(src, theme, false) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    check(&format!("{id} [{theme}]"), &r.svg, &opt, &mut problems);
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn absurd_inputs_draw_without_panics() {
    let opt = options();
    let mut cases: Vec<(String, String)> = vec![
        ("header only".into(), "sequenceDiagram".into()),
        ("one participant".into(), "sequenceDiagram\n  participant A".into()),
        ("one message".into(), "sequenceDiagram\n  A->>B: hi".into()),
        ("one self message".into(), "sequenceDiagram\n  A->>A: hi".into()),
        ("title only".into(), "sequenceDiagram\n  title T".into()),
        ("empty note".into(), "sequenceDiagram\n  A->>B:\n  note over A:\n  loop\n  end".into()),
        ("empty frames".into(), "sequenceDiagram\n  loop\n  end\n  alt\n  else\n  end\n  rect red\n  end\n  box\n  end".into()),
        ("hidden unused".into(), "%%{init: {\"sequence\": {\"hideUnusedParticipants\": true}}}%%\nsequenceDiagram\n  participant A\n  participant B\n  participant C\n  B->>C: x".into()),
        ("zero sizes".into(), "---\nconfig:\n  sequence:\n    width: 0\n    height: 0\n    actorMargin: 0\n    boxMargin: 0\n    wrapPadding: 0\n    diagramMarginX: 0\n---\nsequenceDiagram\n  A->>B: hi\n  note over A,B: n".into()),
        ("huge sizes".into(), "---\nconfig:\n  sequence:\n    width: 9999\n    actorMargin: 9999\n---\nsequenceDiagram\n  A->>B: hi".into()),
        ("long label".into(), format!("sequenceDiagram\n  A->>B: {}\n  note over A: {}", "word ".repeat(2000), "x".repeat(5000))),
        ("wrapped".into(), format!("sequenceDiagram\n  A->>B: wrap: {}\n  note right of B: wrap: {}", "long ".repeat(400), "y".repeat(300))),
        ("all kinds".into(), "sequenceDiagram\n  autonumber 0.5 0.25\n  participant A@{type: queue}\n  participant B@{type: collections}\n  A-)B: x\n  A()->>()B: y\n  A<<-->>B: z\n  A--|\\B: w\n  B\\\\--A: v\n  B/|-A: u".into()),
    ];
    // deep nesting, up to Mermaid's limit
    let mut deep = String::from("sequenceDiagram\n");
    for i in 0..99 {
        deep.push_str(&format!("loop L{i}\n"));
    }
    deep.push_str("A->>B: x\n");
    for _ in 0..99 {
        deep.push_str("end\n");
    }
    cases.push(("99 nested loops".into(), deep));
    // many participants and messages
    let mut many = String::from("sequenceDiagram\n  autonumber\n");
    for i in 0..300 {
        many.push_str(&format!("  P{i}->>P{}: m{i}\n  Note over P{i}: n\n", (i * 7 + 3) % 300));
    }
    cases.push(("300 participants".into(), many));
    let mut long = String::from("sequenceDiagram\n");
    for i in 0..4000 {
        long.push_str(&format!("  A->>+B: m{i}\n  B-->>-A: r{i}\n"));
    }
    cases.push(("8000 messages".into(), long));
    let mut problems = vec![];
    for (id, src) in &cases {
        for theme in ["default", "forest"] {
            match diagrid::sequence::render(src, theme, false) {
                Err(e) => problems.push(format!("{id}: {e}")),
                Ok(r) => check(&format!("{id} [{theme}]"), &r.svg, &opt, &mut problems),
            }
        }
    }
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
    // past Mermaid's nesting limit is an error, not a stack overflow
    let mut deeper = String::from("sequenceDiagram\n");
    for _ in 0..1000 {
        deeper.push_str("loop x\n");
    }
    assert!(diagrid::sequence::render(&deeper, "default", false).is_err());
}
