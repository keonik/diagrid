//! Draw a Mermaid Wardley map and print the phase timings.
//!   cargo run --release --example wardley_render -- in.mmd out.svg [--theme default] [--fast]
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: wardley_render in.mmd out.svg [--theme default|forest|dark|neutral] [--fast]");
        std::process::exit(2);
    };
    let (mut theme, mut fast) = ("default".to_string(), false);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--theme" => theme = args.next().unwrap_or_default(),
            "--fast" => fast = true,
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
    match diagrid::wardley::render(&src, &theme, fast) {
        Ok(r) => {
            std::fs::write(&output, &r.svg).unwrap_or_else(|e| {
                eprintln!("{output}: {e}");
                std::process::exit(1);
            });
            for n in &r.notes {
                eprintln!("note: {n}");
            }
            eprintln!("{} bytes in {:.2} ms (parse {:.2}, draw {:.2})", r.svg.len(), t.elapsed().as_secs_f64() * 1e3, r.phases.0, r.phases.2);
        }
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    }
}
