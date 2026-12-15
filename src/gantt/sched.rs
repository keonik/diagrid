//! The gantt schedule: v12's `ganttDb.js` `getTasks()` as a pure function of the raw tasks, the
//! settings and `now` (a port of `diagram-gantt`'s `schedule.ts`). Forward references (`after` /
//! `until` naming tasks defined later) are resolved in dependency-driven waves until fixed point:
//! `after` waits for every referenced task's end and takes the latest, `until` waits for every
//! referenced task's start and takes the earliest (the last definition of an id wins). Unknown
//! ids fall back to midnight of `now`, excluded days push an end out one day each (at most
//! 10,000), and an end written as `YYYY-MM-DD` is never pushed, whatever the format.

use std::collections::{HashMap, HashSet};

use super::dates::{self, Ms, Unit, add, add_days, civil, format, parse_duration, parse_strict, read_end_date, read_start_date, start_of_day};
use super::model::{Document, Task};

/// v12 `fixTaskDates`: an end pushed past this many days fails
const MAX_PUSHED_DAYS: i64 = 10_000;
const MANUAL_END_FORMAT: &str = "YYYY-MM-DD";
const NAMES: [&str; 7] = ["sunday", "monday", "tuesday", "wednesday", "thursday", "friday", "saturday"];

/// Steps a layout may take where its work is not bounded by the text: one calendar day walked
/// for excluded days, counted against Mermaid's `maxLayoutWork` limit (a day is checked against
/// the chart's `dateFormat` too, so it counts once per 10 characters of a longer format).
pub const MAX_STEPS: u64 = 1_500_000;

pub struct Steps {
    pub taken: u64,
    pub max: u64,
}

impl Steps {
    pub fn new() -> Steps {
        Steps { taken: 0, max: MAX_STEPS }
    }

    pub fn take(&mut self, n: u64) -> Result<(), String> {
        self.taken += n;
        if self.taken > self.max {
            return Err(format!(
                "The gantt chart's schedule needs more than {} steps (it had taken {} when it stopped): every day a task spans is walked for its excluded days, on each pass. Shorten the long tasks or drop the excludes.",
                self.max, self.taken
            ));
        }
        Ok(())
    }
}

pub fn day_cost(date_format: &str) -> u64 {
    (date_format.trim().chars().count() as u64).div_ceil(10).max(1)
}

#[derive(Clone, Debug)]
pub struct Scheduled {
    pub start: Option<Ms>,
    pub end: Option<Ms>,
    /// where the bar ends when excluded days pushed the end out (v12 `renderEndTime`)
    pub render_end: Option<Ms>,
    /// v12's row: source order among the tasks that are not `vert`; -1 for `vert`
    pub order: i64,
}

#[derive(Default)]
pub struct Schedule {
    pub tasks: Vec<Scheduled>,
    /// `after`/`until` ids that name no task, first-seen order
    pub unknown_ids: Vec<String>,
    /// end fields that are neither a date nor a duration
    pub bad_durations: Vec<String>,
    pub unresolved_ids: Vec<String>,
}

#[derive(Clone, Default)]
struct State {
    start: Option<Ms>,
    end: Option<Ms>,
    render_end: Option<Ms>,
    processed: bool,
}

/// `^after\s+([\d\w- ]+)` / `^until\s+…`: the id list
fn reference<'a>(s: &'a str, word: &str) -> Option<&'a str> {
    let rest = s.strip_prefix(word)?;
    let after = rest.trim_start_matches(crate::shared::yaml::is_js_space);
    if after.len() == rest.len() {
        return None;
    }
    let end = after.bytes().position(|b| !(b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b' ')).unwrap_or(after.len());
    if end > 0 {
        return Some(&after[..end]);
    }
    // the regex backtracks: `\s+` gives its last blank back to the id list
    let blanks = &rest[..rest.len() - after.len()];
    (blanks.len() >= 2 && blanks.ends_with(' ')).then(|| &blanks[blanks.len() - 1..])
}

