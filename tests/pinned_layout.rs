//! Moving a node and drawing again: the node stays where it was put, the lines are routed around
//! the boxes, and the position survives a round trip through `.excalidraw`, SVG and JSON.

use eel::{api, flow, flowchart, pins, text::Metrics};
use serde_json::Value;

const FLOW: &str = "flowchart LR\n  A[Start] --> B{Ok?}\n  B -->|yes| C[Done]\n  B -->|no| D[Retry]\n  D --> A\n  C --> E[End]\n  D --> E\n";
const CLASS: &str = "classDiagram\n  Animal <|-- Dog\n  Animal <|-- Cat\n  Dog --> Bone\n  Cat --> Bone\n";
const STATE: &str = "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy : go\n  Busy --> Idle : done\n  Busy --> Failed\n  Failed --> [*]\n";

fn built(src: &str) -> (flow::Built, Metrics<'static>) {
    let m = Metrics::new(include_bytes!("../assets/Arimo.ttf"));
    let doc = flowchart::parse_with(src, &flowchart::Limits::NONE).unwrap();
    (flow::build(&doc, &m), m)
}

fn pos_of(layout: &str, id: &str) -> (f32, f32) {
    pins::parse(layout).unwrap()[id]
}

fn near(a: (f32, f32), b: (f32, f32)) -> bool {
    (a.0 - b.0).abs() < 0.11 && (a.1 - b.1).abs() < 0.11
}

/// the layout JSON of the diagram as laid out with no pins
fn natural(src: &str) -> String {
    let svg = api::render_svg_with_layout(src, "", "").unwrap();
    assert!(svg.contains("<metadata id=\"eel-layout\">"));
    svg
}

#[test]
fn a_moved_flowchart_node_stays_pinned_and_no_line_crosses_a_box() {
    let (b, m) = built(FLOW);
    let before = flow::check(&b, &m, false, None);
    assert!(before.overlaps.is_empty() && before.through_boxes.is_empty(), "{before:?}");

    // drag D (Retry) down-left, under the others, and B up to the far right
    let mut pins = pins::parse(&natural(FLOW)).unwrap();
    let home = pins["D"];
    pins.insert("D".into(), (home.0 - 120.0, home.1 + 260.0));
    let bpos = pins["B"];
    pins.insert("B".into(), (bpos.0 + 40.0, bpos.1 + 30.0));
    let after = flow::check(&b, &m, false, Some(&pins));
    assert!(after.overlaps.is_empty(), "{after:?}");
    assert!(after.through_boxes.is_empty(), "{after:?}");

    // the node is where it was put, in the layout and in the SVG that comes out
    let (_, lay, unknown) = flow::layout_pinned(&b, &m, false, Some(&pins));
    assert!(unknown.is_empty());
    let (d, bb) = (b.flow.nodes.iter().position(|n| n.id == "D").unwrap(), b.flow.nodes.iter().position(|n| n.id == "B").unwrap());
    assert!(near(lay.pos[d], pins["D"]) && near(lay.pos[bb], pins["B"]), "{:?}", lay.pos);
    let layout = serde_json::to_string(&serde_json::json!({"nodes": pins.iter().map(|(k, v)| serde_json::json!({"id": k, "x": v.0, "y": v.1})).collect::<Vec<_>>()})).unwrap();
    let svg = api::render_svg_with_layout(FLOW, "", &layout).unwrap();
    assert!(near(pos_of(&svg, "D"), pins["D"]) && near(pos_of(&svg, "B"), pins["B"]));
    // and feeding that SVG back changes nothing
    assert_eq!(api::render_svg_with_layout(FLOW, "", &svg).unwrap(), svg);
}

#[test]
fn lines_go_around_a_box_dragged_onto_their_path() {
    // B sits between A and C; drag D (not on the chain) right into the gap between B and C
    let src = "flowchart LR\n  A --> B --> C\n  A --> D\n";
    let (b, m) = built(src);
    let nat = pins::parse(&natural(src)).unwrap();
    let mut pins = pins::Pins::new();
    let (bx, by) = nat["B"];
    pins.insert("D".into(), (bx, by));
    // D now sits on B itself: B is unpinned, so it must be moved clear and the lines re-routed
    let c = flow::check(&b, &m, false, Some(&pins));
    assert!(c.overlaps.is_empty() && c.through_boxes.is_empty(), "{c:?}");
}

