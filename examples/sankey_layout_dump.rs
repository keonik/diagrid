fn main() {
    let src = std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
    let (n, l) = diagrid::sankey::layout_boxes(&src).unwrap();
    println!("{n:?}");
    println!("{l:.2?}");
}