fn is_tag(t: &Task, tag: &str) -> bool {
    t.tags.iter().any(|x| x == tag)
}

pub fn is_vert(t: &Task) -> bool {
    is_tag(t, "vert")
}

struct Scheduler<'a> {
    doc: &'a Document,
    state: Vec<State>,
    by_id: HashMap<&'a str, usize>,
    now: Ms,
    today: Ms,
    format: &'a str,
    includes: HashSet<&'a str>,
    excludes: HashSet<&'a str>,
    /// whether `excludes` or `includes` name anything but `weekends` and weekdays
    date_rules: bool,
    weekend_start: i64,
    unknown: Vec<String>,
    unknown_seen: HashSet<String>,
    bad: Vec<String>,
    bad_seen: HashSet<String>,
    wait_start: HashMap<usize, Vec<usize>>,
    wait_end: HashMap<usize, Vec<usize>>,
    remaining: HashMap<usize, usize>,
    next_wave: Vec<usize>,
    cost: u64,
    steps: &'a mut Steps,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    After,
    Until,
}

pub fn schedule(doc: &Document, now: Ms, steps: &mut Steps) -> Result<Schedule, String> {
    let mut by_id = HashMap::new();
    for (i, t) in doc.tasks.iter().enumerate() {
        by_id.insert(t.id.as_str(), i);
    }
    by_id.remove("__proto__");
    let format = doc.date_format.trim_matches(crate::shared::yaml::is_js_space);
    let includes: HashSet<&str> = doc.includes.iter().map(String::as_str).collect();
    let excludes: HashSet<&str> = doc.excludes.iter().map(String::as_str).collect();
    let date_rules = !includes.is_empty() || excludes.iter().any(|e| *e != "weekends" && !NAMES.contains(e));
    let mut s = Scheduler {
        doc,
        state: vec![State::default(); doc.tasks.len()],
        by_id,
        now,
        today: start_of_day(now),
        format,
        includes,
        excludes,
        date_rules,
        weekend_start: if doc.weekend == "friday" { 5 } else { 6 },
        unknown: Vec::new(),
        unknown_seen: HashSet::new(),
        bad: Vec::new(),
        bad_seen: HashSet::new(),
        wait_start: HashMap::new(),
        wait_end: HashMap::new(),
        remaining: HashMap::new(),
        next_wave: Vec::new(),
        cost: day_cost(&doc.date_format),
        steps,
    };
    s.run()
}

impl<'a> Scheduler<'a> {
    fn run(&mut self) -> Result<Schedule, String> {
        let doc = self.doc;
        for i in 0..doc.tasks.len() {
            self.compile(i)?;
        }
        while !self.next_wave.is_empty() {
            let mut wave = std::mem::take(&mut self.next_wave);
            if wave.len() > 1 {
                wave.sort_unstable();
            }
            for i in wave {
                self.compile(i)?;
            }
        }
        let mut order = 0;
        let mut unresolved: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        let tasks = doc
            .tasks
            .iter()
            .enumerate()
            .map(|(i, t)| {
                let s = &self.state[i];
                if !s.processed && seen.insert(t.id.clone()) {
                    unresolved.push(t.id.clone());
                }
                let o = if is_vert(t) {
                    -1
                } else {
                    order += 1;
                    order - 1
                };
                Scheduled { start: s.start, end: s.end, render_end: s.render_end, order: o }
            })
            .collect();
        Ok(Schedule { tasks, unknown_ids: std::mem::take(&mut self.unknown), bad_durations: std::mem::take(&mut self.bad), unresolved_ids: unresolved })
    }

    fn defer(&mut self, waiter: usize, deps: &[usize], end_table: bool) {
        let mut seen = HashSet::new();
        for &dep in deps {
            if !seen.insert(dep) {
                continue;
            }
            let table = if end_table { &mut self.wait_end } else { &mut self.wait_start };
            table.entry(dep).or_default().push(waiter);
        }
        self.remaining.insert(waiter, seen.len());
    }

