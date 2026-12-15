fn main() {
    let src = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    match diagrid::mindmap::parse(&src) {
        Ok(d) => println!("{} {}", d.color_by, d.nodes.iter().map(|n| format!("{:?}:{:?}", n.id, n.section)).collect::<Vec<_>>().join(",")),
        Err(e) => println!("ERR {e}"),
    }
}
