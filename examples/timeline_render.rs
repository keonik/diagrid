//! Draw a Mermaid user timeline and print the phase timings.
//!   cargo run --release --example timeline_render -- in.mmd out.svg [--theme default]
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: timeline_render in.mmd out.svg [--theme default|forest|dark|neutral|…]");
        std::process::exit(2);
    };
    let mut theme = "default".to_string();
    while let Some(a) = args.next() {
        match a.as_str() {
            "--theme" => theme = args.next().unwrap_or_default(),
            other => {
                eprintln!("unknown option {other}");
                std::process::exit(2);
            }
        }
    }
    let t = std::time::Instant::now();
    let src = std::fs::read_to_string(&input).unwrap_or_else(|e| {
        eprintln!("{input}: {e}");
        std::process::exit(1);
    });
    match diagrid::timeline::render(&src, &theme, false) {
        Ok(r) => {
            std::fs::write(&output, &r.svg).unwrap_or_else(|e| {
                eprintln!("{output}: {e}");
                std::process::exit(1);
            });
            for n in &r.notes {
                eprintln!("note: {n}");
            }
            let (a, _, c) = r.phases;
            eprintln!("parse {a:.2} ms, svg {c:.2} ms, total {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
