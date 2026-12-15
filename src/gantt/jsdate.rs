//! `new Date(string)` as V8 reads it: the ES5 ISO 8601 form first, then V8's legacy parser (the
//! date, time and time zone composers of `dateparser-inl.h`). Mermaid falls back to it when a task
//! date does not match `dateFormat`. Local time is UTC here (see `dates.rs`).

use super::dates::{self, Ms};

const NONE: i64 = i64::MIN;

/// V8's date scanner takes blanks but not line terminators for white space
fn is_ws(c: char) -> bool {
    super::yaml::is_js_space(c) && !matches!(c, '\n' | '\r' | '\u{2028}' | '\u{2029}')
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Tok {
    End,
    Invalid,
    Number { value: i64, len: usize },
    Symbol(char),
    /// a word: its type (see `KeywordType`), value and length
    Keyword { ty: Kw, value: i64, len: usize },
    White,
    Unknown,
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kw {
    Invalid,
    Month,
    AmPm,
    TimeZone,
    TimeSeparator,
}

const KEYWORDS: [(&str, Kw, i64); 27] = [
    ("jan", Kw::Month, 1), ("feb", Kw::Month, 2), ("mar", Kw::Month, 3), ("apr", Kw::Month, 4), ("may", Kw::Month, 5), ("jun", Kw::Month, 6),
    ("jul", Kw::Month, 7), ("aug", Kw::Month, 8), ("sep", Kw::Month, 9), ("oct", Kw::Month, 10), ("nov", Kw::Month, 11), ("dec", Kw::Month, 12),
    ("am", Kw::AmPm, 0), ("pm", Kw::AmPm, 12),
    ("ut", Kw::TimeZone, 0), ("utc", Kw::TimeZone, 0), ("z", Kw::TimeZone, 0), ("gmt", Kw::TimeZone, 0),
    ("cdt", Kw::TimeZone, -5), ("cst", Kw::TimeZone, -6), ("edt", Kw::TimeZone, -4), ("est", Kw::TimeZone, -5),
    ("mdt", Kw::TimeZone, -6), ("mst", Kw::TimeZone, -7), ("pdt", Kw::TimeZone, -7), ("pst", Kw::TimeZone, -8),
    ("t", Kw::TimeSeparator, 0),
];

struct Scanner<'a> {
    s: &'a [char],
    i: usize,
    peeked: Option<Tok>,
}

impl Scanner<'_> {
    fn scan(&mut self) -> Tok {
        let s = self.s;
        let Some(&c) = s.get(self.i) else { return Tok::End };
        if c.is_ascii_digit() {
            let start = self.i;
            let mut n: i64 = 0;
            let mut digits = 0;
            while self.i < s.len() && s[self.i].is_ascii_digit() {
                if digits < 9 {
                    n = n * 10 + s[self.i] as i64 - '0' as i64;
                }
                digits += 1;
                self.i += 1;
            }
            return Tok::Number { value: n, len: self.i - start };
        }
        if matches!(c, ':' | '-' | '+' | '.' | ')') {
            self.i += 1;
            return Tok::Symbol(c);
        }
        if c >= 'A' && !is_ws(c) {
            // a word: every character at or above 'A' that is not a blank
            let mut pre = [0u8; 3];
            let mut len = 0;
            while self.i < s.len() && s[self.i] >= 'A' && !is_ws(s[self.i]) {
                if len < 3 {
                    pre[len] = if s[self.i].is_ascii() { (s[self.i] as u8).to_ascii_lowercase() } else { 0xff };
                }
                len += 1;
                self.i += 1;
            }
            for (name, ty, value) in KEYWORDS {
                let nb = name.as_bytes();
                let prefix_ok = (0..3).all(|j| nb.get(j).copied().unwrap_or(0) == pre[j]);
                // a word longer than three letters needs a month name
                if prefix_ok && (len <= 3 || ty == Kw::Month) {
                    return Tok::Keyword { ty, value, len };
                }
            }
            return Tok::Keyword { ty: Kw::Invalid, value: 0, len };
        }
        if is_ws(c) {
            while self.i < s.len() && is_ws(s[self.i]) {
                self.i += 1;
            }
            return Tok::White;
        }
        if c == '(' {
            // balanced parentheses are one unknown token
            let mut depth = 0;
            while self.i < s.len() {
                match s[self.i] {
                    '(' => depth += 1,
                    ')' => depth -= 1,
                    _ => {}
                }
                self.i += 1;
                if depth == 0 {
                    break;
                }
            }
            return Tok::Unknown;
        }
        self.i += 1;
        Tok::Unknown
    }

    fn next(&mut self) -> Tok {
        match self.peeked.take() {
            Some(t) => t,
            None => self.scan(),
        }
    }

    fn peek(&mut self) -> Tok {
        if let Some(t) = self.peeked {
            return t;
        }
        let t = self.scan();
        self.peeked = Some(t);
        t
    }

    fn skip_symbol(&mut self, c: char) -> bool {
        if self.peek() == Tok::Symbol(c) {
            self.peeked = None;
            true
        } else {
            false
        }
    }
}

