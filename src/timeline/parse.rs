//! The timeline lexer and parser: the start conditions and rules of `timeline.jison` as Mermaid
//! 13's `diagram-timeline` ports them (the first rule that matches wins, not the longest), over
//! the prepared text (see `boardkit::prep`), and the model `timelineDb` built.

use serde::Serialize;

use crate::boardkit::entities::decode_placeholders;
use crate::boardkit::js::{char_at, collapse_indents, is_word_byte, js_trim, lit_ci, line_end, skip_keyword, space_len, spaces};

type R<T> = Result<T, String>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum K {
    Newline,
    Timeline,
    TimelineLr,
    TimelineTd,
    Title,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccMlStart,
    AccMlValue,
    AccMlEnd,
    Section,
    Period,
    Event,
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
                    push!(K::AccMlEnd, p, p + 1);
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
                if c == b'%' && b.get(p + 1) != Some(&b'{') {
                    p = line_end(t, p);
                    continue;
                }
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
                if l == b't' {
                    // `timeline[ \t]+LR\b`, `timeline[ \t]+TD\b`, `timeline\b`
                    if lit_ci(t, p, "timeline") {
                        let e = p + 8;
                        let mut j = e;
                        while matches!(b.get(j), Some(b' ' | b'\t')) {
                            j += 1;
                        }
                        if j > e && (lit_ci(t, j, "lr") || lit_ci(t, j, "td")) && !b.get(j + 2).is_some_and(|&x| is_word_byte(x)) {
                            push!(if b[j].eq_ignore_ascii_case(&b'l') { K::TimelineLr } else { K::TimelineTd }, p, j + 2);
                            p = j + 2;
                            continue;
                        }
                        if !b.get(e).is_some_and(|&x| is_word_byte(x)) {
                            push!(K::Timeline, p, e);
                            p = e;
                            continue;
                        }
                    }
                    // `title\s[^\n]+`
                    if lit_ci(t, p, "title") {
                        let w = space_len(t, p + 5);
                        if w > 0 {
                            let e = line_end(t, p + 5 + w);
                            if e > p + 5 + w {
                                push!(K::Title, p, e);
                                p = e;
                                continue;
                            }
                        }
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
                            let e = spaces(t, j + 1);
                            push!(K::AccMlStart, p, j + 1);
                            p = e;
                            state = IN_ACC_ML;
                            continue;
                        }
                    }
                }
                if l == b's' && lit_ci(t, p, "section") {
                    // `section\s[^:\n]+`
                    let w = space_len(t, p + 7);
                    if w > 0 {
                        let q = p + 7 + w;
                        let mut e = q;
                        while e < n && b[e] != b':' && b[e] != b'\n' {
                            e += 1;
                        }
                        if e > q {
                            push!(K::Section, p, e);
                            p = e;
                            continue;
                        }
                    }
                }
                if c == b':' {
                    // `:\s(?:[^:\n]|:(?!\s))+`
                    let w = space_len(t, p + 1);
                    if w > 0 {
                        let q = p + 1 + w;
                        let mut e = q;
                        while e < n && b[e] != b'\n' && !(b[e] == b':' && space_len(t, e + 1) > 0) {
                            e += 1;
                        }
                        if e > q {
                            push!(K::Event, p, e);
                            p = e;
                            continue;
                        }
                    }
                    push!(K::Invalid, p, p + 1);
                    p += 1;
                    continue;
                }
                // `[^#:\n]+`
                let mut e = p + 1;
                while e < n && b[e] != b'#' && b[e] != b':' && b[e] != b'\n' {
                    e += 1;
                }
                push!(K::Period, p, e);
                p = e;
            }
        }
    }
    if state != IN_INITIAL {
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
    pub text: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Event {
    pub text: String,
}

#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Period {
    pub text: String,
    /// index of the section the period is in
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<usize>,
    pub events: Vec<Event>,
}

/// What Mermaid's parser builds for a timeline (its `TimelineModel`, minus AST ids and warnings).
#[derive(Serialize, Debug, Clone, PartialEq)]
pub struct Document {
    /// `LR` or `TD`
    pub direction: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
    pub sections: Vec<Section>,
    pub periods: Vec<Period>,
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
    let mut doc = Document { direction: "LR".into(), title: None, acc_title: String::new(), acc_descr: String::new(), sections: vec![], periods: vec![] };
    match toks[0].k {
        K::Timeline | K::TimelineLr => {}
        K::TimelineTd => doc.direction = "TD".into(),
        _ => return Err(format!("Expected `timeline`, got {}: a timeline starts with `timeline`, `timeline LR` or `timeline TD`.", describe(t, toks[0]))),
    }
    i += 1;
    let mut title: Option<String> = None;
    let mut items = 0usize;
    let bump = |items: &mut usize| -> R<()> {
        *items += 1;
        if *items > max_nodes { Err(format!("The diagram has more than {max_nodes} sections, periods and events, the limit.")) } else { Ok(()) }
    };
    loop {
        let tok = toks[i];
        match tok.k {
            K::Eof => break,
            K::Newline => i += 1,
            K::Period => {
                bump(&mut items)?;
                doc.periods.push(Period { text: cook(t, tok), section: doc.sections.len().checked_sub(1), events: vec![] });
                i += 1;
            }
            K::Event => {
                let Some(p) = doc.periods.last_mut() else {
                    return Err("An event needs a time period before it: write it as `<period> : <event>`, e.g. `2002 : LinkedIn`.".into());
                };
                bump(&mut items)?;
                p.events.push(Event { text: skip_keyword(&cook(t, tok), 1).to_string() });
                i += 1;
            }
            K::Section => {
                bump(&mut items)?;
                doc.sections.push(Section { text: skip_keyword(&cook(t, tok), 7).to_string() });
                i += 1;
            }
            K::Title => {
                title = Some(skip_keyword(&cook(t, tok), 5).to_string());
                i += 1;
            }
            K::AccTitle | K::AccDescr => {
                let raw = cook(t, toks[i + 1]);
                let s = js_trim(&raw);
                if tok.k == K::AccTitle {
                    doc.acc_title = s.to_string();
                } else {
                    doc.acc_descr = collapse_indents(s);
                }
                i += 2;
            }
            K::AccMlStart => {
                i += 1;
                let mut text = None;
                if toks[i].k == K::AccMlValue {
                    text = Some(collapse_indents(js_trim(&cook(t, toks[i]))));
                    i += 1;
                }
                if toks[i].k != K::AccMlEnd {
                    return Err("Unclosed description: `accDescr {` has no closing `}`.".into());
                }
                i += 1;
                if let Some(x) = text {
                    doc.acc_descr = x;
                }
            }
            _ => {
                let why = match tok.k {
                    K::Timeline | K::TimelineLr | K::TimelineTd => "`timeline` starts the diagram and comes only once",
                    K::Invalid => "an event is `:`, a blank and its text, e.g. `2002 : LinkedIn`",
                    _ => "",
                };
                return Err(format!("Expected a statement, got {}: {why}.", describe(t, tok)));
            }
        }
    }
    doc.title = match title {
        Some(x) if !js_trim(&x).is_empty() || front_title.is_none() => Some(x),
        Some(_) | None => front_title,
    };
    Ok(doc)
}
