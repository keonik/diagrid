//! The C4 parser: a recursive descent over the lexer's tokens, the rules of `c4Diagram.jison`
//! (as Mermaid 13's `diagram-c4` ports them), driving the model builder with the calls its
//! actions made. It stops at the first problem: Mermaid rejects the same texts.

use std::borrow::Cow;

use super::Limits;
use super::lex::{ELEMENT_KINDS, HEADERS, K, M, REL_KINDS, Tok};
use super::model::{Arg, Builder, BoundaryMacro, js_trim};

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

fn skipped(k: K) -> bool {
    matches!(k, K::Comment | K::Space | K::Comma | K::AccDescrBlockStart | K::AccDescrBlockEnd)
}

fn is_end(k: K) -> bool {
    matches!(k, K::Eof | K::End)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum After {
    Diagram,
    Other,
    Opened,
}

struct Frame {
    /// the boundary's index in the model
    boundary: i64,
    /// statements read inside so far
    count: usize,
}

pub(crate) struct Parser<'a> {
    text: &'a str,
    toks: Vec<Tok>,
    /// the raw index of the current token
    i: usize,
    pub b: Builder,
    frames: Vec<Frame>,
    max_depth: usize,
    max_nodes: usize,
    max_edges: usize,
    nodes: usize,
    edges: usize,
    pub c4_type: &'static str,
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}

/// `\n\s+` to `\n`, the way Mermaid keeps an accessible description
fn acc_text(s: &str) -> String {
    if !s.contains('\n') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.char_indices().peekable();
    while let Some((_, c)) = it.next() {
        out.push(c);
        if c == '\n' {
            while let Some(&(_, d)) = it.peek() {
                if super::yaml::is_js_space(d) {
                    it.next();
                } else {
                    break;
                }
            }
        }
    }
    out
}

impl<'a> Parser<'a> {
    pub fn new(text: &'a str, mut toks: Vec<Tok>, limits: &Limits) -> Self {
        let end = text.len().saturating_sub(1) as u32;
        toks.push(Tok { k: K::End, s: end, e: end });
        let mut p = Parser {
            text,
            toks,
            i: 0,
            b: Builder::new(),
            frames: vec![],
            max_depth: limits.max_depth,
            max_nodes: limits.max_nodes,
            max_edges: limits.max_edges,
            nodes: 0,
            edges: 0,
            c4_type: "",
            title: None,
            acc_title: String::new(),
            acc_descr: String::new(),
        };
        p.settle();
        p
    }

    fn settle(&mut self) {
        while self.i < self.toks.len() && skipped(self.toks[self.i].k) {
            self.i += 1;
        }
    }

    fn k(&self) -> K {
        self.toks[self.i.min(self.toks.len() - 1)].k
    }

    fn next(&mut self) {
        if self.i < self.toks.len() - 1 {
            self.i += 1;
        }
        self.settle();
    }

    /// the kind of the next significant token after the current one
    fn peek(&self) -> K {
        let mut j = self.i + 1;
        while j < self.toks.len() && skipped(self.toks[j].k) {
            j += 1;
        }
        self.toks.get(j).map_or(K::End, |t| t.k)
    }

