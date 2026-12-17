//! `.md` output: the diagram as Mermaid text in a code block, which GitHub, GitLab and most
//! Markdown viewers draw themselves. Nothing is laid out, so it takes no theme or layout.

/// `text` in a ```` ```mermaid ```` block, with a longer fence if the text has one of its own
pub fn fence(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = "`".repeat(3.max(longest + 1));
    format!("{ticks}mermaid\n{}\n{ticks}\n", text.trim_end())
}

/// write `text` as Markdown to `output`, making its folder if needed
pub fn write(text: &str, output: &str) -> Result<(), String> {
    if let Some(dir) = std::path::Path::new(output).parent().filter(|d| !d.as_os_str().is_empty()) {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    std::fs::write(output, fence(text)).map_err(|e| format!("{output}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fence_outgrows_backticks_in_the_text() {
        assert_eq!(fence("graph TD\n  A-->B\n"), "```mermaid\ngraph TD\n  A-->B\n```\n");
        assert!(fence("a ``` b").starts_with("````mermaid\n"));
    }
}
