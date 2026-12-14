//! How fast the state diagram front end is, in one process: parse (preprocess, lex, parse, build the
//! model) and the whole `render`, on texts made by `scripts/gen_state.py`.
//!   python3 scripts/gen_state.py 2000 > s2000.mmd
//!   cargo run --release --example state_parse_bench -- s2000.mmd [reps=200]

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let src = std::fs::read_to_string(&args[0]).expect("read the file");
    let reps: usize = args.get(1).and_then(|r| r.parse().ok()).unwrap_or(200);
    let limits = diagrid::state::Limits::NONE;
    let mut keep = 0;
    // parse
    for _ in 0..10 {
        keep += diagrid::state::parse_with(&src, &limits).unwrap().states.len();
    }
    let t = std::time::Instant::now();
    for _ in 0..reps {
        keep += diagrid::state::parse_with(&src, &limits).unwrap().states.len();
    }
    let per = t.elapsed().as_secs_f64() / reps as f64;
    let doc = diagrid::state::parse_with(&src, &limits).unwrap();
    println!("parse: {:.3} ms for {} bytes, {} states, {} transitions ({:.0} MB/s)", per * 1000.0, src.len(), doc.states.len(), doc.transitions.len(), src.len() as f64 / per / 1e6);
    // render, by phase
    let n = (reps / 10).max(3);
    let mut ph = (0.0, 0.0, 0.0);
    for _ in 0..n {
        let r = diagrid::state::render(&src, "default", false).unwrap();
        ph.0 += r.phases.0;
        ph.1 += r.phases.1;
        ph.2 += r.phases.2;
        keep += r.svg.len();
    }
    let n = n as f64;
    println!("render: parse+build {:.2} ms, layout {:.2} ms, svg {:.2} ms", ph.0 / n, ph.1 / n, ph.2 / n);
    if keep == 0 {
        println!();
    }
}
