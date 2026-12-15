//! Parse a gitGraph file and print the model as JSON (or the error).
//!   cargo run --release --example gitgraph_parse -- in.mmd
fn main() {
    let path = std::env::args().nth(1).expect("usage: gitgraph_parse in.mmd");
    let src = std::fs::read_to_string(&path).expect("readable file");
    match diagrid::gitgraph::parse(&src) {
        Ok(d) => println!("{}", serde_json::to_string_pretty(&d).unwrap()),
        Err(e) => println!("error: {e}"),
    }
}