fn is_month(n: i64) -> bool {
    (1..=12).contains(&n)
}
fn is_day(n: i64) -> bool {
    (1..=31).contains(&n)
}
fn is_hour(n: i64) -> bool {
    (0..=23).contains(&n)
}
fn is_minute(n: i64) -> bool {
    (0..=59).contains(&n)
}
fn is_second(n: i64) -> bool {
    (0..=59).contains(&n)
}
fn is_ms(n: i64) -> bool {
    (0..=999).contains(&n)
}

#[derive(Default)]
struct Day {
    comp: [i64; 3],
    index: usize,
    named_month: Option<i64>,
    iso: bool,
}

impl Day {
    fn add(&mut self, n: i64) -> bool {
        if self.index < 3 {
            self.comp[self.index] = n;
            self.index += 1;
            true
        } else {
            false
        }
    }

    fn write(&mut self) -> Option<(i64, i64, i64)> {
        if self.index < 1 {
            return None;
        }
        // day and month default to 1
        while self.index < 3 {
            self.comp[self.index] = 1;
            self.index += 1;
        }
        let (mut year, month, day);
        year = 0;
        match self.named_month {
            None => {
                if self.iso || !is_day(self.comp[0]) {
                    year = self.comp[0];
                    month = self.comp[1];
                    day = self.comp[2];
                } else {
                    month = self.comp[0];
                    day = self.comp[1];
                    year = self.comp[2];
                }
            }
            Some(m) => {
                month = m;
                if !is_day(self.comp[0]) {
                    year = self.comp[0];
                    day = self.comp[1];
                } else {
                    day = self.comp[0];
                    year = self.comp[1];
                }
            }
        }
        if !self.iso {
            if (0..=49).contains(&year) {
                year += 2000;
            } else if (50..=99).contains(&year) {
                year += 1900;
            }
        }
        (is_month(month) && is_day(day)).then_some((year, month - 1, day))
    }
}

struct Time {
    comp: [i64; 4],
    index: usize,
    hour_offset: i64,
}

impl Time {
    fn is_empty(&self) -> bool {
        self.index == 0
    }
    fn add(&mut self, n: i64) -> bool {
        if self.index < 4 {
            self.comp[self.index] = n;
            self.index += 1;
            true
        } else {
            false
        }
    }
    fn add_final(&mut self, n: i64) -> bool {
        if !self.add(n) {
            return false;
        }
        while self.index < 4 {
            self.comp[self.index] = 0;
            self.index += 1;
        }
        true
    }
    fn expecting(&self, n: i64) -> bool {
        (self.index == 1 && is_minute(n)) || (self.index == 2 && is_second(n)) || (self.index == 3 && is_ms(n))
    }
    fn write(&mut self) -> Option<(i64, i64, i64, i64)> {
        while self.index < 4 {
            self.comp[self.index] = 0;
            self.index += 1;
        }
        let [mut hour, minute, second, ms] = self.comp;
        if self.hour_offset != NONE {
            if !(0..=12).contains(&hour) {
                return None;
            }
            hour %= 12;
            hour += self.hour_offset;
        }
        if !(is_hour(hour) && is_minute(minute) && is_second(second) && is_ms(ms)) && !(hour == 24 && minute == 0 && second == 0 && ms == 0) {
            return None;
        }
        Some((hour, minute, second, ms))
    }
}

struct Zone {
    sign: i64,
    hour: i64,
    minute: i64,
}

