//! Draw a Mermaid gantt chart and print the phase timings.
//!   cargo run --release --example gantt_render -- in.mmd out.svg|out.png [--theme default] [--now <ms since the epoch>] [--scale 2]
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: gantt_render in.mmd out.svg|out.png [--theme paper|default|forest|dark|neutral|…] [--now <ms>] [--scale 2]");
        std::process::exit(2);
    };
    let (mut theme, mut now, mut scale) = ("default".to_string(), None::<i64>, 2.0f32);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--theme" => theme = args.next().unwrap_or_default(),
            "--now" => now = args.next().and_then(|v| v.parse().ok()),
            "--scale" => scale = args.next().and_then(|v| v.parse().ok()).unwrap_or(2.0),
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
    let r = match now {
        Some(n) => diagrid::gantt::render_at(&src, &theme, false, n),
        None => diagrid::gantt::render(&src, &theme, false),
    };
    match r {
        Ok(r) => {
            if output.ends_with(".png") {
                let mut opt = resvg::usvg::Options::default();
                opt.font_family = "Arimo".to_string();
                let fonts = resvg::usvg::FontdbResolver::new(|| {
                    let mut db = resvg::usvg::fontdb::Database::new();
                    db.load_font_data(include_bytes!("../assets/Arimo.ttf").to_vec());
                    db
                });
                let resolvers = resvg::usvg::Resolvers { font: &fonts, ..Default::default() };
                let tree = resvg::usvg::Tree::from_str(&r.svg, &opt, &resolvers).expect("svg parses");
                let s = tree.size();
                let (w, h) = ((s.width() * scale).ceil() as u32, (s.height() * scale).ceil() as u32);
                let mut pm = resvg::tiny_skia::Pixmap::new(w, h).expect("pixmap");
                resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pm.as_mut());
                pm.save_png(&output).expect("png written");
            } else {
                std::fs::write(&output, &r.svg).unwrap_or_else(|e| {
                    eprintln!("{output}: {e}");
                    std::process::exit(1);
                });
            }
            for n in &r.notes {
                eprintln!("note: {n}");
            }
            let (a, b, c) = r.phases;
            eprintln!("parse+schedule {a:.2} ms, layout {b:.2} ms, svg {c:.2} ms, total {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
