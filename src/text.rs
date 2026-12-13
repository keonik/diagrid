//! Text measurement from the real font, so layout needs no browser.
use ttf_parser::Face;

pub struct Metrics<'a> {
    face: Face<'a>,
    upem: f32,
}

impl<'a> Metrics<'a> {
    pub fn new(data: &'a [u8]) -> Self {
        let face = Face::parse(data, 0).expect("font parses");
        let upem = face.units_per_em() as f32;
        Metrics { face, upem }
    }

    /// advance width of `text` at `size` px (no kerning; close enough for boxes)
    pub fn width(&self, text: &str, size: f32) -> f32 {
        let mut w = 0.0;
        for ch in text.chars() {
            let adv = self
                .face
                .glyph_index(ch)
                .and_then(|g| self.face.glyph_hor_advance(g))
                .unwrap_or((self.upem * 0.6) as u16);
            w += adv as f32;
        }
        w * size / self.upem
    }
}