    fn raw(&self, j: usize) -> &'a str {
        let t = &self.toks[j];
        &self.text[t.s as usize..t.e as usize]
    }

    /// token `j`'s text as Mermaid's parser read it
    fn cook(&self, j: usize) -> Cow<'a, str> {
        decode_placeholders(self.raw(j))
    }

    fn raw_next(&self, j: usize) -> K {
        for t in &self.toks[j + 1..] {
            if t.k != K::Comment {
                return t.k;
            }
        }
        K::End
    }

    fn comment_between(&self, a: usize, b: usize) -> bool {
        let mut comment = false;
        for t in &self.toks[a + 1..b] {
            match t.k {
                K::Comment => comment = true,
                K::Space => {}
                _ => return false,
            }
        }
        comment
    }

    fn line_breaks(&mut self) -> bool {
        if self.k() != K::Newline {
            return false;
        }
        let mut from = self.i;
        self.next();
        while self.k() == K::Newline && self.comment_between(from, self.i) {
            from = self.i;
            self.next();
        }
        true
    }

    fn fail<T>(&self, what: &str) -> R<T> {
        let t = &self.toks[self.i.min(self.toks.len() - 1)];
        let found: String = self.text[t.s as usize..t.e as usize].chars().take(40).collect();
        Err(format!("Expected {what}, got {}", if is_end(t.k) { "the end of the text".to_string() } else if found.is_empty() { "a line break".into() } else { format!("`{found}`") }))
    }

    pub fn document(&mut self) -> R<()> {
        // a header, after the line breaks an empty comment leaves
        while self.k() == K::Newline {
            self.next();
        }
        let K::Header(h) = self.k() else { return self.fail("`C4Context`, `C4Container`, `C4Component`, `C4Dynamic` or `C4Deployment`") };
        self.c4_type = HEADERS[h as usize];
        self.next();
        if !self.line_breaks() {
            return self.fail("a line break");
        }
        if is_end(self.k()) {
            return self.fail("an element, a relation, a boundary or a title");
        }
        while !is_end(self.k()) {
            let after = self.statement()?;
            self.separator(after)?;
        }
        if self.k() == K::End {
            return self.fail("a line break");
        }
        if let Some(f) = self.frames.last() {
            let _ = f;
            return Err("Unclosed boundary: a `{` has no closing `}`".into());
        }
        self.b.check_ends()
    }

    fn separator(&mut self, after: After) -> R<()> {
        let k = self.k();
        if after == After::Opened || self.line_breaks() {
            return Ok(());
        }
        if is_end(k) || (k == K::RBrace && !self.frames.is_empty()) {
            return Ok(());
        }
        if after == After::Other && matches!(k, K::Macro(_)) {
            return Ok(());
        }
        self.fail("a line break")
    }

    fn current(&self) -> i64 {
        self.frames.last().map_or(-1, |f| f.boundary)
    }

    fn statement(&mut self) -> R<After> {
        let k = self.k();
        if k == K::RBrace && !self.frames.is_empty() {
            if self.frames.last().is_some_and(|f| f.count == 0) {
                return Err("Empty boundary: a boundary holds at least one element, relation or style.".into());
            }
            self.frames.pop();
            self.next();
            return Ok(After::Diagram);
        }
        if let Some(d) = match k {
            K::DirTb => Some("TB"),
            K::DirBt => Some("BT"),
            K::DirRl => Some("RL"),
            K::DirLr => Some("LR"),
            _ => None,
        } {
            let at = self.current();
            self.b.direction(at, d);
            self.next();
            return Ok(After::Diagram);
        }
        if let Some(f) = self.frames.last_mut() {
            f.count += 1;
        }
        if matches!(k, K::Title | K::AccDescription | K::AccTitle | K::AccDescr | K::AccDescrBlockValue) {
            if self.frames.last().is_some_and(|f| f.count == 1) {
                return Err("A boundary starts with an element, a relation or a style; move this line below one.".into());
            }
            self.other()?;
            return Ok(After::Other);
        }
        if let K::Macro(m) = k {
            return self.macro_statement(m);
        }
        self.fail("an element, a relation, a boundary or a title")
    }

    fn other(&mut self) -> R<()> {
        let j = self.i;
        let k = self.k();
        match k {
            K::Title => {
                let t = self.cook(j);
                // `title` and the one character after it
                let rest = t.get(5..).map(|r| { let mut c = r.chars(); c.next(); c.as_str() }).unwrap_or("");
                self.title = Some(js_trim(rest).to_string());
                self.next();
            }
            K::AccDescription => {
                let t = self.cook(j);
                let rest = t.get(14..).map(|r| { let mut c = r.chars(); c.next(); c.as_str() }).unwrap_or("");
                self.acc_descr = acc_text(rest);
                self.next();
            }
            K::AccDescrBlockValue => {
                if self.raw_next(j) != K::AccDescrBlockEnd {
                    return Err("Unclosed `accDescr {`: add a closing `}`".into());
                }
                self.acc_descr = acc_text(js_trim(&self.cook(j)));
                self.next();
            }
            _ => {
                self.next();
                let want = if k == K::AccTitle { K::AccTitleValue } else { K::AccDescrValue };
                if self.k() != want || self.raw_next(self.i) == K::End {
                    return self.fail("the text of the line");
                }
                let text = js_trim(&self.cook(self.i)).to_string();
                if k == K::AccTitle {
                    self.acc_title = text;
                } else {
                    self.acc_descr = acc_text(&text);
                }
                self.next();
            }
        }
        Ok(())
    }

    fn macro_statement(&mut self, m: M) -> R<After> {
        let name_tok = self.i;
        self.next();
        let args = self.args(self.raw(name_tok))?;
        let parent = self.current();
        match m {
            M::Element(i) => {
                let before = self.b.elements.len();
                self.b.element(ELEMENT_KINDS[i as usize], i >= 8, &args, parent);
                self.made(self.b.elements.len() > before)?;
                Ok(After::Diagram)
            }
            M::Boundary(i) => {
                let bm = match i {
                    0 => BoundaryMacro { r#type: "system", splice: None, node_kind: None },
                    1 => BoundaryMacro { r#type: "system", splice: Some("ENTERPRISE"), node_kind: None },
                    2 => BoundaryMacro { r#type: "system", splice: Some("SYSTEM"), node_kind: None },
                    _ => BoundaryMacro { r#type: "container", splice: Some("CONTAINER"), node_kind: None },
                };
                self.boundary(bm, &args, parent)
            }
            M::Node(i) => {
                let nk = ["node", "nodeL", "nodeR"][i as usize];
                self.boundary(BoundaryMacro { r#type: "node", splice: None, node_kind: Some(nk) }, &args, parent)
            }
            M::Rel(i) => {
                self.count_edge(&args)?;
                self.b.relation(REL_KINDS[i as usize], &args);
                Ok(After::Diagram)
            }
            M::RelIndex => {
                let rest = if args.is_empty() { &args[..] } else { &args[1..] };
                self.count_edge(rest)?;
                self.b.relation("rel", rest);
                Ok(After::Diagram)
            }
            M::UpdateElementStyle => {
                self.b.element_style(&args);
                Ok(After::Diagram)
            }
            M::UpdateRelStyle => {
                self.b.rel_style(&args);
                Ok(After::Diagram)
            }
            M::UpdateLayoutConfig => {
                self.b.layout(&args);
                Ok(After::Diagram)
            }
        }
    }

    /// the limits count the elements and boundaries made (not the merges) and how deep each sits
    fn made(&mut self, new: bool) -> R<()> {
        if new {
            self.nodes += 1;
            if self.nodes > self.max_nodes {
                return Err(format!("The diagram has more than {} elements and boundaries, the limit.", self.max_nodes));
            }
            if self.frames.len() > self.max_depth {
                return Err(format!("The diagram is nested {} deep here, over the limit of {}.", self.frames.len(), self.max_depth));
            }
        }
        Ok(())
    }

    fn count_edge(&mut self, args: &[Arg]) -> R<()> {
        if args.len() >= 3 {
            self.edges += 1;
            if self.edges > self.max_edges {
                return Err(format!("The diagram has more than {} relations, the limit.", self.max_edges));
            }
        }
        Ok(())
    }

    fn boundary(&mut self, bm: BoundaryMacro, args: &[Arg], parent: i64) -> R<After> {
        let before = self.b.boundaries.len();
        let index = self.b.boundary(bm, args, parent);
        self.made(self.b.boundaries.len() > before)?;
        if self.k() == K::LBrace {
            self.next();
            self.open(index)?;
            if !self.line_breaks() {
                return self.fail("a line break");
            }
            return Ok(After::Opened);
        }
        if self.k() == K::Newline && self.peek() == K::LBrace {
            self.next();
            self.next();
            self.open(index)?;
            self.line_breaks();
            return Ok(After::Opened);
        }
        self.fail("`{`")
    }

    fn open(&mut self, index: usize) -> R<()> {
        self.frames.push(Frame { boundary: index as i64, count: 0 });
        Ok(())
    }

    fn args(&mut self, name: &str) -> R<Vec<Arg>> {
        let mut out: Vec<Arg> = vec![];
        if self.k() == K::AttributeEmpty {
            out.push(Arg { name: None, value: String::new(), markdown: false });
            self.next();
        } else if self.k() == K::ArgsOpen {
            self.next();
        } else {
            return self.fail(&format!("`(` after `{name}`"));
        }
        loop {
            match self.k() {
                K::ArgsClose => {
                    if out.is_empty() {
                        return self.fail("an argument");
                    }
                    self.next();
                    return Ok(out);
                }
                K::Str => {
                    out.push(Arg { name: None, value: js_trim(&self.cook(self.i)).to_string(), markdown: false });
                    self.next();
                }
                K::AttributeEmpty => {
                    out.push(Arg { name: None, value: String::new(), markdown: false });
                    self.next();
                }
                K::QuoteOpen => out.push(self.quoted()?),
                K::KeyStart => out.push(self.named()?),
                K::Newline | K::Eof | K::End => return Err(format!("Unclosed `{name}(`: add a closing `)`")),
                _ => return self.fail("an argument or `)`"),
            }
        }
    }

    fn quoted(&mut self) -> R<Arg> {
        self.next();
        let mut value = String::new();
        if self.k() == K::Str {
            value = js_trim(&self.cook(self.i)).to_string();
            self.next();
        }
        if self.k() != K::QuoteClose {
            return Err("Unclosed string".into());
        }
        self.next();
        let markdown = is_markdown(&value);
        Ok(Arg { name: None, value, markdown })
    }

    fn named(&mut self) -> R<Arg> {
        self.next();
        if self.k() != K::StrKey {
            return self.fail("a name");
        }
        let name = js_trim(&self.cook(self.i)).to_string();
        self.next();
        if self.k() != K::KeyEquals {
            return self.fail("`=\"`");
        }
        self.next();
        if self.k() == K::ValueClose {
            return self.fail("a value");
        }
        if self.k() != K::StrValue {
            return Err("Unclosed named argument".into());
        }
        let value = js_trim(&self.cook(self.i)).to_string();
        self.next();
        if self.k() != K::ValueClose {
            return Err("Unclosed named argument".into());
        }
        self.next();
        let markdown = is_markdown(&value);
        Ok(Arg { name: Some(name), value, markdown })
    }

}

/// `^`[^`]*`$`
fn is_markdown(v: &str) -> bool {
    v.len() >= 2 && v.starts_with('`') && v.ends_with('`') && !v[1..v.len() - 1].contains('`')
}
