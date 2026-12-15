//! What Mermaid does to an agentflow's text before its lexer sees it (`source.ts`): front matter,
//! CRLF, tag quotes, `%%{}%%` directives, the `;` dropped from `style … #…;` lines and the blanks
//! between a `}` and its line break. Unlike the other diagrams' views it keeps `%%` comment lines
//! and the leading blanks (the lexer reads comments as tokens); only a text over `maxTextSize`
//! (50,000 characters) is read comment-free and trimmed, as Mermaid's `cleaned` text was. The
//! steps are `crate::shared::prep`'s; this holds the `}` rule and what only agentflow reads.

use crate::shared::prep::{self, Comments, Opts, hspace, spaces};

pub(crate) struct Prepared {
    /// the text to lex, with the appended line break
    pub text: String,
    /// the front matter's `title`
    pub title: Option<String>,
    /// `flowchart.inheritDir` from the front matter's `config` or an `init` directive
    pub inherit_dir: bool,
}

/// `}[^\S\n]*\n` → `}\n` (the appended line break ends the text), which Mermaid's agentflow
/// parser did before lexing: only the blanks on the `}`'s own line go
fn collapse_braces(text: String) -> String {
    let b = text.as_bytes();
    if !b.contains(&b'}') {
        return text;
    }
    let mut out: Option<String> = None;
    let mut done = 0;
    let mut i = 0;
    while let Some(p) = b[i..].iter().position(|&c| c == b'}') {
        let at = i + p;
        let end = hspace(&text, at + 1);
        i = at + 1;
        if end > at + 1 && (end >= b.len() || b[end] == b'\n') {
            let o = out.get_or_insert_with(|| String::with_capacity(text.len()));
            o.push_str(&text[done..at + 1]);
            done = end;
            i = end;
        }
    }
    match out {
        None => text,
        Some(mut o) => {
            o.push_str(&text[done..]);
            o
        }
    }
}

/// Mermaid's `maxTextSize`: past it the comment-free, trimmed text was lexed
const MAX_TEXT_SIZE: usize = 50_000;

pub(crate) fn prepare(src: &str) -> Result<Prepared, String> {
    let o = Opts { comments: Comments::RemoveIfLongerThan(MAX_TEXT_SIZE), placeholders: false, v12_directives: false };
    let p = prep::prepare_raw(src, o)?;
    let text = collapse_braces(p.text);
    let mut s = text;
    s.push('\n');
    let inherit_dir = src.contains("inheritDir") && prep::inherit_dir(src, p.body_start, p.fence_start, p.front.as_ref(), super::json::read);
    Ok(Prepared { text: s, title: p.title, inherit_dir })
}

/// Mermaid's detector (`afDetector.ts`) on the text it is handed (front matter, directives and
/// `%%` comment lines removed): `agentflow` or `agentflow-beta`, then a blank, `;` or the end. A
/// diagram that starts with `---` is no diagram at all.
pub(crate) fn detected(text: &str) -> Result<(), String> {
    let mut i = 0;
    loop {
        i = spaces(text, i);
        if text[i..].starts_with("%%") && !text[i..].starts_with("%%{") {
            match text[i..].find('\n') {
                Some(p) => i += p,
                None => {
                    i = text.len();
                    break;
                }
            }
        } else {
            break;
        }
    }
    let rest = &text[i..];
    if rest.starts_with("---") {
        return Err("Diagrams beginning with --- are not valid.".into());
    }
    let after = rest.strip_prefix("agentflow").map(|r| r.strip_prefix("-beta").unwrap_or(r));
    let ok = match after {
        None => false,
        Some(r) => r.is_empty() || r.starts_with(';') || spaces(r, 0) > 0,
    };
    if ok { Ok(()) } else { Err("No diagram type detected: an agentflow starts with `agentflow` or `agentflow-beta`.".into()) }
}