    fn wake(&mut self, target: usize, end_table: bool) {
        let table = if end_table { &mut self.wait_end } else { &mut self.wait_start };
        let Some(waiters) = table.remove(&target) else { return };
        for w in waiters {
            let left = self.remaining.get(&w).copied().unwrap_or(0) as i64 - 1;
            if left <= 0 {
                self.remaining.remove(&w);
                self.next_wave.push(w);
            } else {
                self.remaining.insert(w, left as usize);
            }
        }
    }

    /// v12 `compileTask`: resolves `start` and `end` once their dependencies are ready
    fn compile(&mut self, i: usize) -> Result<(), String> {
        let doc = self.doc;
        let task = &doc.tasks[i];
        if self.state[i].processed {
            return Ok(());
        }
        if task.fields.len() > 3 {
            return Err(format!(
                "Task \"{}\" has too many fields: a task takes tags, then an id, a start, and an end or a duration.",
                task.text.trim_matches(crate::shared::yaml::is_js_space)
            ));
        }
        if self.state[i].start.is_none() {
            let Some(start) = self.resolve_start(i, task)? else { return Ok(()) };
            self.state[i].start = Some(start);
            self.wake(i, false);
        }
        let start = self.state[i].start.unwrap();
        let Some(end) = self.end_date(i, start, &task.end)? else { return Ok(()) };
        let s = &mut self.state[i];
        s.end = Some(end);
        s.processed = true;
        let manual = parse_strict(&task.end, MANUAL_END_FORMAT, self.now).is_some();
        if !doc.excludes.is_empty() && !manual {
            self.push_end(i)?;
        }
        self.wake(i, true);
        Ok(())
    }

    fn resolve_start(&mut self, i: usize, task: &Task) -> Result<Option<Ms>, String> {
        if let Some(s) = &task.start {
            return self.start_date(i, s);
        }
        let prev = task.prev_id.as_deref().and_then(|p| self.by_id.get(p).copied());
        let Some(prev) = prev else {
            return Err(format!("Task \"{}\" has no start: the first task needs a start date or \"after <id>\".", task.text.trim_matches(crate::shared::yaml::is_js_space)));
        };
        let end = self.state[prev].end;
        if end.is_none() {
            self.defer(i, &[prev], true);
        }
        Ok(end)
    }

    fn referenced(&mut self, list: &str) -> Vec<usize> {
        let mut out = Vec::new();
        for id in list.split(' ') {
            if id.is_empty() {
                continue;
            }
            match self.by_id.get(id) {
                Some(&at) => out.push(at),
                None => {
                    if self.unknown_seen.insert(id.to_string()) {
                        self.unknown.push(id.to_string());
                    }
                }
            }
        }
        out
    }

    /// an `after` (latest end) or `until` (earliest start) reference list
    fn resolve_ref(&mut self, i: usize, list: &str, kind: Kind) -> Option<Ms> {
        let refs = self.referenced(list);
        if refs.is_empty() {
            return Some(self.today);
        }
        let mut best: Option<Ms> = None;
        let mut pending = Vec::new();
        for at in refs {
            let v = if kind == Kind::After { self.state[at].end } else { self.state[at].start };
            match v {
                None => pending.push(at),
                Some(v) => best = Some(best.map_or(v, |b| if kind == Kind::After { b.max(v) } else { b.min(v) })),
            }
        }
        if !pending.is_empty() {
            self.defer(i, &pending, kind == Kind::After);
            return None;
        }
        best
    }

    fn start_date(&mut self, i: usize, raw: &str) -> Result<Option<Ms>, String> {
        let s = raw.trim_matches(crate::shared::yaml::is_js_space);
        if let Some(list) = reference(s, "after") {
            return Ok(self.resolve_ref(i, list, Kind::After));
        }
        match read_start_date(s, self.format, self.now) {
            Some(d) => Ok(Some(d)),
            None => Err(format!("Invalid date:{s} (it is not a date in the \"{}\" format, nor one JavaScript can read).", self.format)),
        }
    }

