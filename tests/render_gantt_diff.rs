//! The gantt chart's geometry against Mermaid 13's own SVG, on the corpus: the same bars, labels,
//! ticks, excluded runs, section titles, today line and viewBox, at the same instant (2024-06-15
//! 12:00 UTC) and in UTC. Colours are not compared (diagrid draws every colour from its theme).
//! `tests/corpus/gantt-render.json` is made by `scripts/mermaid_render_gantt.mjs`;
//! `DIAGRID_RENDER` points the same comparison at another dump.

use serde_json::Value;

const NOW: i64 = 1_718_452_800_000;

/// one SVG element: its tag, attributes and (for `<text>`) its text
struct El {
    tag: String,
    attrs: Vec<(String, String)>,
    text: String,
}

impl El {
    fn a(&self, k: &str) -> Option<&str> {
        self.attrs.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
    }
    fn f(&self, k: &str) -> f64 {
        self.a(k).and_then(|v| v.parse().ok()).unwrap_or(f64::NAN)
    }
}

fn unescape(s: &str) -> String {
    s.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&#39;", "'").replace("&amp;", "&")
}

fn scan(svg: &str) -> Vec<El> {
    let mut out = Vec::new();
    let b = svg.as_bytes();
    let mut i = 0;
    while let Some(p) = svg[i..].find('<') {
        let start = i + p + 1;
        if b.get(start) == Some(&b'/') || b.get(start) == Some(&b'!') {
            i = start;
            continue;
        }
        let name_end = svg[start..].find(|c: char| c.is_whitespace() || c == '>' || c == '/').map_or(svg.len(), |q| start + q);
        let tag = svg[start..name_end].to_string();
        let mut j = name_end;
        let mut attrs = Vec::new();
        loop {
            while j < b.len() && (b[j] as char).is_whitespace() {
                j += 1;
            }
            if j >= b.len() || b[j] == b'>' || b[j] == b'/' {
                break;
            }
            let ne = svg[j..].find('=').map_or(svg.len(), |q| j + q);
            let name = svg[j..ne].trim().to_string();
            let q = b[ne + 1];
            let ve = svg[ne + 2..].find(q as char).map_or(svg.len(), |x| ne + 2 + x);
            attrs.push((name, unescape(&svg[ne + 2..ve])));
            j = ve + 1;
        }
        let close = svg[j..].find('>').map_or(svg.len(), |q| j + q);
        let self_closed = svg[..close].ends_with('/');
        let mut text = String::new();
        let mut next = close + 1;
        if tag == "text" && !self_closed {
            let end = svg[next..].find("</text>").map_or(svg.len(), |q| next + q);
            let mut inner = String::new();
            let mut in_tag = false;
            for c in svg[next..end].chars() {
                match c {
                    '<' => in_tag = true,
                    '>' => in_tag = false,
                    c if !in_tag => inner.push(c),
                    _ => {}
                }
            }
            text = unescape(&inner);
            next = end;
        }
        // a text drawn as tspans: its position is the first tspan's
        if tag == "text" && !attrs.iter().any(|(n, _)| n == "x") {
            if let Some(p) = svg[close..].find("<tspan") {
                let rest = &svg[close + p + 6..];
                let end = rest.find('>').unwrap_or(rest.len());
                for part in rest[..end].split_whitespace() {
                    if let Some((k, v)) = part.split_once('=') {
                        if k == "x" || k == "y" {
                            attrs.push((k.to_string(), v.trim_matches('"').to_string()));
                        }
                    }
                }
            }
        }
        out.push(El { tag, attrs, text });
        i = next.min(svg.len());
    }
    out
}

