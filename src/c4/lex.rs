//! The C4 lexer: a port of Mermaid 13's (`diagram-c4/src/parser/lexer.ts`), which keeps the start
//! conditions and rule order of Mermaid 12's `c4Diagram.jison`: the first rule that matches wins,
//! keywords are case-sensitive and word-bounded, and an unquoted argument stops at `,`, `)` or
//! the line end. It reads the prepared text (see `prep.rs`) and writes `(kind, start, end)`
//! tokens; no token owns a string. Every scan is linear in the text it consumes.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub(crate) enum K {
    DirTb,
    DirBt,
    DirRl,
    DirLr,
    Title,
    AccDescription,
    AccTitle,
    AccTitleValue,
    AccDescr,
    AccDescrValue,
    AccDescrBlockStart,
    AccDescrBlockValue,
    AccDescrBlockEnd,
    Header(u8),
    /// a macro keyword
    Macro(M),
    EofInStruct,
    AttributeEmpty,
    Str,
    StrKey,
    StrValue,
    LBrace,
    RBrace,
    Eof,
    /// the end of the token stream (the lexer ended inside a value)
    End,
    ArgsOpen,
    ArgsClose,
    Comma,
    QuoteOpen,
    QuoteClose,
    KeyStart,
    KeyEquals,
    ValueClose,
    Newline,
    Comment,
    Space,
    Error,
}

/// the macros: element kinds by their keyword, boundaries, relations and styles
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum M {
    /// element: the kind name (index into `ELEMENT_KINDS`), with whether it takes `techn`
    Element(u8),
    /// `Boundary`, `Enterprise_Boundary`, `System_Boundary`, `Container_Boundary`
    Boundary(u8),
    /// `Node`, `Node_L`, `Node_R`
    Node(u8),
    /// `Rel`, `BiRel`, `Rel_U` ... (index into `REL_KINDS`), `RelIndex`
    Rel(u8),
    RelIndex,
    UpdateElementStyle,
    UpdateRelStyle,
    UpdateLayoutConfig,
}

pub(crate) const HEADERS: [&str; 5] = ["C4Context", "C4Container", "C4Component", "C4Dynamic", "C4Deployment"];

pub(crate) const ELEMENT_KINDS: [&str; 20] = [
    "person",
    "external_person",
    "system",
    "system_db",
    "system_queue",
    "external_system",
    "external_system_db",
    "external_system_queue",
    "container",
    "container_db",
    "container_queue",
    "external_container",
    "external_container_db",
    "external_container_queue",
    "component",
    "component_db",
    "component_queue",
    "external_component",
    "external_component_db",
    "external_component_queue",
];

pub(crate) const REL_KINDS: [&str; 7] = ["rel", "birel", "rel_u", "rel_d", "rel_l", "rel_r", "rel_b"];

/// every keyword with its token, the longest 19 characters
fn keyword(w: &str) -> Option<K> {
    use M::*;
    let m = match w {
        "Person" => Element(0),
        "Person_Ext" => Element(1),
        "System" => Element(2),
        "SystemDb" => Element(3),
        "SystemQueue" => Element(4),
        "System_Ext" => Element(5),
        "SystemDb_Ext" => Element(6),
        "SystemQueue_Ext" => Element(7),
        "Container" => Element(8),
        "ContainerDb" => Element(9),
        "ContainerQueue" => Element(10),
        "Container_Ext" => Element(11),
        "ContainerDb_Ext" => Element(12),
        "ContainerQueue_Ext" => Element(13),
        "Component" => Element(14),
        "ComponentDb" => Element(15),
        "ComponentQueue" => Element(16),
        "Component_Ext" => Element(17),
        "ComponentDb_Ext" => Element(18),
        "ComponentQueue_Ext" => Element(19),
        "Boundary" => Boundary(0),
        "Enterprise_Boundary" => Boundary(1),
        "System_Boundary" => Boundary(2),
        "Container_Boundary" => Boundary(3),
        "Deployment_Node" | "Node" => Node(0),
        "Node_L" => Node(1),
        "Node_R" => Node(2),
        "Rel" => Rel(0),
        "BiRel" => Rel(1),
        "Rel_Up" | "Rel_U" => Rel(2),
        "Rel_Down" | "Rel_D" => Rel(3),
        "Rel_Left" | "Rel_L" => Rel(4),
        "Rel_Right" | "Rel_R" => Rel(5),
        "Rel_Back" => Rel(6),
        "RelIndex" => RelIndex,
        "UpdateElementStyle" => UpdateElementStyle,
        "UpdateRelStyle" => UpdateRelStyle,
        "UpdateLayoutConfig" => UpdateLayoutConfig,
        _ => {
            return HEADERS.iter().position(|h| *h == w).map(|i| K::Header(i as u8));
        }
    };
    Some(K::Macro(m))
}

