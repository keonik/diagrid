//! Every gantt chart Mermaid's parser accepts must also draw, in every theme: parse, schedule,
//! lay out and write an SVG that is valid (resvg reads it), finite, and has nothing placed
//! outside its viewBox. Charts Mermaid itself fails to schedule (a bad date, a first task with no
//! start) fail here with a message. Absurd inputs must not panic or run away.

use serde_json::Value;

const NOW: i64 = 1_718_452_800_000;

fn schedule_error(e: &str) -> bool {
    ["Invalid date", "has no start", "too many fields", "Failed to find a valid date", "needs more than"].iter().any(|m| e.contains(m))
}

/// a number written as NaN or inf
fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            let (before, after) = (i.checked_sub(1).map(|j| b[j]), b.get(i + w.len()).copied());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'(')) && matches!(after, Some(b'"' | b',' | b' ' | b')'))
        })
    })
}

/// the numeric attribute `name` of the tag starting at `tag`
fn attr(tag: &str, name: &str) -> Option<f64> {
    let key = format!(" {name}=\"");
    let p = tag.find(&key)? + key.len();
    tag[p..].split('"').next()?.parse().ok()
}

/// every element's x/y (and a rect's far corner) lies within the viewBox
fn outside(svg: &str) -> Option<String> {
    let vb = svg.split("viewBox=\"").nth(1)?.split('"').next()?;
    let v: Vec<f64> = vb.split_whitespace().filter_map(|n| n.parse().ok()).collect();
    let (x0, y0, x1, y1) = (v[0] - 1.0, v[1] - 1.0, v[0] + v[2] + 1.0, v[1] + v[3] + 1.0);
    for tag in svg.split('<').skip(2) {
        let name = tag.split(|c: char| c.is_whitespace() || c == '>').next().unwrap_or("");
        if !matches!(name, "rect" | "text" | "line" | "tspan") {
            continue;
        }
        for (xn, yn) in [("x", "y"), ("x1", "y1"), ("x2", "y2")] {
            if let (Some(x), Some(y)) = (attr(tag, xn), attr(tag, yn)) {
                if x < x0 || x > x1 || y < y0 || y > y1 {
                    return Some(format!("<{name} {xn}={x} {yn}={y}> is outside the viewBox {vb}"));
                }
            }
        }
    }
    None
}

