//! The gantt parser: recursive descent over the lexer's tokens, the rules of Mermaid 12's
//! `gantt.jison` (as Mermaid 13's `diagram-gantt` ports them rule for rule), building the model
//! v12's DB built. It stops at the first problem: Mermaid rejects the same texts.
//!
//! jison rejects: a first token that is not `gantt`, a second `gantt`, a task text with no data
//! after it, data with no task text, a `click` with neither `href` nor `call`, an ISO date or
//! `accDescription` where a statement starts, `%%{` with no directive name, and a text that ends
//! inside a value (an unclosed `accDescr {`, link or call). v12's DB adds task data that is only
//! tags (a `TypeError` in `addTask`). Mermaid 13 accepts `topAxis`, which v12's DB threw on.

use std::borrow::Cow;
use std::collections::HashSet;

use super::lex::{K, Tok};
use super::model::{Call, Click, Document, Section, Task};
use super::yaml::is_js_space;
use super::Limits;

type R<T> = Result<T, String>;

const PH_OPEN: &str = "ﬂ°";
const PH_CLOSE: &str = "¶ß";

/// the character references Mermaid decodes; the first 20 are the legacy ones HTML reads even
/// without a `;`
const LEGACY: [&str; 20] = ["amp", "lt", "gt", "quot", "nbsp", "shy", "copy", "reg", "deg", "plusmn", "times", "divide", "middot", "sect", "para", "pound", "yen", "cent", "laquo", "raquo"];
const NAMED: &[&str] = &[
    "apos", "trade", "bull", "hellip", "ndash", "mdash", "lsquo", "rsquo", "ldquo", "rdquo", "euro", "larr", "rarr", "uarr", "darr", "harr", "rArr", "lArr", "hArr", "ne", "le", "ge", "infin", "check", "hearts", "colon", "semi", "vert", "verbar", "lpar", "rpar", "lsqb", "rsqb", "lcub", "rcub", "num",
];

/// whether Mermaid decodes `&name;`: a known name, or a name that starts with a legacy one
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

const TAGS: [&str; 5] = ["active", "done", "crit", "milestone", "vert"];
const WEEKDAY: [&str; 7] = ["monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday"];

/// v12 `mergeTokens`: lower case, split on blanks and commas, each token once, appended
fn merge_tokens(list: &mut Vec<String>, seen: &mut HashSet<String>, text: &str) {
    let lower = text.to_lowercase();
    for t in lower.split(|c: char| c == ',' || is_js_space(c)) {
        if t.is_empty() || seen.contains(t) {
            continue;
        }
        seen.insert(t.to_string());
        list.push(t.to_string());
    }
}

/// v12's common DB: `setAccDescription` folds the blanks after each line break
fn description(text: &str, title: bool) -> String {
    if title || !text.contains('\n') {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len());
    let mut it = text.chars().peekable();
    while let Some(c) = it.next() {
        out.push(c);
        if c == '\n' {
            while it.peek().is_some_and(|&d| is_js_space(d)) {
                it.next();
            }
        }
    }
    out
}

/// v12 `parseData`: the data after its `:` split on `,`, the leading tags taken off, the rest
/// trimmed; none when nothing is left after the tags (v12 threw a TypeError there)
fn split_data(data: &str) -> Option<(Vec<String>, Vec<String>)> {
    let data = data.strip_prefix(':').unwrap_or(data);
    let parts: Vec<&str> = data.split(',').collect();
    let mut tags: Vec<String> = Vec::new();
    let mut k = 0;
    let mut found = true;
    while found {
        found = false;
        for tag in TAGS {
            let part = parts.get(k)?;
            if js_trim(part) != tag {
                continue;
            }
            if !tags.iter().any(|t| t == tag) {
                tags.push(tag.to_string());
            }
            k += 1;
            found = true;
        }
    }
    if k >= parts.len() {
        return None;
    }
    Some((tags, parts[k..].iter().map(|p| js_trim(p).to_string()).collect()))
}

