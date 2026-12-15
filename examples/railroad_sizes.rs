//! Prints the viewBox of every accepted case of the railroad corpus as JSON (to compare with Mermaid's).
//!   cargo run --release --example railroad_sizes -- tests/corpus/railroad.json > sizes.json
fn main() {
    let path = std::env::args().nth(1).expect("corpus path");
    let cases: Vec<serde_json::Value> = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let mut out = serde_json::Map::new();
    for c in cases.iter().filter(|c| c["ok"].as_bool() == Some(true)) {
        if let Ok(r) = diagrid::railroad::render(c["source"].as_str().unwrap(), "default", false) {
            let vb = r.svg.split("viewBox=\"").nth(1).unwrap().split('"').next().unwrap();
            out.insert(c["id"].as_str().unwrap().to_string(), serde_json::Value::Array(vb.split(' ').map(|n| serde_json::json!(n.parse::<f64>().unwrap())).collect()));
        }
    }
    println!("{}", serde_json::Value::Object(out));
}
