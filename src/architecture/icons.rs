//! Architecture's seven built-in icons: Mermaid's own art (`#087ebf` squares with white strokes,
//! the same in every theme), drawn in an 80 px square. Each is written once into `<defs>` and
//! placed with `<use>`.

use std::fmt::Write;

const BUILTIN_PACK: &str = "mermaid-architecture:";

const LINE: &str = "fill=\"none\" stroke=\"#fff\" stroke-miterlimit=\"10\" stroke-width=\"2\"";

/// whether `name` is one of the seven built-ins (written bare or with Mermaid's own pack)
pub(crate) fn is_builtin(name: &str) -> bool {
    matches!(bare(name), "database" | "server" | "disk" | "internet" | "cloud" | "unknown" | "blank")
}

fn bare(name: &str) -> &str {
    name.strip_prefix(BUILTIN_PACK).unwrap_or(name)
}

/// the art drawn for `name`: the built-in, or Mermaid's `?` square for any other name
pub(crate) fn art_name(name: &str) -> &'static str {
    match bare(name) {
        "database" => "database",
        "server" => "server",
        "disk" => "disk",
        "internet" => "internet",
        "cloud" => "cloud",
        "blank" => "blank",
        _ => "unknown",
    }
}

/// `<use>` of the art `name` with its corner at (`x`, `y`) scaled by `k`
pub(crate) fn place(o: &mut String, name: &str, x: f64, y: f64, k: f64) {
    let _ = write!(o, "<use href=\"#arch-{name}\"");
    if x != 0.0 || y != 0.0 || k != 1.0 {
        o.push_str(" transform=\"");
        if x != 0.0 || y != 0.0 {
            let _ = write!(o, "translate({} {})", round(x), round(y));
        }
        if k != 1.0 {
            if x != 0.0 || y != 0.0 {
                o.push(' ');
            }
            let _ = write!(o, "scale({})", (k * 1000.0).round() / 1000.0);
        }
        o.push('"');
    }
    o.push_str("/>");
}

fn round(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

/// the art `name` as a `<g id="arch-name">`
pub(crate) fn define(o: &mut String, name: &str) {
    let _ = write!(o, "<g id=\"arch-{name}\"><rect width=\"80\" height=\"80\" fill=\"#087ebf\"/>");
    match name {
        "database" => {
            let _ = write!(o, "<g {LINE}>");
            for y in ["57.86", "45.95", "34.05"] {
                let _ = write!(o, "<path d=\"m20,{y}c0,3.94,8.95,7.14,20,7.14s20-3.2,20-7.14\"/>");
            }
            o.push_str("<ellipse cx=\"40\" cy=\"22.14\" rx=\"20\" ry=\"7.14\"/><line x1=\"20\" y1=\"57.86\" x2=\"20\" y2=\"22.14\"/><line x1=\"60\" y1=\"57.86\" x2=\"60\" y2=\"22.14\"/></g>");
        }
        "server" => {
            let _ = write!(o, "<g {LINE}><rect x=\"17.5\" y=\"17.5\" width=\"45\" height=\"45\" rx=\"2\" ry=\"2\"/><line x1=\"17.5\" y1=\"32.5\" x2=\"62.5\" y2=\"32.5\"/><line x1=\"17.5\" y1=\"47.5\" x2=\"62.5\" y2=\"47.5\"/></g>");
            for y in [25, 40, 55] {
                let handle = format!("m56.25,{y}c0,.27-.45.5-1,.5h-10.5c-.55,0-1-.23-1-.5s.45-.5,1-.5h10.5c.55,0,1,.23,1,.5Z");
                let _ = write!(o, "<path d=\"{handle}\" fill=\"#fff\" stroke-width=\"0\"/><path d=\"{handle}\" fill=\"none\" stroke=\"#fff\" stroke-miterlimit=\"10\"/>");
                for cx in ["32.5", "27.5", "22.5"] {
                    let _ = write!(o, "<circle cx=\"{cx}\" cy=\"{y}\" r=\"0.75\" fill=\"#fff\" stroke=\"#fff\" stroke-miterlimit=\"10\"/>");
                }
            }
        }
        "disk" => {
            let _ = write!(o, "<g {LINE}><rect x=\"20\" y=\"15\" width=\"40\" height=\"50\" rx=\"1\" ry=\"1\"/>");
            for (cx, cy) in [("24", "19.17"), ("56", "19.17"), ("24", "60.83"), ("56", "60.83")] {
                let _ = write!(o, "<ellipse cx=\"{cx}\" cy=\"{cy}\" rx=\"0.8\" ry=\"0.83\"/>");
            }
            o.push_str("<ellipse cx=\"40\" cy=\"33.75\" rx=\"14\" ry=\"14.58\"/><ellipse cx=\"40\" cy=\"33.75\" rx=\"4\" ry=\"4.17\" fill=\"#fff\"/></g>");
            o.push_str("<path d=\"m37.51,42.52l-4.83,13.22c-.26.71-1.1,1.02-1.76.64l-4.18-2.42c-.66-.38-.81-1.26-.33-1.84l9.01-10.8c.88-1.05,2.56-.08,2.09,1.2Z\" fill=\"#fff\" stroke-width=\"0\"/>");
        }
        "internet" => {
            let _ = write!(o, "<g {LINE}><circle cx=\"40\" cy=\"40\" r=\"22.5\"/><line x1=\"40\" y1=\"17.5\" x2=\"40\" y2=\"62.5\"/><line x1=\"17.5\" y1=\"40\" x2=\"62.5\" y2=\"40\"/><path d=\"m39.99,17.51c-15.28,11.1-15.28,33.88,0,44.98\"/><path d=\"m40.01,17.51c15.28,11.1,15.28,33.88,0,44.98\"/><line x1=\"19.75\" y1=\"30.1\" x2=\"60.25\" y2=\"30.1\"/><line x1=\"19.75\" y1=\"49.9\" x2=\"60.25\" y2=\"49.9\"/></g>");
        }
        "cloud" => {
            let _ = write!(o, "<path {LINE} d=\"m65,47.5c0,2.76-2.24,5-5,5H20c-2.76,0-5-2.24-5-5,0-1.87,1.03-3.51,2.56-4.36-.04-.21-.06-.42-.06-.64,0-2.6,2.48-4.74,5.65-4.97,1.65-4.51,6.34-7.76,11.85-7.76.86,0,1.69.08,2.5.23,2.09-1.57,4.69-2.5,7.5-2.5,6.1,0,11.19,4.38,12.28,10.17,2.14.56,3.72,2.51,3.72,4.83,0,.03,0,.07-.01.1,2.29.46,4.01,2.48,4.01,4.9Z\"/>");
        }
        "unknown" => {
            o.push_str("<text x=\"21.16\" y=\"64.67\" fill=\"#fff\" font-family=\"ArialMT, Arial\" font-size=\"67.75px\">?</text>");
        }
        _ => {}
    }
    o.push_str("</g>");
}
