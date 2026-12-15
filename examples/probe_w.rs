fn main() {
    let m = diagrid::text::Metrics::new(include_bytes!("../assets/Arimo.ttf"));
    for t in ["H", "iiii", "WWWW", "World wide", "a b", "The quick brown fox", "0123456789", "Hello", "Square", "Hexagon", "Hello<br>World wide", "label"] { println!("{t}: {:.3} {:.3}", m.width(t, 16.0), m.width(t, 14.0)); }
}