#[test]
fn without_a_layout_the_output_is_the_same_as_before() {
    for src in [FLOW, CLASS, STATE] {
        let plain = api::render_svg(src, "").unwrap();
        assert!(!plain.contains("eel-layout"), "metadata leaked into the plain SVG");
        // the layout that was just computed is a fixed point
        let with = api::render_svg_with_layout(src, "", "").unwrap();
        let strip = |s: &str| {
            let a = s.find("<metadata id=\"eel-layout\">").unwrap();
            let z = a + s[a..].find("</metadata>").unwrap() + "</metadata>".len();
            format!("{}{}", &s[..a], &s[z..])
        };
        assert_eq!(strip(&with), plain);
        assert_eq!(strip(&api::render_svg_with_layout(src, "", &with).unwrap()), plain, "re-reading its own layout moved something");
    }
}

/// moves the node `id` by (dx, dy) in an Excalidraw scene, the way a drag does
fn drag(scene: &str, id: &str, dx: f64, dy: f64) -> String {
    let mut v: Value = serde_json::from_str(scene).unwrap();
    let mut hit = 0;
    for el in v["elements"].as_array_mut().unwrap() {
        if el.pointer("/customData/eel/pin/id").and_then(Value::as_str) == Some(id) {
            el["x"] = (el["x"].as_f64().unwrap() + dx).into();
            el["y"] = (el["y"].as_f64().unwrap() + dy).into();
            hit += 1;
        }
    }
    assert_eq!(hit, 1, "node {id} not found (once) in the scene");
    v.to_string()
}

fn round_trip(src: &str, id: &str, dx: f64, dy: f64) {
    let scene = api::to_excalidraw(src).unwrap();
    let home = pos_of(&scene, id);
    let dragged = drag(&scene, id, dx, dy);
    let want = (home.0 + dx as f32, home.1 + dy as f32);
    assert!(near(pos_of(&dragged, id), want));

    // re-render from the dragged file: SVG, .excalidraw and .excalidraw.svg all keep the node there
    let svg = api::render_svg_with_layout(src, "", &dragged).unwrap();
    assert!(near(pos_of(&svg, id), want), "svg: {:?} want {want:?}", pos_of(&svg, id));
    let again = api::to_excalidraw_with_layout(src, &dragged).unwrap();
    assert!(near(pos_of(&again, id), want), "excalidraw: {:?} want {want:?}", pos_of(&again, id));
    let both = api::to_excalidraw_svg_with_layout(src, "", &dragged).unwrap();
    assert!(near(pos_of(&both, id), want), "excalidraw.svg");
    // the other nodes did not go anywhere they were not sent (unpinned ones may be nudged clear)
    let others = pins::parse(&again).unwrap();
    assert_eq!(others.len(), pins::parse(&scene).unwrap().len());
    // a second pass over the new file is stable
    assert!(near(pos_of(&api::to_excalidraw_with_layout(src, &again).unwrap(), id), want));
}

#[test]
fn a_flowchart_dragged_in_excalidraw_keeps_its_position() {
    round_trip(FLOW, "D", -80.0, 230.0);
}

#[test]
fn a_class_diagram_dragged_in_excalidraw_keeps_its_position() {
    round_trip(CLASS, "Bone", 160.0, -120.0);
}

#[test]
fn a_state_diagram_dragged_in_excalidraw_keeps_its_position() {
    round_trip(STATE, "Failed", 200.0, -150.0);
}