struct Parser<'a> {
    text: &'a str,
    toks: &'a [Tok],
    i: usize,
    limits: &'a Limits,
    // the model
    title: Option<String>,
    acc_title: String,
    acc_descr: String,
    date_format: String,
    axis_format: String,
    tick_interval: Option<String>,
    today_marker: String,
    includes: Vec<String>,
    excludes: Vec<String>,
    seen_inc: HashSet<String>,
    seen_exc: HashSet<String>,
    inclusive: bool,
    top_axis: bool,
    weekday: Option<String>,
    weekend: String,
    sections: Vec<Section>,
    tasks: Vec<Task>,
    clicks: Vec<Click>,
    auto_ids: usize,
}

pub(crate) fn parse(text: &str, toks: &[Tok], limits: &Limits, fm_title: Option<String>) -> R<Document> {
    let mut p = Parser {
        text,
        toks,
        i: 0,
        limits,
        title: None,
        acc_title: String::new(),
        acc_descr: String::new(),
        date_format: String::new(),
        axis_format: String::new(),
        tick_interval: None,
        today_marker: String::new(),
        includes: Vec::new(),
        excludes: Vec::new(),
        seen_inc: HashSet::new(),
        seen_exc: HashSet::new(),
        inclusive: false,
        top_axis: false,
        weekday: None,
        weekend: "saturday".into(),
        sections: Vec::new(),
        tasks: Vec::new(),
        clicks: Vec::new(),
        auto_ids: 0,
    };
    p.header()?;
    p.document()?;
    // v12 set the front-matter title before parsing, so an in-text one replaces it
    let title = p.title.take().or(fm_title);
    Ok(Document {
        acc_title: p.acc_title,
        acc_descr: p.acc_descr,
        date_format: p.date_format,
        axis_format: p.axis_format,
        today_marker: p.today_marker,
        includes: p.includes,
        excludes: p.excludes,
        inclusive_end_dates: p.inclusive,
        top_axis: p.top_axis,
        weekend: p.weekend,
        sections: p.sections,
        tasks: p.tasks,
        clicks: p.clicks,
        title,
        tick_interval: p.tick_interval,
        weekday: p.weekday,
    })
}