const KEYWORD_MAX: usize = 19;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Tok {
    pub k: K,
    pub s: u32,
    pub e: u32,
}

const INITIAL: u8 = 0;
const MACRO: u8 = 1;
const ATTRIBUTE: u8 = 2;
const STRING: u8 = 3;
const STRING_KV: u8 = 4;
const STRING_KV_KEY: u8 = 5;
const STRING_KV_VALUE: u8 = 6;
const ACC_TITLE: u8 = 7;
const ACC_DESCR: u8 = 8;
const ACC_DESCR_MULTI: u8 = 9;

#[inline]
fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// the length of the JS whitespace character at `i` (0: none), the text being UTF-8
#[inline]
fn space_len(t: &[u8], i: usize) -> usize {
    match t.get(i) {
        Some(b' ' | 9..=13) => 1,
        Some(0xC2) => (t.get(i + 1) == Some(&0xA0)) as usize * 2,
        Some(0xE1) => (t.get(i + 1) == Some(&0x9A) && t.get(i + 2) == Some(&0x80)) as usize * 3,
        Some(0xE2) => match (t.get(i + 1), t.get(i + 2)) {
            (Some(0x80), Some(0x80..=0x8A | 0xA8 | 0xA9 | 0xAF)) => 3,
            (Some(0x81), Some(0x9F)) => 3,
            _ => 0,
        },
        Some(0xE3) => (t.get(i + 1) == Some(&0x80) && t.get(i + 2) == Some(&0x80)) as usize * 3,
        Some(0xEF) => (t.get(i + 1) == Some(&0xBB) && t.get(i + 2) == Some(&0xBF)) as usize * 3,
        _ => 0,
    }
}

struct Lexer<'a> {
    t: &'a [u8],
    /// the text's length before the appended line break
    len: usize,
    /// including it
    n: usize,
    toks: Vec<Tok>,
    stack: Vec<u8>,
    state: u8,
    p: usize,
}

/// Lex the prepared text (which ends in the appended line break).
pub(crate) fn lex(text: &str) -> Vec<Tok> {
    let t = text.as_bytes();
    let n = t.len();
    let mut l = Lexer { t, len: n - 1, n, toks: Vec::with_capacity(n / 5 + 8), stack: Vec::new(), state: INITIAL, p: 0 };
    l.run();
    l.toks
}

