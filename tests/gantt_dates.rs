//! The date and time code of the gantt chart against the real libraries Mermaid uses (dayjs,
//! d3-time-format, d3-time, d3-scale and V8's `Date` parser), on random inputs:
//! `tests/corpus/gantt-dates.json`, made by `scripts/mermaid_oracle_gantt_dates.mjs` (in UTC).
//! `DIAGRID_DATES` points the same comparison at another dump (a different seed).

use diagrid::gantt::time;
use serde_json::Value;

fn load() -> Vec<Value> {
    let path = std::env::var("DIAGRID_DATES").unwrap_or_else(|_| concat!(env!("CARGO_MANIFEST_DIR"), "/tests/corpus/gantt-dates.json").to_string());
    serde_json::from_str(&std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))).expect("corpus parses")
}

fn ms(v: &Value) -> Option<i64> {
    v.as_f64().map(|f| f as i64)
}

#[test]
fn matches_the_real_libraries() {
    let mut fails: Vec<String> = Vec::new();
    let mut counts = std::collections::BTreeMap::new();
    for r in load() {
        let op = r[0].as_str().unwrap();
        *counts.entry(op.to_string()).or_insert(0) += 1;
        match op {
            "parse" => {
                let (input, fmt, now) = (r[1].as_str().unwrap(), r[2].as_str().unwrap(), ms(&r[3]).unwrap());
                let got = time::parse_strict(input, fmt, now);
                if got != ms(&r[4]) {
                    fails.push(format!("parse({input:?}, {fmt:?}): ours {got:?}, dayjs {}", r[4]));
                }
            }
            "format" => {
                let (t, fmt) = (ms(&r[1]).unwrap(), r[2].as_str().unwrap());
                let got = time::format(t, fmt);
                if got.as_deref() != r[3].as_str() {
                    fails.push(format!("format({t}, {fmt:?}): ours {got:?}, dayjs {}", r[3]));
                }
            }
            "d3" => {
                let (spec, t) = (r[1].as_str().unwrap(), ms(&r[2]).unwrap());
                let got = time::time_format(spec, t);
                if Some(got.as_str()) != r[3].as_str() {
                    fails.push(format!("timeFormat({spec:?}, {t}): ours {got:?}, d3 {}", r[3]));
                }
            }
            "jsdate" => {
                let text = r[1].as_str().unwrap();
                let got = time::js_date_parse(text);
                if got != ms(&r[2]) {
                    fails.push(format!("new Date({text:?}): ours {got:?}, V8 {}", r[2]));
                }
            }
            "auto" => {
                let (a, b) = (ms(&r[1]).unwrap(), ms(&r[2]).unwrap());
                let want: Vec<i64> = r[3].as_array().unwrap().iter().map(|x| ms(x).unwrap()).collect();
                let mut got = if a > b { time::auto_ticks(b, a, 10) } else { time::auto_ticks(a, b, 10) };
                if a > b {
                    got.reverse();
                }
                if got != want {
                    fails.push(format!("ticks({a}, {b}): ours {} ticks {:?}, d3 {} ticks {:?}", got.len(), got.iter().take(3).collect::<Vec<_>>(), want.len(), want.iter().take(3).collect::<Vec<_>>()));
                }
            }
            _ => {
                let unit = time::TickUnit::parse(r[1].as_str().unwrap()).unwrap();
                let (step, weekday) = (r[2].as_i64().unwrap(), r[3].as_str().unwrap());
                let (a, b) = (ms(&r[4]).unwrap(), ms(&r[5]).unwrap());
                let Some(want) = r[6].as_array() else { continue };
                let want: Vec<i64> = want.iter().map(|x| ms(x).unwrap()).collect();
                let got = time::interval_ticks(step, unit, weekday, a, b, 10_000);
                if got.as_deref() != Some(&want[..]) {
                    fails.push(format!("every({unit:?}, {step}, {weekday}, {a}, {b}): ours {:?}, d3 {} ticks {:?}", got.as_ref().map(|g| (g.len(), g.iter().take(3).copied().collect::<Vec<_>>())), want.len(), want.iter().take(3).collect::<Vec<_>>()));
                }
            }
        }
    }
    eprintln!("{counts:?}: {} differences", fails.len());
    if !fails.is_empty() {
        let shown = std::env::var("DIAGRID_SHOW").ok().and_then(|v| v.parse().ok()).unwrap_or(30);
        panic!("{} differences:\n{}", fails.len(), fails.iter().take(shown).cloned().collect::<Vec<_>>().join("\n"));
    }
}
