//! Lines the user shaped: bend points given in the layout are honoured, and a line that cannot
//! be drawn through them cleanly keeps its own route.
use eel::api::render_svg_with_layout;
use serde_json::{json, Value};

fn layout_of(svg: &str) -> Value {
    let at = svg.find("CDATA[").expect("layout metadata") + 6;
    let end = svg[at..].find("]]>").unwrap() + at;
    serde_json::from_str(&svg[at..end]).unwrap()
}

fn line<'a>(l: &'a Value, id: &str) -> &'a Value {
    l["edges"].as_array().unwrap().iter().find(|e| e["id"] == id).unwrap_or_else(|| panic!("no line {id}"))
}

fn pts(v: &Value) -> Vec<(f64, f64)> {
    v.as_array().unwrap().iter().map(|p| (p[0].as_f64().unwrap(), p[1].as_f64().unwrap())).collect()
}

fn with(src: &str, edges: Value) -> Value {
    layout_of(&render_svg_with_layout(src, "paper", &json!({"nodes": [], "entities": [], "edges": edges}).to_string()).unwrap())
}

const FLOW: &str = "flowchart LR\n  A[Start] -->|go| B{Ok?}\n  B --> C[Done]\n";
const CLASS: &str = "classDiagram\n  Animal <|-- Dog\n  Dog *-- Tail\n";
const STATE: &str = "stateDiagram-v2\n  [*] --> A\n  A --> B : go\n";
const ER: &str = "erDiagram\n  A ||--o{ B : has\n";

#[test]
fn lines_are_listed_with_their_routes() {
    let l = with(FLOW, json!([]));
    assert_eq!(line(&l, "A>B")["from"], "A");
    assert!(pts(&line(&l, "A>B")["route"]).len() >= 2);
    assert!(line(&l, "A>B")["via"].as_array().unwrap().is_empty());
}

#[test]
fn flowchart_line_runs_through_its_bend_point() {
    let l = with(FLOW, json!([{"id": "A>B", "via": [[100, 90]]}]));
    let e = line(&l, "A>B");
    assert_eq!(pts(&e["via"]), vec![(100.0, 90.0)]);
    assert!(pts(&e["route"]).contains(&(100.0, 90.0)));
    // the other line is untouched
    assert!(line(&l, "B>C")["via"].as_array().unwrap().is_empty());
}

#[test]
fn right_angled_lines_stay_right_angled() {
    for (src, id, via) in [(CLASS, "Animal>Dog", json!([[35.2, 100], [90, 100], [90, 150]])), (STATE, "A>B", json!([[50, 130], [140, 130], [140, 200]]))] {
        let l = with(src, json!([{"id": id, "via": via}]));
        let e = line(&l, id);
        assert!(!e["via"].as_array().unwrap().is_empty(), "{id}: bend points dropped: {e}");
        let r = pts(&e["route"]);
        for w in r.windows(2) {
            assert!((w[0].0 - w[1].0).abs() < 0.2 || (w[0].1 - w[1].1).abs() < 0.2, "{id}: slanted leg in {r:?}");
        }
    }
}