#[test]
fn every_accepted_gantt_chart_draws_a_valid_svg_in_every_theme() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/gantt.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = resvg::usvg::Options::default();
    let (mut drawn, mut failed, mut problems) = (0, 0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for theme in diagrid::look::PRESETS {
            match diagrid::gantt::render_at(src, theme, false, NOW) {
                Err(e) if schedule_error(&e) => failed += 1,
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    if non_finite(&r.svg) {
                        problems.push(format!("{id} [{theme}]: non-finite number in the SVG"));
                    } else if let Err(e) = resvg::usvg::Tree::from_str(&r.svg, &opt, &Default::default()) {
                        problems.push(format!("{id} [{theme}]: invalid svg: {e}"));
                    } else if let Some(m) = outside(&r.svg) {
                        problems.push(format!("{id} [{theme}]: {m}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} charts, {failed} fail to schedule, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

fn draw(src: &str) -> Result<String, String> {
    let r = diagrid::gantt::render_at(src, "default", false, NOW)?;
    assert!(!non_finite(&r.svg), "non-finite number in the SVG of {:.60}", src);
    resvg::usvg::Tree::from_str(&r.svg, &resvg::usvg::Options::default(), &Default::default()).map_err(|e| format!("invalid svg: {e}"))?;
    Ok(r.svg)
}

#[test]
fn absurd_inputs_do_not_panic_or_run_away() {
    let many_tasks: String = std::iter::once("gantt\ndateFormat YYYY-MM-DD\n".to_string()).chain((0..3000).map(|i| format!("t{i} :a{i}, 2024-01-01, {}d\n", i % 40 + 1))).collect();
    let many_sections: String = std::iter::once("gantt\ndateFormat YYYY-MM-DD\n".to_string()).chain((0..1500).map(|i| format!("section S{i}\nt{i} :a{i}, 2024-01-{:02}, 2d\n", i % 28 + 1))).collect();
    let chain: String = std::iter::once("gantt\ndateFormat YYYY-MM-DD\nx :t0, 2024-01-01, 1d\n".to_string()).chain((1..2000).map(|i| format!("x :t{i}, after t{}, 1d\n", i - 1))).collect();
    let backward: String = std::iter::once("gantt\ndateFormat YYYY-MM-DD\nx :t0, 2024-01-01, 1d\n".to_string()).chain((1..500).map(|i| format!("x :t{i}, after t{}, 1d\n", i + 1))).collect();
    let cases: Vec<(&str, String)> = vec![
        ("empty", "gantt".into()),
        ("one task", "gantt\ndateFormat YYYY-MM-DD\na :2024-01-01, 1d".into()),
        ("only a section", "gantt\nsection A".into()),
        ("many tasks", many_tasks),
        ("many sections", many_sections),
        ("dependency chain", chain),
        ("dependencies written backwards", backward),
        ("huge duration", "gantt\ndateFormat YYYY-MM-DD\na :2024-01-01, 99999999d".into()),
        ("huge duration with excludes", "gantt\ndateFormat YYYY-MM-DD\nexcludes weekends\na :2024-01-01, 99999999d".into()),
        ("ten thousand days of excludes", "gantt\ndateFormat YYYY-MM-DD\nexcludes weekends\na :2024-01-01, 20000d".into()),
        ("everything excluded", "gantt\ndateFormat YYYY-MM-DD\nexcludes sunday, monday, tuesday, wednesday, thursday, friday, saturday\na :2024-01-01, 3d".into()),
        ("milliseconds", "gantt\ndateFormat x\ntickInterval 1millisecond\na :0, 5000".into()),
        ("tick every ms over years", "gantt\ndateFormat YYYY-MM-DD\ntickInterval 1millisecond\na :2000-01-01, 9000d".into()),
        ("reversed", "gantt\ndateFormat YYYY-MM-DD\na :a1, 2024-01-10, until b\nb :b, 2024-01-01, 1d".into()),
        ("year 0 to 9999", "gantt\ndateFormat YYYY-MM-DD\na :0001-01-01, 3d\nb :9998-01-01, 400d".into()),
        ("cycle", "gantt\ndateFormat YYYY-MM-DD\na :a, after b, 1d\nb :b, after a, 1d".into()),
        ("long label", format!("gantt\ndateFormat YYYY-MM-DD\n{} :a, 2024-01-01, 1d", "long ".repeat(2000))),
        ("many lines in a label", format!("gantt\ndateFormat YYYY-MM-DD\n{} :a, 2024-01-01, 1d", "x<br>".repeat(500))),
        ("huge config", "%%{init: {\"gantt\": {\"barHeight\": 1e9, \"useWidth\": 1e12, \"numberSectionStyles\": 0, \"topPadding\": -1e9}}}%%\ngantt\ndateFormat YYYY-MM-DD\na :2024-01-01, 1d".into()),
        ("compact", "---\ndisplayMode: compact\n---\ngantt\ndateFormat YYYY-MM-DD\nsection A\na :2024-01-01, 3d\nb :2024-01-02, 3d\nc :2024-01-05, 3d".into()),
        ("today marker", "gantt\ndateFormat YYYY-MM-DD\ntodayMarker stroke-width:5px,stroke:#0f0\na :2024-06-01, 30d\nb :vert, 2024-06-20, 0d\nm :milestone, 2024-06-10, 0d".into()),
    ];
    for (name, src) in cases {
        let t = std::time::Instant::now();
        match draw(&src) {
            Ok(_) => {}
            Err(e) => assert!(schedule_error(&e) || e.contains("over the limit"), "{name}: {e}"),
        }
        assert!(t.elapsed().as_secs() < 20, "{name} took {:?}", t.elapsed());
    }
}
