//! What the four chart front ends (pie, quadrant, xychart, radar) share: Mermaid's text
//! preprocessing, the scanning primitives of Mermaid 13's langium-family lexers
//! (`packages/shared/src/parser/rule-lexer.ts`), the values of `title` / `accTitle` / `accDescr`,
//! and a few helpers for writing SVG.

#![allow(dead_code)]

pub(crate) mod prep;
pub(crate) mod scan;
pub(crate) mod svg;
pub(crate) mod text;
pub(crate) mod yaml;

/// Mermaid's default limit on the text's length in UTF-16 units.
pub(crate) const MAX_SOURCE: usize = 50_000;

/// The "text is too long" check every parser starts with.
pub(crate) fn check_source(src: &str) -> Result<(), String> {
    if src.len() > MAX_SOURCE {
        let n = src.encode_utf16().count();
        if n > MAX_SOURCE {
            return Err(format!("The diagram text is {n} characters long, over the limit of {MAX_SOURCE}."));
        }
    }
    Ok(())
}

/// Every Mermaid config the diagram carries merged in the order Mermaid applies them (front
/// matter `config`, then `init` directives), as one JSON object.
pub(crate) fn merged_config(src: &str) -> serde_json::Map<String, serde_json::Value> {
    let mut out = serde_json::Map::new();
    for c in crate::flowchart::configs(src) {
        if let serde_json::Value::Object(m) = c {
            merge(&mut out, m);
        }
    }
    out
}

fn merge(into: &mut serde_json::Map<String, serde_json::Value>, from: serde_json::Map<String, serde_json::Value>) {
    for (k, v) in from {
        match (into.get_mut(&k), v) {
            (Some(serde_json::Value::Object(a)), serde_json::Value::Object(b)) => merge(a, b),
            (_, v) => {
                into.insert(k, v);
            }
        }
    }
}

/// a number setting `section.key` of the merged config
pub(crate) fn cfg_num(cfg: &serde_json::Map<String, serde_json::Value>, section: &str, key: &str) -> Option<f64> {
    cfg.get(section)?.get(key)?.as_f64().filter(|v| v.is_finite())
}

pub(crate) fn cfg_str<'a>(cfg: &'a serde_json::Map<String, serde_json::Value>, section: &str, key: &str) -> Option<&'a str> {
    cfg.get(section)?.get(key)?.as_str()
}

pub(crate) fn cfg_bool(cfg: &serde_json::Map<String, serde_json::Value>, section: &str, key: &str) -> Option<bool> {
    cfg.get(section)?.get(key)?.as_bool()
}

/// The prepared text from where a detector looks: whitespace and `%%` lines (a `%%{` that no
/// directive claimed is one) skipped, as Mermaid's `diagramStart` does.
pub(crate) fn detect_start(text: &str) -> &str {
    let mut t = text;
    loop {
        t = t.trim_start_matches(crate::chartkit::yaml::is_js_space);
        if !t.starts_with("%%") {
            return t;
        }
        match t.find('\n') {
            Some(i) => t = &t[i..],
            None => return "",
        }
    }
}
