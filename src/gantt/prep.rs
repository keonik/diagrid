//! What Mermaid does to a gantt chart's text before its lexer sees it (`crate::shared::prep`'s
//! steps) and its detector, which v12 ran on the text twice: on the body from the diagram's start,
//! and else on the same with directives removed and `%%` comments cut from their lines.

use crate::shared::prep::{detect_ranges, detect_text, front_matter};

/// Whether Mermaid's detector takes the text for a gantt chart: the body from the diagram's
/// start, or else the same with directives removed and `%%` comments cut from their lines, starts
/// with `gantt` (case-sensitive, no word boundary).
pub(crate) fn detect(src: &str) -> Result<bool, String> {
    let (body_start, ..) = front_matter(src)?;
    let (start, dirs) = detect_ranges(src, body_start);
    let body = &src[start..];
    if starts_gantt(body)? {
        return Ok(true);
    }
    if !body.contains("%%") {
        return Ok(false);
    }
    starts_gantt(&detect_text(src, start, &dirs))
}

/// `detectGantt` on one text: `/^\s*gantt/` after the front matter, directives and comments
fn starts_gantt(text: &str) -> Result<bool, String> {
    let (body_start, ..) = front_matter(text)?;
    Ok(text[detect_ranges(text, body_start).0..].starts_with("gantt"))
}

/// the front matter's YAML as a value, when it has one
pub(crate) fn front_matter_value(src: &str) -> Option<serde_json::Value> {
    front_matter(src).ok().and_then(|(_, _, v, _)| v)
}
