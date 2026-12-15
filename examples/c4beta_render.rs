//! Draw a Mermaid c4-beta diagram and print the phase timings.
//!   cargo run --release --example c4beta_render -- in.mmd out.svg [--theme default] [--fast]
fn main() {
    let mut args = std::env::args().skip(1);
    let (Some(input), Some(output)) = (args.next(), args.next()) else {
        eprintln!("usage: c4beta_render in.mmd out.svg [--theme default|forest|dark|neutral] [--fast]");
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
    match diagrid::c4beta::render(&src, &theme, fast) {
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
                let tree = resvg::usvg::Tree::from_str(&r.svg, &opt, &resolvers).expect("our SVG parses");
                let size = tree.size().to_int_size();
                let mut pm = resvg::tiny_skia::Pixmap::new((size.width() as f32 * 1.3).ceil() as u32, (size.height() as f32 * 1.3).ceil() as u32).expect("pixmap");
                resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(1.3, 1.3), &mut pm.as_mut());
                std::fs::write(&output, pm.encode_png().expect("png")).expect("write png");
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
            eprintln!("parse+build {a:.2} ms, layout {b:.2} ms, svg {c:.2} ms, total {:.2} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}
