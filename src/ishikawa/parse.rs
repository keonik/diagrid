//! The ishikawa parser: the rules of Mermaid 12's `ishikawa.jison` as Mermaid 13's
//! `diagram-ishikawa` ports them, and the model builder (`ishikawaDb`). It stops at the first
//! problem: Mermaid rejects the same texts (it reports every problem it recovers from).

use std::borrow::Cow;

use super::lex::{K, Tok};
use super::model::{Cause, Document, Effect};
use super::yaml::is_js_space;
use super::Limits;

type R<T> = Result<T, String>;

const PH_OPEN: &str = "ﬂ°";
const PH_CLOSE: &str = "¶ß";

/// the character references Mermaid decodes; the first 20 are the legacy ones HTML reads even
/// without a `;`
const LEGACY: [&str; 20] = ["amp", "lt", "gt", "quot", "nbsp", "shy", "copy", "reg", "deg", "plusmn", "times", "divide", "middot", "sect", "para", "pound", "yen", "cent", "laquo", "raquo"];
const NAMED: &[&str] = &[
    "apos", "trade", "bull", "hellip", "ndash", "mdash", "lsquo", "rsquo", "ldquo", "rdquo", "euro", "larr", "rarr", "uarr", "darr", "harr", "rArr", "lArr", "hArr", "ne", "le", "ge", "infin", "check", "hearts", "colon", "semi", "vert", "verbar", "lpar", "rpar", "lsqb", "rsqb", "lcub", "rcub", "num", "excl", "quest", "commat", "equals", "plus", "comma", "period", "sol", "bsol", "grave", "lowbar", "percnt", "dollar", "ast",
];

fn known_entity(name: &str) -> bool {
    if LEGACY.contains(&name) || NAMED.contains(&name) {
        return true;
    }
    (2..=name.len()).rev().any(|n| name.is_char_boundary(n) && LEGACY.contains(&&name[..n]))
}

/// `ﬂ°name¶ß` back to `&name;` (`#name;` where Mermaid cannot decode the name)
pub(crate) fn decode_placeholders(text: &str) -> Cow<'_, str> {
    if !text.contains('ﬂ') && !text.contains(PH_CLOSE) {
        return Cow::Borrowed(text);
    }
    let mut mid = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(PH_OPEN) {
        mid.push_str(&rest[..at]);
        let after = &rest[at + PH_OPEN.len()..];
        let ab = after.as_bytes();
        let mut j = 0;
        while j < ab.len() && (ab[j].is_ascii_alphanumeric() || ab[j] == b'_') {
            j += 1;
        }
        if !after.starts_with('°') && j > 0 && after[j..].starts_with(PH_CLOSE) && !known_entity(&after[..j]) {
            mid.push('#');
            mid.push_str(&after[..j]);
            mid.push(';');
            rest = &after[j + PH_CLOSE.len()..];
        } else {
            mid.push_str(PH_OPEN);
            rest = after;
        }
    }
    mid.push_str(rest);
    Cow::Owned(mid.replace("ﬂ°°", "&#").replace(PH_OPEN, "&").replace(PH_CLOSE, ";"))
}


fn js_trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

/// what a statement read, for the message of a missing separator after it
#[derive(PartialEq, Clone, Copy)]
enum Read {
    Line,
    Indent,
    Blank,
    Comment,
}

pub(crate) struct Parser<'a> {
    text: &'a str,
    toks: &'a [Tok],
    pos: usize,
    limits: &'a Limits,
    effect: Option<String>,
    /// every cause in source order: text, level, children
    nodes: Vec<(String, usize, Vec<usize>)>,
    tops: Vec<usize>,
    /// open entries: level and node (index into `nodes`; `usize::MAX` for the effect)
    stack: Vec<(usize, usize)>,
    baseline: Option<usize>,
}

const EFFECT: usize = usize::MAX;

impl<'a> Parser<'a> {
    pub(crate) fn new(text: &'a str, toks: &'a [Tok], limits: &'a Limits) -> Self {
        Parser { text, toks, pos: 0, limits, effect: None, nodes: vec![], tops: vec![], stack: vec![], baseline: None }
    }

    fn kind(&self) -> K {
        self.toks[self.pos].k
    }