impl Zone {
    fn is_empty(&self) -> bool {
        self.hour == NONE
    }
    fn set(&mut self, hours: i64) {
        self.sign = if hours < 0 { -1 } else { 1 };
        self.hour = hours.abs();
        self.minute = 0;
    }
    fn is_utc(&self) -> bool {
        self.hour == 0 && self.minute == 0
    }
    fn expecting(&self, n: i64) -> bool {
        self.hour != NONE && self.minute == NONE && is_minute(n)
    }
    /// the offset in seconds, none for local time
    fn write(&mut self) -> Option<Option<i64>> {
        if self.sign != NONE {
            if self.hour == NONE {
                self.hour = 0;
            }
            if self.minute == NONE {
                self.minute = 0;
            }
            return Some(Some(self.sign * (self.hour * 3600 + self.minute * 60)));
        }
        Some(None)
    }
}

fn read_milliseconds(value: i64, len: usize) -> i64 {
    match len {
        1 => value * 100,
        2 => value * 10,
        3 => value,
        _ => {
            let mut len = len.min(9);
            let mut factor = 1;
            while len > 3 {
                factor *= 10;
                len -= 1;
            }
            value / factor
        }
    }
}

fn fixed(t: Tok, n: usize) -> Option<i64> {
    match t {
        Tok::Number { value, len } if len == n => Some(value),
        _ => None,
    }
}

/// the ES5 date-time string; the first token it leaves for the legacy parser, or invalid
fn es5(sc: &mut Scanner, day: &mut Day, time: &mut Time, tz: &mut Zone) -> Tok {
    match sc.peek() {
        Tok::Symbol(c) if c == '+' || c == '-' => {
            let sign_token = sc.next();
            let Some(year) = fixed(sc.peek(), 6) else { return sign_token };
            let sign = if c == '+' { 1 } else { -1 };
            sc.next();
            if sign < 0 && year == 0 {
                return sign_token;
            }
            day.add(sign * year);
        }
        t if fixed(t, 4).is_some() => {
            sc.next();
            day.add(fixed(t, 4).unwrap());
        }
        _ => return sc.next(),
    }
    if sc.skip_symbol('-') {
        match fixed(sc.peek(), 2) {
            Some(m) if is_month(m) => {
                sc.next();
                day.add(m);
            }
            _ => return sc.next(),
        }
        if sc.skip_symbol('-') {
            match fixed(sc.peek(), 2) {
                Some(d) if is_day(d) => {
                    sc.next();
                    day.add(d);
                }
                _ => return sc.next(),
            }
        }
    }
    // optional time
    if !matches!(sc.peek(), Tok::Keyword { ty: Kw::TimeSeparator, .. }) {
        if sc.peek() != Tok::End {
            return sc.next();
        }
    } else {
        sc.next();
        let hour = match fixed(sc.peek(), 2) {
            Some(h) if (0..=24).contains(&h) => h,
            _ => return Tok::Invalid,
        };
        let hour_is_24 = hour == 24;
        sc.next();
        time.add(hour);
        if !sc.skip_symbol(':') {
            return Tok::Invalid;
        }
        match fixed(sc.peek(), 2) {
            Some(m) if is_minute(m) && !(hour_is_24 && m > 0) => {
                sc.next();
                time.add(m);
            }
            _ => return Tok::Invalid,
        }
        if sc.skip_symbol(':') {
            match fixed(sc.peek(), 2) {
                Some(v) if is_second(v) && !(hour_is_24 && v > 0) => {
                    sc.next();
                    time.add(v);
                }
                _ => return Tok::Invalid,
            }
            if sc.skip_symbol('.') {
                match sc.peek() {
                    Tok::Number { value, len } if !(hour_is_24 && value > 0) => {
                        sc.next();
                        time.add(read_milliseconds(value, len));
                    }
                    _ => return Tok::Invalid,
                }
            }
        }
        // optional time zone: `Z` or ±hh:mm
        match sc.peek() {
            Tok::Keyword { ty: Kw::TimeZone, len: 1, .. } => {
                sc.next();
                tz.set(0);
            }
            Tok::Symbol(c) if c == '+' || c == '-' => {
                sc.next();
                tz.sign = if c == '+' { 1 } else { -1 };
                if let Some(hm) = fixed(sc.peek(), 4) {
                    sc.next();
                    let (h, m) = (hm / 100, hm % 100);
                    if !is_hour(h) || !is_minute(m) {
                        return Tok::Invalid;
                    }
                    tz.hour = h;
                    tz.minute = m;
                } else {
                    match fixed(sc.peek(), 2) {
                        Some(h) if is_hour(h) => {
                            sc.next();
                            tz.hour = h;
                        }
                        _ => return Tok::Invalid,
                    }
                    if !sc.skip_symbol(':') {
                        return Tok::Invalid;
                    }
                    match fixed(sc.peek(), 2) {
                        Some(m) if is_minute(m) => {
                            sc.next();
                            tz.minute = m;
                        }
                        _ => return Tok::Invalid,
                    }
                }
            }
            _ => {}
        }
        if sc.peek() != Tok::End {
            return Tok::Invalid;
        }
    }
    // date-only forms are UTC, date-time forms local
    if tz.is_empty() && time.is_empty() {
        tz.set(0);
    }
    day.iso = true;
    Tok::End
}

