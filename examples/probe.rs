fn main() {
    let which = std::env::args().nth(1).unwrap();
    let src = std::env::args().nth(2).unwrap().replace("\\n", "\n");
    let r = match which.as_str() {
        "packet" => diagrid::packet::parse(&src).map(|d| format!("{}", serde_json::to_string(&d).unwrap())),
        "sankey" => diagrid::sankey::parse(&src).map(|d| format!("{}", serde_json::to_string(&d).unwrap())),
        _ => Err("?".into()),
    };
    println!("{r:?}");
}
