//! Draws a Mermaid `stateDiagram` file as SVG and prints the phase timings.
//!   cargo run --release --example state_render -- in.mmd out.svg [--theme default|forest|dark|neutral] [--fast] [--quiet]
//! `out.svg` may be `-` for no output file (timings only), or end in `.png` for a rasterised copy.

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut files = Vec::new();
    let mut theme = "default".to_string();
    let mut fast = false;
    let mut quiet = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--theme" => {
                i += 1;
                theme = args.get(i).cloned().unwrap_or_default();
            }
            "--fast" => fast = true,
            "--quiet" => quiet = true,
            a => files.push(a.to_string()),
        }
        i += 1;
    }
    if files.len() < 2 {
        eprintln!("usage: state_render in.mmd out.svg [--theme t] [--fast] [--quiet]");
        std::process::exit(2);
    }
    let src = std::fs::read_to_string(&files[0]).unwrap_or_else(|e| {
        eprintln!("{}: {e}", files[0]);
        std::process::exit(1)
    });
    let t = std::time::Instant::now();
    let r = match diagrid::state::render(&src, &theme, fast) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    };
    let total = t.elapsed().as_secs_f64() * 1000.0;
    if files[1].ends_with(".png") {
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
        std::fs::write(&files[1], pm.encode_png().expect("png")).expect("write png");
    } else if files[1] != "-" {
        std::fs::write(&files[1], &r.svg).expect("write svg");
    }
    if !quiet {
        for n in &r.notes {
            eprintln!("note: {n}");
        }
    }
    println!("parse+build {:.2} ms, layout {:.2} ms, svg {:.2} ms, total {total:.2} ms ({} bytes)", r.phases.0, r.phases.1, r.phases.2, r.svg.len());
}