/// what is compared, one line per element
fn features(svg: &str) -> Vec<String> {
    let els = scan(svg);
    let r = |v: f64| format!("{}", (v * 10.0).round() / 10.0);
    let mut out = Vec::new();
    for e in &els {
        match e.tag.as_str() {
            "svg" => {
                let vb: Vec<f64> = e.a("viewBox").unwrap_or("").split_whitespace().filter_map(|v| v.parse().ok()).collect();
                out.push(format!("viewBox {}", vb.iter().map(|v| r(*v)).collect::<Vec<_>>().join(" ")));
            }
            "rect" => {
                let class = e.a("class").unwrap_or("");
                if class.contains("exclude-range") {
                    out.push(format!("exclude {} {} {} {}", r(e.f("x")), r(e.f("y")), r(e.f("width")), r(e.f("height"))));
                } else if class.starts_with("section ") {
                    out.push(format!("band {} {} {}", r(e.f("y")), r(e.f("width")), r(e.f("height"))));
                } else if class.starts_with("task") {
                    // the shape classes, not the colour state or the slot
                    let kinds: Vec<&str> = class.split_whitespace().filter(|c| matches!(*c, "vert" | "milestone" | "clickable")).collect();
                    let state = class.split_whitespace().find(|c| c.starts_with("active") || c.starts_with("done") || c.starts_with("crit") || c.starts_with("task") && c.len() > 4).map(|c| c.trim_end_matches(|d: char| d.is_ascii_digit())).unwrap_or("");
                    out.push(format!("bar {} {state} x={} y={} w={} h={} t={}", kinds.join(","), r(e.f("x")), r(e.f("y")), r(e.f("width")), r(e.f("height")), e.a("transform").map_or(String::new(), |t| t.split(')').next().unwrap_or("").to_string() + ")")));
                }
            }
            "line" => {
                let class = e.a("class").unwrap_or("");
                if class == "today" {
                    out.push(format!("today {} {} {}", r(e.f("x1")), r(e.f("y1")), r(e.f("y2"))));
                } else if e.a("stroke").is_some() && e.a("x1") == e.a("x2") {
                    out.push(format!("tick {} {} {}", r(e.f("x1")), r(e.f("y1")), r(e.f("y2"))));
                }
            }
            "text" => {
                let class = e.a("class").unwrap_or("");
                let t = e.text.split_whitespace().collect::<Vec<_>>().join(" ");
                if class.contains("titleText") {
                    out.push(format!("title {t:?} {} {}", r(e.f("x")), r(e.f("y"))));
                } else if class.contains("sectionTitle") {
                    out.push(format!("section {t:?} {}", r(e.f("y"))));
                } else if class.contains("taskText") || class.contains("vertText") {
                    let side = if class.contains("OutsideRight") { "right" } else if class.contains("OutsideLeft") { "left" } else { "inside" };
                    out.push(format!("label {t:?} {side} {} {} {}", r(e.f("x")), r(e.f("y")), e.a("text-anchor").unwrap_or("")));
                } else if e.a("font-size") == Some("10") {
                    out.push(format!("ticklabel {t:?} {} {}", r(e.f("x")), r(e.f("y"))));
                }
            }
            _ => {}
        }
    }
    out
}

fn load() -> Vec<Value> {
    let path = std::env::var("DIAGRID_RENDER").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/gantt-render.json").to_string());
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).expect("corpus parses")
}

fn divergences() -> Vec<String> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/gantt-render-divergences.json")).unwrap_or_else(|_| "[]".into());
    serde_json::from_str::<Vec<Value>>(&text).unwrap().iter().map(|d| d["id"].as_str().unwrap().to_string()).collect()
}

#[test]
fn draws_what_mermaid_draws() {
    let known = divergences();
    let mut failures = Vec::new();
    let (mut drawn, mut errors) = (0, 0);
    for case in load() {
        let id = case["id"].as_str().unwrap();
        if known.iter().any(|k| k == id) {
            continue;
        }
        let source = case["source"].as_str().unwrap();
        let ours = diagrid::gantt::render_at(source, "default", false, NOW);
        match (case["svg"].as_str(), &ours) {
            (Some(_), Err(e)) => failures.push(format!("{id}: Mermaid draws it, we fail ({e})")),
            (None, Ok(_)) => failures.push(format!("{id}: Mermaid fails ({}), we draw it", case["error"].as_str().unwrap_or(""))),
            (None, Err(_)) => errors += 1,
            (Some(theirs), Ok(r)) => {
                drawn += 1;
                let (a, b) = (features(&r.svg), features(theirs));
                if a != b {
                    let n = a.iter().zip(&b).position(|(x, y)| x != y).unwrap_or(a.len().min(b.len()));
                    failures.push(format!("{id}: first difference at element {n} of {} / {}\n   ours:    {}\n   mermaid: {}", a.len(), b.len(), a.get(n).map_or("(none)", |s| s), b.get(n).map_or("(none)", |s| s)));
                }
            }
        }
    }
    eprintln!("{drawn} drawn, {errors} fail in both, {} diverge on purpose, {} differ", known.len(), failures.len());
    if !failures.is_empty() {
        let shown = std::env::var("DIAGRID_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(25);
        panic!("{} cases differ from Mermaid:\n{}", failures.len(), failures.iter().take(shown).cloned().collect::<Vec<_>>().join("\n"));
    }
}