#[test]
fn a_bend_that_cuts_through_a_box_is_dropped() {
    let src = "flowchart LR\n  A --> B\n  B --> C\n  A --> C\n";
    let nat = with(src, json!([]));
    let b = nat["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "B").unwrap();
    let (x, y) = (b["x"].as_f64().unwrap() + b["w"].as_f64().unwrap() / 2.0, b["y"].as_f64().unwrap() + b["h"].as_f64().unwrap() / 2.0);
    // a bend in the middle of B: the line A>C would cross the box
    let l = with(src, json!([{"id": "A>C", "via": [[x, y]]}]));
    assert!(line(&l, "A>C")["via"].as_array().unwrap().is_empty());
    assert_eq!(line(&l, "A>C")["route"], line(&nat, "A>C")["route"]);
}

#[test]
fn er_line_runs_through_its_bend_point() {
    let l = with(ER, json!([{"id": "A>B", "via": [[200, 200]]}]));
    let e = line(&l, "A>B");
    assert_eq!(pts(&e["via"]), vec![(200.0, 200.0)]);
    assert!(pts(&e["route"]).contains(&(200.0, 200.0)));
}

#[test]
fn bend_points_survive_the_svg_it_writes() {
    for (src, id, via) in [(FLOW, "A>B", json!([[100, 90]])), (CLASS, "Animal>Dog", json!([[35.2, 100], [90, 100], [90, 150]])), (ER, "A>B", json!([[200, 200]]))] {
        let svg = render_svg_with_layout(src, "paper", &json!({"nodes": [], "entities": [], "edges": [{"id": id, "via": via}]}).to_string()).unwrap();
        // the SVG as the layout of the next run
        let again = render_svg_with_layout(src, "paper", &svg).unwrap();
        assert_eq!(layout_of(&svg)["edges"], layout_of(&again)["edges"], "{id}");
    }
}

#[test]
fn unknown_and_unusable_bend_points_are_ignored() {
    let l = with(FLOW, json!([{"id": "X>Y", "via": [[1, 1]]}, {"id": "A>B", "via": [[-50, -50]]}]));
    assert!(line(&l, "A>B")["via"].as_array().unwrap().is_empty());
}

#[test]
fn old_layouts_without_lines_still_work() {
    let svg = render_svg_with_layout(FLOW, "paper", r#"{"nodes":[{"id":"A","x":0,"y":0}]}"#).unwrap();
    assert!(!layout_of(&svg)["nodes"].as_array().unwrap().is_empty());
}

#[test]
fn bends_and_moved_boxes_work_together() {
    // every box pinned where it is (as the page does on a drag), one of them moved, one line bent
    let nat = with(FLOW, json!([]));
    let mut nodes: Vec<Value> = nat["nodes"].as_array().unwrap().iter().map(|n| json!({"id": n["id"], "x": n["x"], "y": n["y"]})).collect();
    nodes[2]["y"] = json!(nodes[2]["y"].as_f64().unwrap() + 120.0);
    let layout = json!({"nodes": nodes, "edges": [{"id": "A>B", "via": [[100, 90]]}]}).to_string();
    let l = layout_of(&render_svg_with_layout(FLOW, "paper", &layout).unwrap());
    assert_eq!(pts(&line(&l, "A>B")["via"]), vec![(100.0, 90.0)]);
    // the line of the moved box is routed to its new place
    let c = nat["nodes"].as_array().unwrap().iter().find(|n| n["id"] == "C").unwrap()["y"].as_f64().unwrap();
    let end = *pts(&line(&l, "B>C")["route"]).last().unwrap();
    assert!(end.1 > c + 60.0, "{end:?}");
}

#[test]
fn exports_draw_the_bend() {
    let cases = [(FLOW, "A>B", json!([[100, 90]])), (CLASS, "Animal>Dog", json!([[35.2, 100], [90, 100], [90, 150]])), (STATE, "A>B", json!([[50, 130], [140, 130], [140, 200]]))];
    for (src, id, via) in cases {
        let plain = eel::api::to_excalidraw_with_layout(src, "").unwrap();
        let bent = eel::api::to_excalidraw_with_layout(src, &json!({"nodes": [], "edges": [{"id": id, "via": via}]}).to_string()).unwrap();
        assert_ne!(plain, bent, "{id}: the Excalidraw scene ignores the bend");
    }
    let er = json!({"entities": [], "edges": [{"id": "A>B", "via": [[200, 200]]}]}).to_string();
    let (plain, bent) = (eel::api::to_excalidraw_with_layout(ER, "").unwrap(), eel::api::to_excalidraw_with_layout(ER, &er).unwrap());
    assert_ne!(plain, bent);
}
