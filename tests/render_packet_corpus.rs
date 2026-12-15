//! Every packet diagram Mermaid's parser accepts must also draw: parse, lay out and write an SVG
//! that is finite (no NaN), valid (resvg can read it) and inside its viewBox, in several themes;
//! and absurd inputs must neither panic nor overflow.

mod flows_common;

use serde_json::Value;

const THEMES: [&str; 4] = ["default", "dark", "forest", "midnight"];

#[test]
fn every_accepted_packet_diagram_draws_a_valid_svg() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/packet.json")).unwrap();
    let cases: Vec<Value> = serde_json::from_str(&text).unwrap();
    let opt = flows_common::options();
    let (mut drawn, mut problems) = (0, vec![]);
    for case in &cases {
        if !case["ok"].as_bool().unwrap_or(false) {
            continue;
        }
        let id = case["id"].as_str().unwrap_or("?");
        let src = case["source"].as_str().unwrap();
        for (k, theme) in THEMES.iter().enumerate() {
            match diagrid::packet::render(src, theme, k % 2 == 1) {
                Err(e) => problems.push(format!("{id} [{theme}]: {e}")),
                Ok(r) => {
                    drawn += 1;
                    for p in flows_common::problems(&r.svg, &opt, 1.0) {
                        problems.push(format!("{id} [{theme}]: {p}"));
                    }
                }
            }
        }
    }
    eprintln!("drew {drawn} diagrams, {} problems", problems.len());
    assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.iter().take(30).cloned().collect::<Vec<_>>().join("\n"));
}

#[test]
fn absurd_inputs_do_not_panic() {
    let opt = flows_common::options();
    let mut srcs: Vec<String> = vec![
        "packet\n0: \"a\"".into(),
        "packet\n0-99999999999: \"x\"".into(),
        "packet\n0-31: \"a very long label that cannot possibly fit into this little piece of a packet row\\nsecond line\"".into(),
        "packet\n0: \"a very long label\"\n1: \"<br>b<br>c<br>d\"".into(),
        "packet\ntitle a<br>b<br>c\n0-7: \"x\"".into(),
        "---\nconfig:\n  packet:\n    bitsPerRow: 1\n    bitWidth: 1e9\n    rowHeight: 0\n    showBits: false\n    bitOrder: descending\n---\npacket\n0-3: \"x\"".into(),
        "---\nconfig:\n  packet:\n    bitsPerRow: 4\n    paddingX: 500\n    bitOrder: descending\n---\npacket\n0-9: \"x\"\n10: \"y\"".into(),
        "packet\naccTitle: t\naccDescr: d\n0: \"\\u00e9 \\\\ ' < & >\"".into(),
    ];
    srcs.push(std::iter::once("packet".to_string()).chain((0..5000).map(|i| format!("{i}: \"b{i}\""))).collect::<Vec<_>>().join("\n"));
    for (k, src) in srcs.iter().enumerate() {
        for theme in THEMES {
            let r = diagrid::packet::render(src, theme, false).unwrap_or_else(|e| panic!("case {k}: {e}"));
            let p = flows_common::problems(&r.svg, &opt, 1.0);
            assert!(p.is_empty(), "case {k} [{theme}]: {p:?}");
        }
    }
    // a width no picture can have is an error
    assert!(diagrid::packet::render("---\nconfig:\n  packet:\n    bitsPerRow: 1000000000000\n---\npacket\n0: \"x\"", "default", false).is_err());
}

#[test]
fn empty_and_broken_input_is_an_error_not_a_panic() {
    for src in ["", "x", "packet\n0: x", "packet\n5: \"a\""] {
        assert!(diagrid::packet::render(src, "default", false).is_err(), "{src:?}");
    }
}

#[test]
fn a_diagram_without_fields_draws() {
    for src in ["packet", "packet\n", "packet\ntitle only"] {
        let r = diagrid::packet::render(src, "default", false).unwrap();
        assert!(flows_common::problems(&r.svg, &flows_common::options(), 1.0).is_empty(), "{src:?}");
    }
}
