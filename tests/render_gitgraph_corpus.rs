//! Every gitGraph Mermaid's parser accepts must also draw: parse, lay out and write an SVG that
//! is finite (no NaN), valid XML that resvg can read, with every shape inside the `viewBox`, under
//! several themes and in every direction. Absurd inputs (empty, one commit, thousands of commits
//! and branches, very long names) must not panic.

use serde_json::Value;

const THEMES: [&str; 6] = ["default", "dark", "forest", "neutral", "midnight", "ember"];

fn cases() -> Vec<(String, String)> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/gitgraph.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    cases.iter().filter(|c| c["ok"].as_bool().unwrap_or(false)).map(|c| (c["id"].as_str().unwrap_or("?").to_string(), c["source"].as_str().unwrap().to_string())).collect()
}

/// a number written as NaN or inf (a standalone word, so ids such as "info" do not count)
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L')) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'A'))
        })
    })
}

/// the viewBox of an SVG as written
fn view_box(svg: &str) -> [f64; 4] {
    let at = svg.find("viewBox=\"").expect("a viewBox") + 9;
    let end = svg[at..].find('"').unwrap() + at;
    let v: Vec<f64> = svg[at..end].split(' ').map(|x| x.parse().unwrap()).collect();
    [v[0], v[1], v[2], v[3]]
}

/// every shape the SVG draws lies inside its viewBox (the first path of the tree is the canvas)
fn inside(svg: &str, tree: &resvg::usvg::Tree) -> Result<(), String> {
    fn walk(g: &resvg::usvg::Group, canvas: (f32, f32), skip: &mut bool, bad: &mut Option<String>) {
        for node in g.children() {
            match node {
                resvg::usvg::Node::Group(g) => walk(g, canvas, skip, bad),
                resvg::usvg::Node::Path(p) => {
                    if std::mem::take(skip) {
                        continue;
                    }
                    let Some(r) = p.abs_stroke_bounding_box() else { continue };
                    let eps = 0.51;
                    if r.left() < -eps || r.top() < -eps || r.right() > canvas.0 + eps || r.bottom() > canvas.1 + eps {
                        *bad = Some(format!("a shape reaches {:.1},{:.1} to {:.1},{:.1} on a {:.0}x{:.0} canvas", r.left(), r.top(), r.right(), r.bottom(), canvas.0, canvas.1));
                    }
                }
                _ => {}
            }
        }
    }
    let [_, _, w, h] = view_box(svg);
    let size = tree.size();
    if (f64::from(size.width()) - w).abs() > 1.0 || (f64::from(size.height()) - h).abs() > 1.0 {
        return Err(format!("the tree is {}x{} but the viewBox {w}x{h}", size.width(), size.height()));
    }
    let mut bad = None;
    let mut skip = true;
    walk(tree.root(), (size.width(), size.height()), &mut skip, &mut bad);
    bad.map_or(Ok(()), Err)
}

/// every text sits inside the viewBox (rotation aside: its anchor point)
fn texts_inside(svg: &str) -> Result<(), String> {
    let [x, y, w, h] = view_box(svg);
    let mut at = 0;
    while let Some(p) = svg[at..].find("<text ") {
        let start = at + p;
        let end = svg[start..].find('>').unwrap() + start;
        let tag = &svg[start..end];
        let attr = |k: &str| tag.find(&format!(" {k}=\"")).map(|i| tag[i + k.len() + 3..].split('"').next().unwrap().parse::<f64>().unwrap());
        if let (Some(tx), Some(ty)) = (attr("x"), attr("y")) {
            // rotated labels move (the text, or the group around it); only unrotated texts are checked
            let before = &svg[..start];
            let in_moved_group = before.rfind("<g ").is_some_and(|g| before[g..].find('>').is_some_and(|e| before[g..g + e].contains("transform")) && !before[g..].contains("</g>"));
            if !tag.contains("transform") && !in_moved_group && (tx < x - 0.5 || tx > x + w + 0.5 || ty < y - 0.5 || ty > y + h + 0.5) {
                return Err(format!("a text starts at {tx},{ty} outside the viewBox {x} {y} {w} {h}"));
            }
        }
        at = end;
    }
    Ok(())
}

