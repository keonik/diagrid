//! String in, string out: the same renderers the command line uses, with no files, threads or
//! clocks involved. This is what the WebAssembly build exposes (see `wasm.rs`), and it works the
//! same natively, so it is tested natively.
//!
//! `theme` is a preset name (`look::PRESETS`); an empty string means `paper`. Theme files are not
//! read here. Errors are eel's own messages, with line numbers where the parser has them.

use crate::{flow, run, scene, scene_export, text};

const FONT_DATA: &[u8] = include_bytes!("../assets/Arimo.ttf");

fn preset(theme: &str) -> Result<String, String> {
    let t = theme.trim();
    if t.is_empty() {
        return Ok("paper".into());
    }
    if crate::look::PRESETS.contains(&t) {
        Ok(t.to_string())
    } else {
        Err(format!("unknown theme `{t}`; use one of: {}", crate::look::PRESETS.join(", ")))
    }
}

/// the diagram as SVG
pub fn render_svg(src: &str, theme: &str) -> Result<String, String> {
    let theme = preset(theme)?;
    Ok(draw(src, &theme, false)?.0)
}

/// the diagram as an Excalidraw scene (the contents of a `.excalidraw` file)
pub fn to_excalidraw(src: &str) -> Result<String, String> {
    Ok(draw(src, "paper", true)?.1.unwrap_or_default())
}

/// the diagram as SVG with its Excalidraw scene embedded (a `.excalidraw.svg` file)
pub fn to_excalidraw_svg(src: &str, theme: &str) -> Result<String, String> {
    let theme = preset(theme)?;
    let (svg, json) = draw(src, &theme, true)?;
    Ok(crate::excalidraw_svg::embed(&svg, &json.unwrap_or_default()))
}

/// `(svg, excalidraw scene)`; the scene is built only when `want_scene`
fn draw(src: &str, theme: &str, want_scene: bool) -> Result<(String, Option<String>), String> {
    let excal = scene::ExportFormat::Excalidraw;
    match flow::detect(src)? {
        flow::Kind::Flowchart => {
            let metrics = text::Metrics::new(FONT_DATA);
            let doc = crate::flowchart::parse_with(src, &crate::flowchart::Limits::NONE)?;
            let built = flow::build(&doc, &metrics);
            let look = crate::look::Look::resolve(Some(theme), Some(src), "paper")?;
            let (svg, _) = flow::render_with(&built, &look, false, &metrics, flow::Format::Svg)?;
            let json = if want_scene { Some(flow::render_with(&built, &look, false, &metrics, flow::Format::Excalidraw)?.0) } else { None };
            Ok((svg, json))
        }
        flow::Kind::Class => {
            let svg = crate::class::render(src, theme, false)?.svg;
            let json = if want_scene { Some(scene_export::write(&crate::class::scene(src, theme, false)?.0, excal)) } else { None };
            Ok((svg, json))
        }
        flow::Kind::State => {
            let svg = crate::state::render(src, theme, false)?.svg;
            let json = if want_scene { Some(scene_export::write(&crate::state::scene(src, theme, false)?.0, excal)) } else { None };
            Ok((svg, json))
        }
        flow::Kind::Other(name) => {
            if want_scene {
                return Err(format!("{name} diagrams have no Excalidraw export; render them as SVG"));
            }
            Ok((crate::diagrams::render(name, src, theme, false)?.0, None))
        }
        flow::Kind::Er => {
            let model = crate::parse::parse(src).map_err(|e| format!("parse error: {e}"))?;
            let job = run::Job { theme: Some(theme.to_string()), source: Some(src.to_string()), ..Default::default() };
            run::lay_er(&model, &job, &Default::default(), String::new(), |d| {
                let json = want_scene.then(|| crate::excalidraw::write(&d.scene, d.metrics));
                Ok((d.svg, json))
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FLOW: &str = "flowchart LR\n  A[Start] --> B{Ok?}\n  B -->|yes| C[Done]\n";
    const ER: &str = "erDiagram\n  CUSTOMER ||--o{ ORDER : places\n  CUSTOMER { int id PK }\n";

    #[test]
    fn renders_flowchart_and_er() {
        assert!(render_svg(FLOW, "").unwrap().starts_with("<svg"));
        assert!(render_svg(ER, "dark").unwrap().contains("CUSTOMER"));
    }

    #[test]
    fn excalidraw_outputs() {
        for src in [FLOW, ER] {
            assert!(to_excalidraw(src).unwrap().contains("\"elements\""));
            let s = to_excalidraw_svg(src, "paper").unwrap();
            assert_eq!(crate::excalidraw_svg::extract(&s).unwrap(), to_excalidraw(src).unwrap());
        }
    }

    #[test]
    fn errors_are_messages() {
        assert!(render_svg(FLOW, "nope").unwrap_err().contains("unknown theme"));
        assert!(render_svg("erDiagram\n A ||--o{ B\n  ???", "").is_err());
        assert!(render_svg("", "").is_err());
        assert!(render_svg(FLOW, "theme.json").is_err());
    }
}
