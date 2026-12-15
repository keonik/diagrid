//! Render every accepted case of a corpus file to `<dir>/<n>.svg` (for comparing with Mermaid).
//!   cargo run --release --example sequence_batch -- tests/corpus/sequence.json out_dir [theme]
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let corpus: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&a[1]).unwrap()).unwrap();
    std::fs::create_dir_all(&a[2]).unwrap();
    let theme = a.get(3).map_or("default", |s| s.as_str());
    for (i, c) in corpus.as_array().unwrap().iter().enumerate() {
        if !c["ok"].as_bool().unwrap() {
            continue;
        }
        let src = c["source"].as_str().unwrap();
        let r = std::panic::catch_unwind(|| diagrid::sequence::render(src, theme, false));
        match r {
            Ok(Ok(r)) => std::fs::write(format!("{}/{i}.svg", a[2]), r.svg).unwrap(),
            Ok(Err(e)) => eprintln!("{i} {}: error {e}", c["id"]),
            Err(_) => eprintln!("{i} {}: PANIC", c["id"]),
        }
    }
}
