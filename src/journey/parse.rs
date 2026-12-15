//! The user journey lexer and parser: the start conditions and rules of `journey.jison` as
//! Mermaid 13's `diagram-journey` ports them (the first rule that matches wins, not the longest),
//! over the prepared text (see `boardkit::prep`), and the model builder `journeyDb.js` was.

use serde::Serialize;
use serde_json::Value;

use crate::boardkit::entities::decode_placeholders;
use crate::boardkit::js::{blanks, char_at, collapse_indents, cmp_utf16, is_word_byte, js_trim, lit_ci, skip_keyword, line_end, space_len, spaces};
use crate::boardkit::yaml::{js_number, number_value};

type R<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum K {
    Newline,
    Journey,
    Title,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccMlValue,
    Section,
    TaskName,
    TaskData,
    Colon,
    Invalid,
    Eof,
}

#[derive(Clone, Copy)]
struct Tok {
    k: K,
    s: usize,
    e: usize,
}

const IN_INITIAL: u8 = 0;
const IN_ACC_TITLE: u8 = 1;
const IN_ACC_DESCR: u8 = 2;
const IN_ACC_ML: u8 = 3;

/// not in `[^#\n;]`
#[inline]
fn line_stop(c: u8) -> bool {
    c == b'#' || c == b'\n' || c == b';'
}

/// not in `[^#:\n;]`
#[inline]
fn name_stop(c: u8) -> bool {
    line_stop(c) || c == b':'
}

fn run_of(b: &[u8], mut i: usize, stop: fn(u8) -> bool) -> usize {
    while i < b.len() && !stop(b[i]) {
        i += 1;
    }
    i
}

/// `word\s[^…]+`: the keyword, one `\s`, and at least one character `stop` rejects
fn keyword_line(t: &str, p: usize, word: &str, stop: fn(u8) -> bool) -> Option<usize> {
    if !lit_ci(t, p, word) {
        return None;
    }
    let q = p + word.len();
    let n = space_len(t, q);
    if n == 0 {
        return None;
    }
    let e = run_of(t.as_bytes(), q + n, stop);
    (e > q + n).then_some(e)
}