fn check(id: &str, theme: &str, svg: &str, opt: &resvg::usvg::Options, problems: &mut Vec<String>) {
    if non_finite(svg) {
        problems.push(format!("{id} [{theme}]: non-finite number in the SVG"));
        return;
    }
    match resvg::usvg::Tree::from_str(svg, opt, &Default::default()) {
        Err(e) => problems.push(format!("{id} [{theme}]: invalid svg: {e}")),
        Ok(tree) => {
            if let Err(e) = inside(svg, &tree).and_then(|_| texts_inside(svg)) {
                problems.push(format!("{id} [{theme}]: {e}"));
            }
        }
    }
}

#[test]
fn every_accepted_gitgraph_draws_a_valid_svg() {
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut problems) = (0, vec![]);
    for (id, src) in cases() {
        for theme in THEMES {
            match diagrid::gitgraph::render(&src, theme, false) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    check(&id, theme, &r.svg, &opt, &mut problems);
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

/// the same diagram in every direction and with every option on and off
#[test]
fn every_direction_and_option_draws() {
    let body = "commit id: \"a\" tag: \"v1\" tag: \"v2\"\nbranch dev\ncommit id: \"b\" type: HIGHLIGHT\ncommit type: REVERSE\ncheckout main\nbranch \"a b\"\ncommit\ncheckout main\nmerge dev id: \"m\" tag: \"t\"\ncherry-pick id: \"b\"\nmerge \"a b\"\ncommit id: \"z\"\n";
    let opt = resvg::usvg::Options::default();
    let mut problems = vec![];
    let mut n = 0;
    for dir in ["LR", "TB", "BT"] {
        for mask in 0..16u32 {
            let flag = |k: u32, name: &str| format!("    {name}: {}\n", mask >> k & 1 == 1);
            let src = format!("---\ntitle: A title\nconfig:\n  gitGraph:\n{}{}{}{}---\ngitGraph {dir}:\n{body}", flag(0, "showBranches"), flag(1, "showCommitLabel"), flag(2, "rotateCommitLabel"), flag(3, "parallelCommits"));
            for theme in THEMES {
                match diagrid::gitgraph::render(&src, theme, false) {
                    Err(e) => problems.push(format!("{dir} {mask} [{theme}]: {e}")),
                    Ok(r) => {
                        n += 1;
                        check(&format!("{dir} {mask}"), theme, &r.svg, &opt, &mut problems);
                    }
                }
            }
        }
    }
    eprintln!("drew {n} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn absurd_inputs_do_not_panic() {
    let opt = resvg::usvg::Options::default();
    let mut problems = vec![];
    let mut inputs: Vec<(String, String)> = vec![
        ("empty".into(), "gitGraph".into()),
        ("one commit".into(), "gitGraph\ncommit".into()),
        ("only a branch".into(), "gitGraph\nbranch a".into()),
        ("only a title".into(), "gitGraph\ntitle Just a title".into()),
        ("long id".into(), format!("gitGraph\ncommit id: \"{}\"\ncommit tag: \"{}\"", "x".repeat(5000), "y".repeat(5000))),
        ("long branch".into(), format!("gitGraph\nbranch \"{}\"\ncommit", "n".repeat(3000))),
        ("entities and markup".into(), "gitGraph\ncommit id: \"a#amp;b#60;i#62;\" tag: \"#quot;<b>x</b>&\"".into()),
        ("many tags".into(), format!("gitGraph\ncommit {}", (0..200).map(|i| format!("tag: \"t{i}\"")).collect::<Vec<_>>().join(" "))),
        ("huge order".into(), "gitGraph\nbranch a order: 99999999999999999999999\ncommit".into()),
    ];
    // thousands of commits, on many branches, merged back, in every direction
    for dir in ["LR", "TB", "BT"] {
        let mut s = format!("gitGraph {dir}:\ncommit\n");
        for i in 0..400 {
            s.push_str(&format!("branch b{i}\ncommit\ncommit\ncheckout main\ncommit\nmerge b{i}\n"));
        }
        inputs.push((format!("400 branches {dir}"), s));
        let mut s = format!("gitGraph {dir}:\n");
        for i in 0..20000 {
            s.push_str(&format!("commit id: \"c{i}\"\n"));
        }
        inputs.push((format!("20000 commits {dir}"), s));
    }
    for (name, src) in inputs {
        for theme in ["default", "forest"] {
            match diagrid::gitgraph::render(&src, theme, false) {
                Err(e) => problems.push(format!("{name} [{theme}]: {e}")),
                Ok(r) => {
                    if non_finite(&r.svg) {
                        problems.push(format!("{name} [{theme}]: non-finite number"));
                    }
                    if r.svg.len() < 20_000 {
                        check(&name, theme, &r.svg, &opt, &mut problems);
                    }
                }
            }
        }
    }
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}