    fn end_date(&mut self, i: usize, start: Ms, raw: &str) -> Result<Option<Ms>, String> {
        let s = raw.trim_matches(crate::shared::yaml::is_js_space);
        if let Some(list) = reference(s, "until") {
            return Ok(self.resolve_ref(i, list, Kind::Until));
        }
        if let Some(d) = read_end_date(s, self.format, self.now) {
            return Ok(Some(if self.doc.inclusive_end_dates { add(d, 1.0, Unit::D).unwrap_or(d) } else { d }));
        }
        match parse_duration(s) {
            None => {
                if self.bad_seen.insert(s.to_string()) {
                    self.bad.push(s.to_string());
                }
                Ok(Some(start))
            }
            Some((v, unit)) => Ok(Some(add(start, v, unit).unwrap_or(start))),
        }
    }

    /// v12 `checkTaskDates` and `fixTaskDates`: each excluded day pushes the end one day
    fn push_end(&mut self, i: usize) -> Result<(), String> {
        let (start, end0) = (self.state[i].start.unwrap(), self.state[i].end.unwrap());
        let mut day = add_days(start, 1).unwrap_or(start + dates::DAY);
        let mut end = end0;
        let limit = add_days(end, MAX_PUSHED_DAYS).unwrap_or(i64::MAX);
        let mut invalid = false;
        let mut render_end: Option<Ms> = None;
        while day <= end {
            self.steps.take(self.cost)?;
            if !invalid {
                render_end = Some(end);
            }
            invalid = self.excluded(day);
            if invalid {
                end = add_days(end, 1).unwrap_or(i64::MAX);
                if end > limit {
                    return Err(format!(
                        "Failed to find a valid date that was not excluded by `excludes` after 10,000 iterations (task \"{}\").",
                        self.doc.tasks[i].text.trim_matches(crate::shared::yaml::is_js_space)
                    ));
                }
            }
            day = add_days(day, 1).unwrap_or(i64::MAX);
        }
        let s = &mut self.state[i];
        s.end = Some(end);
        s.render_end = render_end;
        Ok(())
    }

    fn excluded(&self, day: Ms) -> bool {
        is_excluded(day, self.format, &self.includes, &self.excludes, self.weekend_start, self.date_rules)
    }
}

/// v12 `isInvalidDate`: a day an include names is never excluded; otherwise `weekends`, a weekday
/// name, or the day as `YYYY-MM-DD` or in `dateFormat` excludes it. `date_rules` says whether any
/// rule names a date (else the day is not formatted).
pub fn is_excluded(date: Ms, date_format: &str, includes: &HashSet<&str>, excludes: &HashSet<&str>, weekend_start: i64, date_rules: bool) -> bool {
    let c = civil(date);
    if date_rules {
        let formatted = format(date, date_format);
        let date_only = format(date, MANUAL_END_FORMAT).unwrap_or_default();
        if formatted.as_deref().is_some_and(|f| includes.contains(f)) || includes.contains(date_only.as_str()) {
            return false;
        }
        let iso = if c.weekday == 0 { 7 } else { c.weekday };
        if excludes.contains("weekends") && (iso == weekend_start || iso == weekend_start + 1) {
            return true;
        }
        if excludes.contains(NAMES[c.weekday as usize]) {
            return true;
        }
        return formatted.as_deref().is_some_and(|f| excludes.contains(f)) || excludes.contains(date_only.as_str());
    }
    let iso = if c.weekday == 0 { 7 } else { c.weekday };
    if excludes.contains("weekends") && (iso == weekend_start || iso == weekend_start + 1) {
        return true;
    }
    excludes.contains(NAMES[c.weekday as usize])
}