impl Lexer<'_> {
    #[inline]
    fn at(&self, i: usize) -> u8 {
        self.t.get(i).copied().unwrap_or(0)
    }

    fn emit(&mut self, k: K, s: usize, end: usize) {
        self.emit_to(k, s, end, end);
    }

    fn emit_to(&mut self, k: K, s: usize, end: usize, next: usize) {
        let a = s.min(self.len);
        let last = end.min(self.len);
        let b = if last > s { last } else { a };
        self.toks.push(Tok { k, s: a as u32, e: b as u32 });
        self.p = next;
    }

    fn begin(&mut self, k: K, end: usize, state: u8) {
        self.emit(k, self.p, end);
        self.stack.push(self.state);
        self.state = state;
    }

    fn pop(&mut self, k: K, end: usize) {
        self.emit(k, self.p, end);
        self.state = self.stack.pop().unwrap_or(INITIAL);
    }

    fn pop_state(&mut self) {
        self.state = self.stack.pop().unwrap_or(INITIAL);
    }

    fn line_end(&self, q: usize) -> usize {
        let q = q.min(self.n);
        self.t[q..].iter().position(|&b| b == b'\n').map_or(self.n, |p| q + p)
    }

    fn find(&self, c: u8, q: usize) -> usize {
        let q = q.min(self.n);
        self.t[q..].iter().position(|&b| b == c).map_or(self.n, |p| q + p)
    }

    /// the end of the run of spaces and tabs from `q`
    fn blanks(&self, mut q: usize) -> usize {
        while matches!(self.at(q), b' ' | b'\t') {
            q += 1;
        }
        q
    }

    /// the end of the run of JS whitespace from `q`
    fn spaces(&self, mut q: usize) -> usize {
        loop {
            let l = space_len(self.t, q);
            if l == 0 {
                return q;
            }
            q += l;
        }
    }

    fn space_run(&self, mut q: usize) -> usize {
        while self.at(q) == b' ' {
            q += 1;
        }
        q
    }

    fn run(&mut self) {
        // leading blanks were trimmed by the preparation
        while self.p < self.n {
            self.step();
        }
        // at the end the current state's rules are tried on the empty text
        let k = match self.state {
            INITIAL => Some(K::Eof),
            MACRO => Some(K::EofInStruct),
            STRING => Some(K::Str),
            ACC_TITLE => Some(K::AccTitleValue),
            ACC_DESCR => Some(K::AccDescrValue),
            ACC_DESCR_MULTI => Some(K::AccDescrBlockValue),
            _ => None,
        };
        if let Some(k) = k {
            self.toks.push(Tok { k, s: self.len as u32, e: self.len as u32 });
        }
    }

    fn step(&mut self) {
        match self.state {
            INITIAL => self.initial(),
            MACRO => self.macro_state(),
            ATTRIBUTE => self.attribute(),
            STRING => self.string(),
            STRING_KV => {
                let e = self.find(b'=', self.p);
                self.begin(K::StrKey, e, STRING_KV_KEY);
            }
            STRING_KV_KEY => self.string_kv_key(),
            STRING_KV_VALUE => self.string_kv_value(),
            ACC_TITLE => {
                let e = self.line_end(self.p);
                self.pop(K::AccTitleValue, e);
            }
            ACC_DESCR => {
                let e = self.line_end(self.p);
                self.pop(K::AccDescrValue, e);
            }
            _ => {
                if self.at(self.p) == b'}' {
                    self.pop(K::AccDescrBlockEnd, self.p + 1);
                } else {
                    let e = self.find(b'}', self.p);
                    self.emit(K::AccDescrBlockValue, self.p, e);
                }
            }
        }
    }

    fn starts_with(&self, w: &str, q: usize) -> bool {
        self.t.get(q..).is_some_and(|r| r.starts_with(w.as_bytes()))
    }

    fn initial(&mut self) {
        let p = self.p;
        let c = self.at(p);
        if c == b'd' && self.direction_token(p) {
            return;
        }
        if (c == b't' || c == b'a') && self.title(p) {
            return;
        }
        if c == b'a' && self.starts_with("acc", p) && self.accessibility(p) {
            return;
        }
        if c == b'%' && self.at(p + 1) == b'%' {
            let e = self.line_end(p + 2);
            self.emit(K::Comment, p, e);
            return;
        }
        let sl = space_len(self.t, p);
        if sl > 0 {
            let b = self.spaces(p);
            // the last line break of the run
            let mut l = b;
            let mut found = None;
            while l > p {
                l -= 1;
                if self.t[l] == b'\n' {
                    found = Some(l);
                    break;
                }
            }
            match found {
                Some(l) => self.emit(K::Newline, p, l + 1),
                None => self.emit(K::Space, p, b),
            }
            return;
        }
        if is_word(c) {
            let mut e = p + 1;
            while e < self.n && e <= p + KEYWORD_MAX && is_word(self.t[e]) {
                e += 1;
            }
            if let Some(k) = keyword(std::str::from_utf8(&self.t[p..e]).unwrap_or("")) {
                if let K::Header(_) = k {
                    self.emit(k, p, e);
                } else {
                    self.begin(k, e, MACRO);
                }
                return;
            }
        }
        match c {
            b'{' => self.emit(K::LBrace, p, p + 1),
            b'}' => self.emit(K::RBrace, p, p + 1),
            _ => self.error_one(),
        }
    }

    /// a one-character error (a whole UTF-8 character), lexing on in the same state
    fn error_one(&mut self) {
        let p = self.p;
        let mut e = p + 1;
        while e < self.n && (self.t[e] & 0xC0) == 0x80 {
            e += 1;
        }
        self.emit(K::Error, p, e);
    }

    /// `direction[ \t]+(TB|BT|RL|LR)\b`
    fn direction_token(&mut self, p: usize) -> bool {
        if !self.starts_with("direction", p) {
            return false;
        }
        let after = p + 9;
        let value = self.blanks(after);
        if value == after || is_word(self.at(value + 2)) {
            return false;
        }
        let k = match self.t.get(value..value + 2) {
            Some(b"TB") => K::DirTb,
            Some(b"BT") => K::DirBt,
            Some(b"RL") => K::DirRl,
            Some(b"LR") => K::DirLr,
            _ => return false,
        };
        self.emit(k, p, value + 2);
        true
    }

    /// the end of `[^\n;]+` from `q`
    fn title_text(&self, q: usize) -> usize {
        let mut j = q;
        while j < self.n && self.t[j] != b'\n' && self.t[j] != b';' {
            j += 1;
        }
        j
    }

    fn title(&mut self, p: usize) -> bool {
        for (word, k) in [("title", K::Title), ("accDescription", K::AccDescription)] {
            let q = p + word.len();
            if k == K::Title && self.at(q) == b'\n' && self.starts_with(word, p) {
                self.emit(k, p, q);
                return true;
            }
            if self.starts_with(word, p) {
                let sl = space_len(self.t, q);
                if sl > 0 {
                    let e = self.title_text(q + sl);
                    if e > q + sl {
                        self.emit(k, p, e);
                        return true;
                    }
                }
            }
        }
        false
    }

    fn accessibility(&mut self, p: usize) -> bool {
        let title = self.starts_with("accTitle", p);
        if !title && !self.starts_with("accDescr", p) {
            return false;
        }
        let b = self.spaces(p + 8);
        let c = self.at(b);
        if c == b':' {
            let e = self.spaces(b + 1);
            self.begin(if title { K::AccTitle } else { K::AccDescr }, e, if title { ACC_TITLE } else { ACC_DESCR });
            return true;
        }
        if c == b'{' && !title {
            let e = self.spaces(b + 1);
            self.begin(K::AccDescrBlockStart, e, ACC_DESCR_MULTI);
            return true;
        }
        false
    }

    fn macro_state(&mut self) {
        let p = self.p;
        match self.at(p) {
            b'(' => {
                let e = self.space_run(p + 1);
                if self.at(e) == b',' {
                    self.begin(K::AttributeEmpty, e + 1, ATTRIBUTE);
                } else {
                    self.begin(K::ArgsOpen, p + 1, ATTRIBUTE);
                }
            }
            b')' => self.close(),
            c => self.error(c),
        }
    }

    /// no rule matches: a one-character error; at a line break a zero-width one that leaves the
    /// macro's states
    fn error(&mut self, c: u8) {
        if c != b'\n' {
            self.error_one();
            return;
        }
        let p = self.p;
        self.emit(K::Error, p, p);
        self.stack.clear();
        self.state = INITIAL;
    }

    fn close(&mut self) {
        self.pop(K::ArgsClose, self.p + 1);
        self.pop_state();
    }

    fn leave_arguments(&mut self) {
        self.stack.clear();
        self.state = INITIAL;
    }

    fn attribute(&mut self) {
        let p = self.p;
        let c = self.at(p);
        if c == b')' {
            self.close();
            return;
        }
        if c == b',' {
            if self.at(p + 1) == b',' {
                self.emit(K::AttributeEmpty, p, p + 2);
            } else {
                self.emit(K::Comma, p, p + 1);
            }
            return;
        }
        let q = self.blanks(p);
        if self.at(q) == b'"' {
            if self.at(q + 1) == b'"' {
                self.emit(K::AttributeEmpty, p, q + 2);
            } else {
                self.begin(K::QuoteOpen, q + 1, STRING);
            }
            return;
        }
        let e = self.space_run(p);
        if self.at(e) == b'$' {
            self.begin(K::KeyStart, e + 1, STRING_KV);
            return;
        }
        if c == b'\n' {
            self.leave_arguments();
            return;
        }
        // `[^,)\n]+`
        let mut j = p + 1;
        while j < self.n && !matches!(self.t[j], b',' | b')' | b'\n') {
            j += 1;
        }
        self.emit(K::Str, p, j);
    }

    /// whether a macro's name and its `(` follow the blanks at `q`
    fn starts_macro(&self, q: usize) -> bool {
        let s = self.blanks(q);
        let mut e = s;
        while e <= s + KEYWORD_MAX && e < self.n && is_word(self.t[e]) {
            e += 1;
        }
        match keyword(std::str::from_utf8(&self.t[s..e]).unwrap_or("")) {
            Some(K::Header(_)) | None => false,
            Some(_) => self.at(e) == b'(',
        }
    }

    /// #681: where the text a quoted value takes ends: at the line break before a line that
    /// starts a statement, else at `end` (the next quote)
    fn string_end(&self, q: usize, end: usize) -> usize {
        let mut l = self.find(b'\n', q);
        while l < end {
            if self.starts_macro(l + 1) {
                return l;
            }
            l = self.find(b'\n', l + 1);
        }
        end
    }

    fn string(&mut self) {
        let p = self.p;
        if self.at(p) == b'"' {
            self.pop(K::QuoteClose, p + 1);
            return;
        }
        let end = self.string_end(p, self.find(b'"', p));
        if end > p {
            self.emit(K::Str, p, end);
        }
        if self.at(end) == b'\n' {
            self.leave_arguments();
        }
    }

    fn string_kv_key(&mut self) {
        let p = self.p;
        let c = self.at(p);
        let e = if c == b'=' { self.space_run(p + 1) } else { p };
        if c == b'=' && self.at(e) == b'"' {
            self.emit(K::KeyEquals, p, e + 1);
            self.state = STRING_KV_VALUE;
            return;
        }
        self.error(c);
    }

    fn string_kv_value(&mut self) {
        let p = self.p;
        if self.at(p) == b'"' {
            self.pop(K::ValueClose, p + 1);
            self.pop_state();
        } else {
            let end = self.string_end(p, self.find(b'"', p));
            if end > p {
                self.emit(K::StrValue, p, end);
            }
            if self.at(end) == b'\n' {
                self.leave_arguments();
            }
        }
    }
}