#[test]
fn a_flowchart_json_layout_and_unknown_ids() {
    let svg = api::render_svg_with_layout(FLOW, "", r#"{"nodes":[{"id":"E","x":500,"y":400},{"id":"nope","x":1,"y":1}]}"#).unwrap();
    assert!(near(pos_of(&svg, "E"), (500.0, 400.0)));
    assert!(api::render_svg_with_layout(FLOW, "", "{").is_err());
    assert!(api::render_svg_with_layout(FLOW, "", r#"{"nodes":[{"id":"E","x":"a","y":1}]}"#).unwrap_err().contains("finite"));
    assert!(api::render_svg_with_layout("pie\n \"a\": 1", "", "").unwrap_err().contains("cannot be given a layout"));
}

#[test]
fn an_er_diagram_takes_its_layout_as_text_too() {
    let er = "erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  ORDER ||--|{ ITEM : has\n";
    let svg = api::render_svg(er, "").unwrap();
    assert!(api::render_svg_with_layout(er, "", &svg).is_ok());
    let scene = api::to_excalidraw(er).unwrap();
    assert!(api::render_svg_with_layout(er, "", &scene).is_ok());
}

// ---- how the re-routed lines look: counted, not eyeballed

/// the natural layout with the nodes in `moves` shifted by (dx, dy), or sent to another node's place
fn dragged(src: &str, moves: &[(&str, Result<(f32, f32), &str>)]) -> pins::Pins {
    let nat = pins::parse(&natural(src)).unwrap();
    let mut p = nat.clone();
    for (id, mv) in moves {
        let to = match mv {
            Ok((dx, dy)) => (nat[*id].0 + dx, nat[*id].1 + dy),
            Err(other) => nat[*other],
        };
        p.insert(id.to_string(), to);
    }
    p
}

fn measure(src: &str, pins: &pins::Pins) -> flow::Check {
    let (b, m) = built(src);
    flow::check(&b, &m, false, Some(pins))
}

const SHIP: &str = "flowchart TD\n  A[Start] --> B{Valid?}\n  B -->|yes| C[Save]\n  B -->|no| D[Show error]\n  D --> A\n  C --> E[Done]\n";
const PIPE: &str = "flowchart LR\n  A[Plan] --> B[Build]\n  B --> C[Test]\n  C --> D[Ship]\n  A --> C\n  B --> D\n";
const SWAP: &str = "flowchart TD\n  A[Request] --> B[Auth]\n  A --> C[Cache]\n  B --> D[Handler]\n  C --> D\n  D --> E[Reply]\n";

#[test]
fn dragged_flowcharts_are_routed_cleanly() {
    let cases: Vec<(&str, &str, pins::Pins)> = vec![
        ("sideways", SHIP, dragged(SHIP, &[("D", Ok((330.0, 40.0)))])),
        ("two moved", SHIP, dragged(SHIP, &[("D", Ok((260.0, -20.0))), ("C", Ok((-60.0, 170.0)))])),
        ("past a neighbour", PIPE, dragged(PIPE, &[("B", Ok((330.0, 0.0)))])),
        ("swapped", SWAP, dragged(SWAP, &[("B", Err("D")), ("D", Err("B"))])),
    ];
    for (name, src, pins) in cases {
        let c = measure(src, &pins);
        let edges = c.edges;
        assert!(c.overlaps.is_empty(), "{name}: {c:?}");
        assert!(c.through_boxes.is_empty(), "{name}: {c:?}");
        assert_eq!(c.shared_ports, 0, "{name}: two lines meet a box at one point: {c:?}");
        assert_eq!(c.parallel_overlaps, 0, "{name}: lines run alongside each other: {c:?}");
        assert!(c.crossings <= 2, "{name}: {c:?}");
        assert!(c.bends <= 2 * edges, "{name}: {c:?}");
        assert!(c.worst_excess_pct < 30.0, "{name}: an edge is a detour: {c:?}");
        assert!(c.excess_length_pct < 10.0, "{name}: {c:?}");
    }
}

#[test]
fn the_metric_sees_what_it_counts() {
    // an untouched layout has nothing to report; a box dragged onto another is reported, not hidden
    let (b, m) = built("flowchart LR\n  A --> B\n  A --> C\n");
    let c = flow::check(&b, &m, false, None);
    assert_eq!((c.shared_ports, c.parallel_overlaps), (0, 0), "{c:?}");
    let mut pins = pins::parse(&natural("flowchart LR\n  A --> B\n  A --> C\n")).unwrap();
    let cpos = pins["C"];
    pins.insert("B".into(), cpos);
    let c = flow::check(&b, &m, false, Some(&pins));
    assert!(!c.overlaps.is_empty(), "{c:?}");
}

// ---- class and state diagrams: right-angled lines, measured on the lines as drawn

type Drag = Vec<(&'static str, Result<(f32, f32), &'static str>)>;

const STATE_SIDEWAYS: &str = "stateDiagram-v2\n  [*] --> Idle\n  Idle --> Busy : go\n  Busy --> Idle : done\n  Busy --> Failed\n  Failed --> [*]\n";
const STATE_PAST: &str = "stateDiagram-v2\n  [*] --> Plan\n  Plan --> Build\n  Build --> Test\n  Test --> Ship\n  Plan --> Test\n  Build --> Ship\n  Ship --> [*]\n";
const STATE_SWAP: &str = "stateDiagram-v2\n  [*] --> Request\n  Request --> Auth\n  Request --> Cache\n  Auth --> Handler\n  Cache --> Handler\n  Handler --> Reply\n  Reply --> [*]\n";
const CLASS_SIDEWAYS: &str = "classDiagram\n  Animal <|-- Dog\n  Animal <|-- Cat\n  Dog --> Bone\n  Cat --> Bone\n";
const CLASS_PAST: &str = "classDiagram\n  Plan --> Build\n  Build --> Test\n  Test --> Ship\n  Plan --> Test\n  Build --> Ship\n";
const CLASS_SWAP: &str = "classDiagram\n  Request --> Auth\n  Request --> Cache\n  Auth --> Handler\n  Cache --> Handler\n  Handler --> Reply\n";

fn scenarios() -> Vec<(&'static str, &'static str, Drag)> {
    vec![
        ("state sideways", STATE_SIDEWAYS, vec![("Failed", Ok((340.0, 60.0)))]),
        ("state past a neighbour", STATE_PAST, vec![("Build", Ok((260.0, 120.0)))]),
        ("state swapped", STATE_SWAP, vec![("Auth", Err("Handler")), ("Handler", Err("Auth"))]),
        ("class sideways", CLASS_SIDEWAYS, vec![("Cat", Ok((300.0, 60.0)))]),
        ("class past a neighbour", CLASS_PAST, vec![("Build", Ok((300.0, 170.0)))]),
        ("class swapped", CLASS_SWAP, vec![("Auth", Err("Handler")), ("Handler", Err("Auth"))]),
    ]
}

fn measure_drawn(src: &str, pins: Option<&pins::Pins>) -> flow::Check {
    if src.starts_with("classDiagram") { eel::class::check(src, false, pins) } else { eel::state::check(src, false, pins) }.unwrap()
}

#[test]
fn dragged_class_and_state_diagrams_are_routed_cleanly() {
    for (name, src, moves) in scenarios() {
        let pins = dragged(src, &moves);
        let c = measure_drawn(src, Some(&pins));
        assert!(c.overlaps.is_empty(), "{name}: {c:?}");
        assert!(c.through_boxes.is_empty(), "{name}: {c:?}");
        assert_eq!(c.loose_ends, 0, "{name}: an arrowhead is off its box: {c:?}");
        assert_eq!(c.border_hugs, 0, "{name}: a line runs along a border: {c:?}");
        assert_eq!(c.shared_ports, 0, "{name}: two lines meet a box at one point: {c:?}");
        assert_eq!(c.parallel_overlaps, 0, "{name}: lines run alongside each other: {c:?}");
        assert!(c.crossings <= 1, "{name}: {c:?}");
        assert!(c.bends <= 2 * c.edges, "{name}: {c:?}");
        assert!(c.worst_excess_pct < 30.0, "{name}: an edge is a detour: {c:?}");
        assert!(c.excess_length_pct < 10.0, "{name}: {c:?}");
    }
}

#[test]
fn an_undragged_class_or_state_diagram_reports_nothing_wrong() {
    for src in [STATE_SIDEWAYS, STATE_PAST, STATE_SWAP, CLASS_SIDEWAYS, CLASS_PAST, CLASS_SWAP] {
        let c = measure_drawn(src, None);
        assert!(c.overlaps.is_empty() && c.through_boxes.is_empty() && c.loose_ends == 0, "{c:?}");
        // a pin where the layout put the node is the same drawing
        let same = pins::parse(&natural(src)).unwrap();
        let again = measure_drawn(src, Some(&same));
        assert_eq!(serde_json::to_string(&c).unwrap(), serde_json::to_string(&again).unwrap());
    }
}

#[test]
fn a_dragged_state_stays_where_it_was_put_and_its_lines_meet_the_box() {
    // the line that ran along the top of Failed with its arrowhead floating above it
    let pins = dragged(STATE_SIDEWAYS, &[("Failed", Ok((340.0, 60.0)))]);
    let layout = serde_json::to_string(&serde_json::json!({"nodes": pins.iter().map(|(k, v)| serde_json::json!({"id": k, "x": v.0, "y": v.1})).collect::<Vec<_>>()})).unwrap();
    let svg = api::render_svg_with_layout(STATE_SIDEWAYS, "", &layout).unwrap();
    assert!(near(pos_of(&svg, "Failed"), pins["Failed"]));
    // a second pass over its own output changes nothing
    assert_eq!(api::render_svg_with_layout(STATE_SIDEWAYS, "", &svg).unwrap(), svg);
}
