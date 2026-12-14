//! Profiling driver: renders one state diagram file in a loop so a sampler (`sample`, Instruments)
//! sees the layout as a hot steady state.
//!
//!   cargo run --release --example layered_profile -- FILE.mmd [iterations]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let src = std::fs::read_to_string(&args[0]).expect("read input");
    let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(200);
    let t = std::time::Instant::now();
    for _ in 0..n {
        let r = diagrid::state::render(&src, "default", false);
        std::hint::black_box(&r.is_ok());
    }
    eprintln!("{:.2} ms per render", t.elapsed().as_secs_f64() * 1000.0 / n as f64);
}
