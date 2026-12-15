//! What Mermaid does to a gitGraph's text before its lexer sees it: `crate::shared::prep`'s steps
//! (entities stay as written: values decode them), then Mermaid's detector: the text must start
//! with `gitGraph`, and a `---` there is the error for a front matter that was not closed or not
//! at the start.

use crate::shared::prep::{self, Opts, detect_ranges, detects_at};
use crate::shared::yaml::is_js_space;

pub(crate) fn prepare(src: &str) -> Result<prep::Prepared, String> {
    let p = prep::prepare(src, Opts::STANDARD.placeholders(false))?;
    let (start, dirs) = detect_ranges(src, p.body_start);
    let dashes = src[start..].trim_start_matches(is_js_space).starts_with("---");
    if dashes || !detects_at(src, start, &dirs, "gitGraph") {
        return Err(if dashes {
            "Diagrams beginning with --- are not valid. If you were trying to use a YAML front-matter, please ensure that you've correctly opened and closed the YAML front-matter with un-indented `---` blocks".to_string()
        } else {
            "No gitGraph detected: the diagram starts with `gitGraph`".to_string()
        });
    }
    Ok(p)
}