    fn next(&mut self) -> usize {
        let j = self.pos;
        if self.toks[j].k != K::End {
            self.pos += 1;
        }
        j
    }

    fn raw(&self, j: usize) -> Cow<'a, str> {
        let t = self.toks[j];
        decode_placeholders(&self.text[t.s as usize..t.e as usize])
    }

    fn is_blank(k: K) -> bool {
        matches!(k, K::SpaceLine | K::CommentLine)
    }

    fn start(&mut self) -> R<()> {
        if Self::is_blank(self.kind()) {
            self.next();
            while Self::is_blank(self.kind()) || self.kind() == K::Newline {
                self.next();
            }
        }
        if self.kind() != K::Ishikawa {
            return Err("an Ishikawa diagram starts with `ishikawa` or `ishikawa-beta`".into());
        }
        self.next();
        if self.kind() == K::Newline {
            self.next();
        }
        Ok(())
    }

    pub(crate) fn document(&mut self) -> R<()> {
        self.start()?;
        let mut first = true;
        while first || self.kind() != K::End {
            first = false;
            let read = self.statement()?;
            self.stop(read)?;
        }
        Ok(())
    }

    fn statement(&mut self) -> R<Read> {
        match self.kind() {
            K::SpaceList => {
                let j = self.next();
                let indent = self.raw(j).encode_utf16().count();
                if self.kind() != K::Text {
                    return Ok(Read::Indent);
                }
                self.line(indent)?;
                Ok(Read::Line)
            }
            K::Text => {
                self.line(0)?;
                Ok(Read::Line)
            }
            K::SpaceLine => {
                self.next();
                Ok(Read::Blank)
            }
            K::CommentLine => {
                self.next();
                Ok(Read::Comment)
            }
            K::Ishikawa => Err("a line may not start with the keyword".into()),
            _ => Err("expected a line of text: the effect or a cause".into()),
        }
    }

    fn stop(&mut self, read: Read) -> R<()> {
        let k = self.kind();
        if matches!(k, K::Newline | K::Eof | K::SpaceLine | K::CommentLine) {
            if k != K::End {
                self.next();
                while matches!(self.kind(), K::Newline | K::Eof) {
                    self.next();
                }
            }
            return Ok(());
        }
        let _ = read;
        Err("expected a line break".into())
    }

    fn line(&mut self, indent: usize) -> R<()> {
        let j = self.next();
        let raw = self.raw(j);
        let text = js_trim(&raw).to_string();
        if self.effect.is_none() {
            self.effect = Some(text);
            self.stack.push((0, EFFECT));
            return Ok(());
        }
        let baseline = *self.baseline.get_or_insert(indent);
        let level = (indent as isize - baseline as isize + 1).max(1) as usize;
        while self.stack.len() > 1 && self.stack.last().is_some_and(|t| t.0 >= level) {
            self.stack.pop();
        }
        let depth = self.stack.len();
        if depth > self.limits.max_depth {
            return Err(format!("The diagram is nested {depth} deep here, over the limit of {}.", self.limits.max_depth));
        }
        if self.nodes.len() + 1 > self.limits.max_nodes {
            return Err(format!("The diagram has more than {} causes, the limit.", self.limits.max_nodes));
        }
        let idx = self.nodes.len();
        self.nodes.push((text, level, vec![]));
        match self.stack.last().map(|t| t.1) {
            Some(EFFECT) | None => self.tops.push(idx),
            Some(p) => self.nodes[p].2.push(idx),
        }
        self.stack.push((level, idx));
        Ok(())
    }

    pub(crate) fn finish(self, title: Option<String>) -> Document {
        // build the tree bottom-up: a node's children come after it, so fold from the end
        let n = self.nodes.len();
        let mut built: Vec<Option<Cause>> = (0..n).map(|_| None).collect();
        let mut nodes = self.nodes;
        for i in (0..n).rev() {
            let (text, level, kids) = std::mem::take(&mut nodes[i]);
            let causes = kids.into_iter().map(|k| built[k].take().unwrap()).collect();
            built[i] = Some(Cause { text, level, causes });
        }
        let causes = self.tops.into_iter().map(|i| built[i].take().unwrap()).collect();
        Document { effect: self.effect.map(|text| Effect { text }), causes, title }
    }
}