impl Parser<'_> {
    fn kind(&self) -> K {
        self.toks.get(self.i).map_or(K::Eof, |t| t.k)
    }

    fn next(&mut self) -> usize {
        let j = self.i;
        if self.i < self.toks.len() {
            self.i += 1;
        }
        j
    }

    fn slice(&self, j: usize) -> &str {
        let t = self.toks[j];
        &self.text[t.s as usize..t.e as usize]
    }

    /// a token's text as v12's parser read it (entities decoded)
    fn raw(&self, j: usize) -> String {
        decode_placeholders(self.slice(j)).into_owned()
    }

    /// a token's text after `prefix` characters (a keyword and the one blank after it)
    fn after(&self, j: usize, prefix: usize) -> String {
        let s = self.slice(j);
        let at = s.char_indices().nth(prefix).map_or(s.len(), |(i, _)| i);
        decode_placeholders(&s[at..]).into_owned()
    }

    fn line_of(&self, j: usize) -> usize {
        let at = self.toks.get(j).map_or(self.text.len(), |t| t.s as usize);
        self.text.as_bytes()[..at.min(self.text.len())].iter().filter(|&&b| b == b'\n').count() + 1
    }

    fn fail<T>(&self, what: &str) -> R<T> {
        Err(format!("Error at line {}: unexpected {}; expected {what}", self.line_of(self.i), self.describe()))
    }

    fn describe(&self) -> String {
        match self.kind() {
            K::Eof | K::EndInValue => "the end of the text".into(),
            K::Newline => "a line break".into(),
            _ => format!("`{}`", self.slice(self.i).trim().chars().take(30).collect::<String>()),
        }
    }

    fn header(&mut self) -> R<()> {
        if self.kind() != K::Gantt {
            return Err("a gantt chart starts with `gantt`".into());
        }
        self.next();
        Ok(())
    }

    fn document(&mut self) -> R<()> {
        loop {
            match self.kind() {
                K::Eof => return Ok(()),
                K::EndInValue => return self.fail("the end of a value that is never closed"),
                K::Newline => {
                    self.next();
                }
                _ => self.line()?,
            }
        }
    }

    fn line(&mut self) -> R<()> {
        match self.kind() {
            K::DateFormat | K::AxisFormat | K::TickInterval | K::Includes | K::Excludes | K::TodayMarker => self.value_setting(),
            K::TaskText => self.task(),
            K::Section => self.section(),
            K::ClickKeyword => self.click(),
            K::Title => {
                let j = self.next();
                self.title = Some(self.after(j, 6));
                Ok(())
            }
            K::AccTitle | K::AccDescr => self.acc_statement(),
            K::AccDescrMultiline => self.multiline_description(),
            K::InclusiveEndDates => {
                self.next();
                self.inclusive = true;
                Ok(())
            }
            K::TopAxis => {
                self.next();
                self.top_axis = true;
                Ok(())
            }
            K::Weekday(d) => {
                self.next();
                self.weekday = Some(WEEKDAY[d as usize].to_string());
                Ok(())
            }
            K::Weekend(d) => {
                self.next();
                self.weekend = WEEKDAY[d as usize].to_string();
                Ok(())
            }
            K::Gantt => self.fail("a statement (`gantt` starts the chart and comes only once)"),
            K::OpenDirective => Err(format!("Unexpected `%%{{` at line {}", self.line_of(self.i))),
            _ => self.fail("a task such as `Design :a1, 2024-01-01, 3d`, a section or a setting"),
        }
    }

    fn value_setting(&mut self) -> R<()> {
        let kind = self.kind();
        let j = self.next();
        let (prefix, setting) = match kind {
            K::DateFormat => (11, 0),
            K::AxisFormat => (11, 1),
            K::TickInterval => (13, 2),
            K::Includes => (9, 3),
            K::Excludes => (9, 4),
            _ => (12, 5),
        };
        let value = self.after(j, prefix);
        match setting {
            0 => self.date_format = value,
            1 => self.axis_format = value,
            2 => self.tick_interval = Some(value),
            5 => self.today_marker = value,
            3 => merge_tokens(&mut self.includes, &mut self.seen_inc, &value),
            _ => merge_tokens(&mut self.excludes, &mut self.seen_exc, &value),
        }
        Ok(())
    }

    fn acc_statement(&mut self) -> R<()> {
        let title = self.kind() == K::AccTitle;
        self.next();
        let value_kind = if title { K::AccTitleValue } else { K::AccDescrValue };
        if self.kind() != value_kind {
            return self.fail("text after `accTitle:` / `accDescr:`");
        }
        let v = self.next();
        let text = description(js_trim(&self.raw(v)), title);
        if title {
            self.acc_title = text;
        } else {
            self.acc_descr = text;
        }
        Ok(())
    }

    /// `accDescr { … }`: the text up to `}`, trimmed; `accDescr {}` sets nothing
    fn multiline_description(&mut self) -> R<()> {
        self.next();
        let mut text = None;
        if self.kind() == K::AccDescrMultilineValue {
            let v = self.next();
            if self.kind() != K::AccDescrMultilineEnd {
                return self.fail("a `}` closing `accDescr {`");
            }
            text = Some(description(js_trim(&self.raw(v)), false));
        }
        if self.kind() != K::AccDescrMultilineEnd {
            return self.fail("a `}` closing `accDescr {`");
        }
        self.next();
        if let Some(t) = text {
            self.acc_descr = t;
        }
        Ok(())
    }

    fn check_nodes(&self) -> R<()> {
        let n = self.sections.len() + self.tasks.len();
        if n > self.limits.max_nodes {
            return Err(format!("The diagram has {n} sections and tasks, over the limit of {}.", self.limits.max_nodes));
        }
        Ok(())
    }

    fn section(&mut self) -> R<()> {
        let j = self.next();
        let text = self.after(j, 8);
        self.sections.push(Section { text });
        self.check_nodes()
    }

    fn task(&mut self) -> R<()> {
        let text_at = self.next();
        if self.kind() != K::TaskData {
            return self.fail("task data such as `:3d` or `:a1, 2024-01-01, 3d`");
        }
        let data_at = self.next();
        let text = self.raw(text_at);
        let data = self.raw(data_at);
        let Some((tags, fields)) = split_data(&data) else {
            return Err("A task needs a start, an end or a duration after its tags, e.g. `Design :done, 2024-01-01, 3d`.".into());
        };
        let many = fields.len() >= 3;
        let too_many = fields.len() > 3;
        // More than three fields: v12's `parseData` set no id (and counted none)
        let id = if !many {
            self.auto_ids += 1;
            format!("task{}", self.auto_ids)
        } else if !too_many {
            fields[0].clone()
        } else {
            String::new()
        };
        let prev = self.tasks.last();
        let end = fields[if many { 2 } else { fields.len() - 1 }].clone();
        let start = (fields.len() > 1).then(|| fields[if many { 1 } else { 0 }].clone());
        let prev_id = prev.filter(|p| p.fields.len() <= 3).map(|p| p.id.clone());
        let section = self.sections.len().checked_sub(1);
        self.tasks.push(Task { id, text, tags, fields, end, section, start, prev_id });
        self.check_nodes()
    }

    fn click(&mut self) -> R<()> {
        self.next();
        if self.kind() != K::ClickId || self.toks[self.i].s == self.toks[self.i].e {
            return self.fail("task ids such as `a1,a2`");
        }
        let ids_at = self.next();
        let ids: Vec<String> = self.raw(ids_at).split(',').map(str::to_string).collect();
        if self.kind() == K::ClickEnd {
            self.next();
        }
        let mut href = None;
        let mut call = None;
        match self.kind() {
            K::CallKeyword => {
                call = Some(self.callback()?);
                if self.kind() == K::HrefKeyword {
                    href = Some(self.link()?);
                }
            }
            K::HrefKeyword => {
                href = Some(self.link()?);
                if self.kind() == K::CallKeyword {
                    call = Some(self.callback()?);
                }
            }
            _ => return self.fail("a link such as `href \"https://…\"` or a callback such as `call show()`"),
        }
        let after_tasks = self.tasks.len();
        self.clicks.push(Click { ids, href, call, after_tasks });
        Ok(())
    }

    /// `call <name>(<args>)`, `call <name>()`
    fn callback(&mut self) -> R<Call> {
        self.next();
        if self.kind() != K::CallbackName {
            return self.fail("a function name");
        }
        let name_at = self.next();
        let name = self.raw(name_at);
        match self.kind() {
            K::CallbackEmptyArgs => {
                self.next();
                Ok(Call { name, args: None })
            }
            K::CallbackArgsOpen => {
                self.next();
                if self.kind() != K::CallbackArgs {
                    return self.fail("callback arguments");
                }
                let a = self.next();
                if self.kind() != K::CallbackArgsClose {
                    return self.fail("a `)` closing the callback arguments");
                }
                self.next();
                Ok(Call { name, args: Some(self.raw(a)) })
            }
            _ => self.fail("`(` after the function name"),
        }
    }

    /// `href "<url>"`
    fn link(&mut self) -> R<String> {
        self.next();
        if self.kind() != K::Href {
            return self.fail("a link between the quotes");
        }
        let url = self.raw(self.i);
        self.next();
        if self.kind() != K::HrefEnd {
            return self.fail("a closing `\"`");
        }
        self.next();
        Ok(url)
    }
}
