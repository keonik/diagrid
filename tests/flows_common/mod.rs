//! What the sankey, packet and block render tests check of each SVG they draw: it parses (resvg
//! reads it), every number is finite, and nothing lies outside the viewBox.
#![allow(dead_code)]

/// a number written as NaN or inf (a standalone word whose neighbours are not letters, so labels
/// and ids such as "info" and "infra" do not count)
pub fn non_finite(svg: &str) -> bool {
    let b = svg.as_bytes();
    ["NaN", "inf"].iter().any(|w| {
        svg.match_indices(w).any(|(i, _)| {
            let before = i.checked_sub(1).map(|j| b[j]);
            let after = b.get(i + w.len()).copied();
            let word = |c: Option<u8>| c.is_some_and(|c| c.is_ascii_alphanumeric());
            !word(before) && !word(after) && matches!(before, Some(b'=' | b'"' | b',' | b' ' | b'-' | b'M' | b'L' | b'Q' | b'C' | b'V' | b'H') | None) && matches!(after, Some(b'"' | b',' | b' ' | b'L' | b'Q' | b'C' | b'V' | b'H' | b'Z') | None)
        })
    })
}

/// resvg's options, and a font resolver that holds Arimo, the font the drawings are measured with
pub struct Ctx {
    pub opt: resvg::usvg::Options,
    pub fonts: resvg::usvg::FontdbResolver,
}

pub fn options() -> Ctx {
    let mut opt = resvg::usvg::Options::default();
    opt.font_family = "Arimo".to_string();
    let fonts = resvg::usvg::FontdbResolver::new(|| {
        let mut db = resvg::usvg::fontdb::Database::new();
        db.load_font_data(include_bytes!("../../assets/Arimo.ttf").to_vec());
        db
    });
    Ctx { opt, fonts }
}

/// Everything wrong with `svg`, empty when it is fine. `tol` is how far (px) a stroke or a glyph
/// may stick out of the viewBox.
pub fn problems(svg: &str, ctx: &Ctx, tol: f32) -> Vec<String> {
    let mut out = vec![];
    if non_finite(svg) {
        out.push("non-finite number in the SVG".to_string());
    }
    let resolvers = resvg::usvg::Resolvers { font: &ctx.fonts, ..Default::default() };
    match resvg::usvg::Tree::from_str(svg, &ctx.opt, &resolvers) {
        Err(e) => out.push(format!("invalid svg: {e}")),
        Ok(tree) => {
            let s = tree.size();
            if let Some(b) = tree.root().abs_stroke_bounding_box() {
                if b.width() > 0.0 && (b.left() < -tol || b.top() < -tol || b.right() > s.width() + tol || b.bottom() > s.height() + tol) {
                    out.push(format!("content {:.1},{:.1} to {:.1},{:.1} is outside the {:.1} x {:.1} viewBox", b.left(), b.top(), b.right(), b.bottom(), s.width(), s.height()));
                }
            }
        }
    }
    out
}
