//! Colour themes. The names and looks follow Mermaid v13's four themes, so a diagram
//! switches engines without changing character:
//!
//! * `default`: a colour per table, from a hash of its name (what v13's default does too)
//! * `forest`: green headers, black lines (also what `prisma-erd-generator` uses when no `theme` is set)
//! * `dark`: navy background, light text, coloured outlines
//! * `neutral`: greys
//!
//! The palettes were sampled from v13's own output for each theme.

use crate::render::{hsl, hue};

pub const NAMES: [&str; 4] = ["default", "forest", "dark", "neutral"];

pub struct Tone {
    pub stroke: String,
    pub head: String,
    pub stripe: String,
    /// colour of the small PK / ? / UK marks, which must read on `body` and `stripe`
    pub mark: String,
    /// fill of the body rows (stripes still alternate against it unless a class sets `fill`)
    pub body: String,
    /// colour of the text
    pub ink: String,
    /// width of the outline
    pub width: String,
}

enum Kind {
    Hue,
    DarkHue,
    Fixed { stroke: &'static str, head: &'static str, stripe: &'static str, mark: &'static str },
}

pub struct Theme {
    pub bg: &'static str,
    /// text
    pub ink: &'static str,
    /// relation lines and their markers
    pub line: &'static str,
    /// table body
    pub body: &'static str,
    pub label_bg: &'static str,
    kind: Kind,
}

impl Theme {
    pub fn by_name(name: &str) -> Result<Theme, String> {
        Ok(match name {
            "default" => Theme { bg: "#ffffff", ink: "#1f2240", line: "#1f2240", body: "#ffffff", label_bg: "#ffffff", kind: Kind::Hue },
            "forest" => Theme { bg: "#ffffff", ink: "#000000", line: "#000000", body: "#ffffff", label_bg: "#ffffff", kind: Kind::Fixed { stroke: "#13540c", head: "#cde498", stripe: "#f4f9e9", mark: "#13540c" } },
            "dark" => Theme { bg: "#13141f", ink: "#e8e9f7", line: "#e8e9f7", body: "#23254a", label_bg: "#13141f", kind: Kind::DarkHue },
            "neutral" => Theme { bg: "#ffffff", ink: "#000000", line: "#666666", body: "#ffffff", label_bg: "#ffffff", kind: Kind::Fixed { stroke: "#999999", head: "#eeeeee", stripe: "#f4f4f4", mark: "#555555" } },
            other => return Err(format!("unknown theme `{other}`; use one of: {}", NAMES.join(", "))),
        })
    }

    /// the tone of one entity: the theme's, with the `fill`, `stroke`, `stroke-width` and `color`
    /// its classes and `style` lines set
    pub fn tone_for(&self, e: &crate::parse::Entity) -> Tone {
        let mut t = self.tone(&e.name);
        if let Some(f) = &e.style.fill {
            t.head = f.clone();
            t.body = f.clone();
            t.stripe = f.clone();
        }
        if let Some(c) = &e.style.stroke {
            t.stroke = c.clone();
        }
        if let Some(w) = &e.style.stroke_width {
            t.width = w.clone();
        }
        if let Some(c) = &e.style.color {
            t.ink = c.clone();
            t.mark = c.clone();
        }
        t
    }

    pub fn tone(&self, entity: &str) -> Tone {
        let h = hue(entity);
        match &self.kind {
            Kind::Hue => Tone { stroke: hsl(h, 60.0, 48.0), head: hsl(h, 62.0, 90.0), stripe: hsl(h, 60.0, 97.0), mark: hsl(h, 70.0, 26.0), body: self.body.into(), ink: self.ink.into(), width: "1.5".into() },
            Kind::DarkHue => Tone { stroke: hsl(h, 70.0, 65.0), head: hsl(h, 32.0, 22.0), stripe: "#2c2f5c".into(), mark: hsl(h, 80.0, 76.0), body: self.body.into(), ink: self.ink.into(), width: "1.5".into() },
            Kind::Fixed { stroke, head, stripe, mark } => Tone { stroke: (*stroke).into(), head: (*head).into(), stripe: (*stripe).into(), mark: (*mark).into(), body: self.body.into(), ink: self.ink.into(), width: "1.5".into() },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rgb(hex: &str) -> [f32; 3] {
        let v = |i: usize| u8::from_str_radix(&hex[1 + i * 2..3 + i * 2], 16).expect("hex colour") as f32 / 255.0;
        [v(0), v(1), v(2)]
    }

    /// WCAG relative luminance
    fn lum(hex: &str) -> f32 {
        let c = rgb(hex).map(|c| if c <= 0.03928 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) });
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
    }

    pub fn contrast(a: &str, b: &str) -> f32 {
        let (x, y) = (lum(a), lum(b));
        (x.max(y) + 0.05) / (x.min(y) + 0.05)
    }

    /// Text must read on every fill it can land on, whatever hue a table's name hashes to.
    #[test]
    fn text_is_legible_in_every_theme_and_hue() {
        for name in NAMES {
            let t = Theme::by_name(name).unwrap();
            for i in 0..2000 {
                let tone = t.tone(&format!("table_{i}"));
                for (what, fg, bg, min) in [
                    ("ink on body", t.ink, t.body, 7.0),
                    ("ink on stripe", t.ink, tone.stripe.as_str(), 7.0),
                    ("ink on header", t.ink, tone.head.as_str(), 7.0),
                    ("mark on body", tone.mark.as_str(), t.body, 4.5),
                    ("mark on stripe", tone.mark.as_str(), tone.stripe.as_str(), 4.5),
                    ("ink on label", t.ink, t.label_bg, 7.0),
                    ("line on background", t.line, t.bg, 4.5),
                    ("outline on background", tone.stroke.as_str(), t.bg, 1.8),
                ] {
                    let c = contrast(fg, bg);
                    assert!(c >= min, "{name}/{i}: {what} is {c:.2}:1 ({fg} on {bg}), needs {min}");
                }
            }
        }
    }

    #[test]
    fn unknown_theme_lists_the_choices() {
        let e = Theme::by_name("solarized").err().unwrap();
        assert!(e.contains("forest") && e.contains("neutral"));
    }
}