/// `Date.parse(text)`: the time, or none for NaN
pub fn parse(text: &str) -> Option<Ms> {
    let chars: Vec<char> = text.chars().collect();
    let mut sc = Scanner { s: &chars, i: 0, peeked: None };
    let mut day = Day::default();
    let mut time = Time { comp: [0; 4], index: 0, hour_offset: NONE };
    let mut tz = Zone { sign: NONE, hour: NONE, minute: NONE };
    let first = es5(&mut sc, &mut day, &mut time, &mut tz);
    if first == Tok::Invalid {
        return None;
    }
    let mut has_read_number = day.index > 0;
    let mut token = first;
    while token != Tok::End {
        match token {
            Tok::Number { value: n, len: _ } => {
                has_read_number = true;
                if sc.skip_symbol(':') {
                    if sc.skip_symbol(':') {
                        // n + "::"
                        if !time.is_empty() {
                            return None;
                        }
                        time.add(n);
                        time.add(0);
                    } else {
                        // n + ":"
                        if !time.add(n) {
                            return None;
                        }
                        if sc.peek() == Tok::Symbol('.') {
                            sc.next();
                        }
                    }
                } else if sc.skip_symbol('.') && time.expecting(n) {
                    time.add(n);
                    match sc.peek() {
                        Tok::Number { value, len } => {
                            sc.next();
                            let ms = read_milliseconds(value, len);
                            time.add_final(ms);
                        }
                        _ => return None,
                    }
                } else if tz.expecting(n) {
                    tz.minute = n;
                } else if time.expecting(n) {
                    time.add_final(n);
                    // require the end, a blank, `Z`, `+` or `-` right after the time
                    match sc.peek() {
                        Tok::End | Tok::White | Tok::Symbol('+') | Tok::Symbol('-') => {}
                        Tok::Keyword { ty: Kw::TimeZone, len: 1, .. } => {}
                        _ => return None,
                    }
                } else {
                    if !day.add(n) {
                        return None;
                    }
                    sc.skip_symbol('-');
                }
            }
            Tok::Keyword { ty, value, .. } => {
                if ty == Kw::AmPm && !time.is_empty() {
                    time.hour_offset = value;
                } else if ty == Kw::Month {
                    day.named_month = Some(value);
                    sc.skip_symbol('-');
                } else if ty == Kw::TimeZone && has_read_number {
                    tz.set(value);
                } else {
                    // garbage words are illegal once a number has been read
                    if has_read_number {
                        return None;
                    }
                    // the first number has to be separated from garbage words
                    if matches!(sc.peek(), Tok::Number { .. }) {
                        return None;
                    }
                }
            }
            Tok::Symbol(c) if (c == '+' || c == '-') && (tz.is_utc() || !time.is_empty()) => {
                tz.sign = if c == '+' { 1 } else { -1 };
                let (mut n, mut length) = (0, 0);
                if let Tok::Number { value, len } = sc.peek() {
                    sc.next();
                    n = value;
                    length = len;
                }
                has_read_number = true;
                if sc.peek() == Tok::Symbol(':') {
                    tz.hour = n;
                    tz.minute = NONE;
                } else if length == 1 || length == 2 {
                    tz.hour = n;
                    tz.minute = 0;
                } else if length == 3 || length == 4 {
                    tz.hour = n / 100;
                    tz.minute = n % 100;
                } else {
                    return None;
                }
            }
            Tok::Symbol(c) if (c == '+' || c == '-' || c == ')') && has_read_number => return None,
            _ => {}
        }
        token = sc.next();
    }
    let (year, month, d) = day.write()?;
    let (h, mi, s, ms) = time.write()?;
    let offset = tz.write()?;
    let t = dates::make_with(year as f64, month as f64, d as f64, h as f64, mi as f64, s as f64, ms as f64, false)?;
    // local time is UTC here
    match offset {
        Some(off) => dates::from_f64(t as f64 - off as f64 * 1000.0),
        None => dates::from_f64(t as f64),
    }
}