fn lex(t: &str) -> R<Vec<Tok>> {
    let b = t.as_bytes();
    let n = b.len();
    let mut out: Vec<Tok> = Vec::with_capacity(n / 6 + 4);
    let mut p = 0;
    let mut state = IN_INITIAL;
    macro_rules! push {
        ($k:expr, $s:expr, $e:expr) => {
            out.push(Tok { k: $k, s: $s, e: $e })
        };
    }
    while p < n {
        match state {
            IN_ACC_TITLE | IN_ACC_DESCR => {
                let e = line_end(t, p);
                push!(if state == IN_ACC_TITLE { K::AccTitleValue } else { K::AccDescrValue }, p, e);
                p = e;
                state = IN_INITIAL;
            }
            IN_ACC_ML => {
                if b[p] == b'}' {
                    p += 1;
                    state = IN_INITIAL;
                } else {
                    let e = t[p..].find('}').map_or(n, |x| p + x);
                    push!(K::AccMlValue, p, e);
                    p = e;
                }
            }
            _ => {
                let c = b[p];
                // `\%%(?!\{)[^\n]*` (jison reads it as one `%`)
                if c == b'%' && b.get(p + 1) != Some(&b'{') {
                    p = line_end(t, p);
                    continue;
                }
                // `[^\}]%%[^\n]*`
                if c != b'}' {
                    // `[^}]` is one UTF-16 unit: half of an astral character, which no `%%` follows
                    let w = char_at(t, p).map_or(1, char::len_utf8);
                    let q = p + w;
                    if w < 4 && b.get(q) == Some(&b'%') && b.get(q + 1) == Some(&b'%') {
                        p = line_end(t, q);
                        continue;
                    }
                }
                if c == b'\n' {
                    let mut e = p + 1;
                    while b.get(e) == Some(&b'\n') {
                        e += 1;
                    }
                    push!(K::Newline, p, e);
                    p = e;
                    continue;
                }
                if space_len(t, p) > 0 {
                    p = spaces(t, p);
                    continue;
                }
                if c == b'#' {
                    p = line_end(t, p);
                    continue;
                }
                let l = c.to_ascii_lowercase();
                if l == b'j' && lit_ci(t, p, "journey") && !b.get(p + 7).is_some_and(|&x| is_word_byte(x)) {
                    push!(K::Journey, p, p + 7);
                    p += 7;
                    continue;
                }
                if l == b't' {
                    if let Some(e) = keyword_line(t, p, "title", line_stop) {
                        push!(K::Title, p, e);
                        p = e;
                        continue;
                    }
                }
                if l == b'a' {
                    let title = lit_ci(t, p, "acctitle");
                    if title || lit_ci(t, p, "accdescr") {
                        let j = spaces(t, p + 8);
                        if b.get(j) == Some(&b':') {
                            let e = spaces(t, j + 1);
                            push!(if title { K::AccTitle } else { K::AccDescr }, p, e);
                            p = e;
                            state = if title { IN_ACC_TITLE } else { IN_ACC_DESCR };
                            continue;
                        }
                        if !title && b.get(j) == Some(&b'{') {
                            p = spaces(t, j + 1);
                            state = IN_ACC_ML;
                            continue;
                        }
                    }
                }
                if l == b's' {
                    if let Some(e) = keyword_line(t, p, "section", name_stop) {
                        push!(K::Section, p, e);
                        p = e;
                        continue;
                    }
                }
                if !name_stop(c) {
                    let e = run_of(b, p, name_stop);
                    push!(K::TaskName, p, e);
                    p = e;
                    continue;
                }
                if c == b':' {
                    let e = run_of(b, p + 1, line_stop);
                    if e > p + 1 {
                        push!(K::TaskData, p, e);
                        p = e;
                    } else {
                        push!(K::Colon, p, p + 1);
                        p += 1;
                    }
                    continue;
                }
                // `.`: one character (`;`)
                let w = char_at(t, p).map_or(1, char::len_utf8);
                push!(K::Invalid, p, p + w);
                p += w;
            }
        }
    }
    if state != IN_INITIAL {
        // jison's lexer gives no end of text after a value that runs to the end
        return Err(match state {
            IN_ACC_TITLE => "Expected the accessible title after `accTitle:`, got the end of the text.".into(),
            IN_ACC_DESCR => "Expected the accessible description after `accDescr:`, got the end of the text.".into(),
            _ => "Unclosed description: `accDescr {` has no closing `}`.".into(),
        });
    }
    push!(K::Eof, n, n);
    Ok(out)
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Section {
    pub name: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Task {
    pub name: String,
    /// `Number()` of the score text; JSON has no NaN, so it is `null` then
    pub score: Value,
    pub people: Vec<String>,
    pub section: String,
    #[serde(rename = "sectionIndex", skip_serializing_if = "Option::is_none")]
    pub section_index: Option<usize>,
}

impl Task {
    /// the score as a number, if it is one
    pub fn score_value(&self) -> Option<f64> {
        self.score.as_f64()
    }
}

/// What Mermaid's parser builds for a user journey (its `JourneyModel`, minus AST ids and
/// warnings).
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Document {
    pub sections: Vec<Section>,
    pub tasks: Vec<Task>,
    /// unique names over every task's `people`, sorted by code unit
    pub actors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
}

fn cook(t: &str, tok: Tok) -> String {
    decode_placeholders(&t[tok.s..tok.e]).into_owned()
}

fn describe(t: &str, tok: Tok) -> String {
    match tok.k {
        K::Eof => "the end of the text".into(),
        K::Newline => "a line break".into(),
        _ => {
            let s = js_trim(&t[tok.s..tok.e]);
            let line: String = s.chars().take_while(|c| *c != '\n').collect();
            let cut: String = line.chars().take(24).collect();
            if cut.len() < s.len() { format!("`{cut}…`") } else { format!("`{s}`") }
        }
    }
}

pub(crate) fn parse_prepared(t: &str, front_title: Option<String>, max_nodes: usize) -> R<Document> {
    let toks = lex(t)?;
    let mut i = 0;
    if toks[0].k != K::Journey {
        return Err(format!("Expected `journey`, got {}: a user journey starts with `journey`.", describe(t, toks[0])));
    }
    i += 1;
    let mut doc = Document { sections: vec![], tasks: vec![], actors: vec![], title: None, acc_title: String::new(), acc_descr: String::new() };
    let mut actors: Vec<String> = vec![];
    let mut items = 0usize;
    loop {
        let tok = toks[i];
        match tok.k {
            K::Eof => break,
            K::Newline => i += 1,
            K::Title => {
                doc.title = Some(skip_keyword(&cook(t, tok), 5).to_string());
                i += 1;
            }
            K::AccTitle | K::AccDescr => {
                let v = toks[i + 1];
                let raw = cook(t, v);
                let s = js_trim(&raw);
                if tok.k == K::AccTitle {
                    doc.acc_title = s.to_string();
                } else {
                    doc.acc_descr = collapse_indents(s);
                }
                i += 2;
            }
            K::AccMlValue => {
                doc.acc_descr = collapse_indents(js_trim(&cook(t, tok)));
                i += 1;
            }
            K::Section => {
                items += 1;
                if items > max_nodes {
                    return Err(format!("The diagram has more than {max_nodes} sections and tasks, the limit."));
                }
                doc.sections.push(Section { name: skip_keyword(&cook(t, tok), 7).to_string() });
                i += 1;
            }
            K::TaskName => {
                let d = toks[i + 1];
                if d.k != K::TaskData {
                    return Err(format!("Expected `:` and a score, e.g. `Make tea: 5`, got {}.", describe(t, d)));
                }
                items += 1;
                if items > max_nodes {
                    return Err(format!("The diagram has more than {max_nodes} sections and tasks, the limit."));
                }
                let name = cook(t, tok);
                let data = cook(t, d);
                let pieces: Vec<&str> = data[1..].split(':').collect();
                let score = match js_number(&Value::String(pieces[0].to_string())) {
                    Some(f) if f.is_finite() => number_value(f),
                    _ => Value::Null,
                };
                let people: Vec<String> = if pieces.len() == 1 { vec![] } else { pieces[1].split(',').map(|s| js_trim(s).to_string()).collect() };
                for p in &people {
                    actors.push(p.clone());
                }
                let at = doc.sections.len().checked_sub(1);
                doc.tasks.push(Task {
                    name,
                    score,
                    people,
                    section: at.map(|a| doc.sections[a].name.clone()).unwrap_or_default(),
                    section_index: at,
                });
                i += 2;
            }
            _ => {
                let why = match tok.k {
                    K::Journey => "`journey` starts the diagram and comes only once",
                    K::Invalid => "`;` does not end a statement in a user journey: put each statement on its own line",
                    K::TaskData | K::Colon => "a task needs a name before its `:`, e.g. `Make tea: 5`",
                    _ => "",
                };
                return Err(format!("Expected a statement, got {}: {why}.", describe(t, tok)));
            }
        }
    }
    actors.sort_by(|a, b| cmp_utf16(a, b));
    actors.dedup();
    doc.actors = actors;
    if doc.title.is_none() {
        doc.title = front_title;
    }
    let _ = blanks;
    Ok(doc)
}
