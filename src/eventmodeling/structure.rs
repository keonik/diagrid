//! Lanes, boxes and relations of an event model, without geometry: what Mermaid's `getState()`
//! decided while it placed the boxes. Three bands (`UI/Automation` 0, `Command/Read Model` 100,
//! `Events` 200), a namespace lane for a two-part name `ns.X` at the band's next free index,
//! the box content (the name after the dot of a two-part name, else the whole name, then the
//! data), and relations in frame order: a frame's `->>` sources that are placed already, each
//! once, in frame order; a frame with none from the nearest earlier box in another lane, except
//! the first frame and reset frames.

use std::collections::{HashMap, HashSet};

use super::model::Document;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Band {
    Trigger,
    State,
    Stream,
}

pub(crate) struct Lane {
    pub index: i32,
    pub label: String,
}

pub(crate) struct BoxInfo {
    pub lane: usize,
    pub name: String,
    pub data: Option<String>,
}

pub(crate) struct Relation {
    pub source: usize,
    pub target: usize,
    pub id: String,
}

pub(crate) struct Structure {
    pub lanes: Vec<Lane>,
    pub boxes: Vec<BoxInfo>,
    pub relations: Vec<Relation>,
}

fn band_of(kind: &str) -> Band {
    match kind {
        "ui" | "pcr" => Band::Trigger,
        "cmd" | "rmo" => Band::State,
        _ => Band::Stream,
    }
}

fn band_info(b: Band) -> (i32, &'static str, &'static str) {
    match b {
        Band::Trigger => (0, "UI/Automation", "UI/A: "),
        Band::State => (100, "Command/Read Model", "C/RM: "),
        Band::Stream => (200, "Events", "Stream: "),
    }
}

fn relation_id(s: &str, t: &str) -> String {
    format!("relation:{s}->{t}")
}

pub(crate) fn structure(doc: &Document) -> Structure {
    let frames = &doc.frames;
    // key: (band, namespace)
    let mut by_key: HashMap<(Band, Option<String>), usize> = HashMap::new();
    let mut raw_lanes: Vec<(i32, String, Band, Option<String>)> = Vec::new();
    let mut next: HashMap<Band, i32> = HashMap::new();
    let mut lane_of: Vec<usize> = Vec::with_capacity(frames.len());
    let mut first_data: HashMap<&str, &str> = HashMap::new();
    for d in &doc.data_blocks {
        first_data.entry(d.name.as_str()).or_insert(d.data.text.as_str());
    }
    let mut boxes: Vec<(usize, String, Option<String>)> = Vec::with_capacity(frames.len());
    for f in frames {
        let band = band_of(&f.kind);
        let parts: Vec<&str> = f.name.split('.').collect();
        let ns = if parts.len() == 2 { Some(parts[0].to_string()) } else { None };
        let key = (band, ns.clone());
        let lane = *by_key.entry(key).or_insert_with(|| {
            let (first, label, prefix) = band_info(band);
            let (index, label) = match &ns {
                None => (first, label.to_string()),
                Some(n) => {
                    let i = *next.get(&band).unwrap_or(&(first + 1));
                    next.insert(band, i + 1);
                    (i, format!("{prefix}{n}"))
                }
            };
            raw_lanes.push((index, label, band, ns.clone()));
            raw_lanes.len() - 1
        });
        lane_of.push(lane);
        let name = if parts.len() == 2 { parts[1].to_string() } else { f.name.clone() };
        let data = match f.data_ref.as_deref().and_then(|r| first_data.get(r)) {
            Some(t) => Some((*t).to_string()),
            None => f.data.as_ref().map(|d| d.text.clone()),
        };
        boxes.push((lane, name, data));
    }
    // lanes in index order
    let mut order: Vec<usize> = (0..raw_lanes.len()).collect();
    order.sort_by_key(|&i| raw_lanes[i].0);
    let mut at = vec![0usize; raw_lanes.len()];
    for (pos, &i) in order.iter().enumerate() {
        at[i] = pos;
    }
    let lanes: Vec<Lane> = order.iter().map(|&i| Lane { index: raw_lanes[i].0, label: raw_lanes[i].1.clone() }).collect();
    let boxes: Vec<BoxInfo> = boxes.into_iter().map(|(l, name, data)| BoxInfo { lane: at[l], name, data }).collect();
    let relations = relations(doc, &lane_of);
    Structure { lanes, boxes, relations }
}

fn relations(doc: &Document, lane_of: &[usize]) -> Vec<Relation> {
    let frames = &doc.frames;
    let mut first_of: HashMap<&str, usize> = HashMap::new();
    for (k, f) in frames.iter().enumerate() {
        first_of.entry(f.id.as_str()).or_insert(k);
    }
    let mut out: Vec<(usize, usize, Option<String>)> = Vec::new();
    // where the run of boxes in one lane that ends at each frame starts
    let mut run_start: Vec<usize> = Vec::with_capacity(frames.len());
    for (target, f) in frames.iter().enumerate() {
        let rs = if target > 0 && lane_of[target - 1] == lane_of[target] { run_start[target - 1] } else { target };
        run_start.push(rs);
        if !f.sources.is_empty() {
            let mut seen: HashSet<&str> = HashSet::new();
            let mut srcs: Vec<usize> = Vec::new();
            for id in &f.sources {
                if seen.insert(id.as_str()) {
                    if let Some(&k) = first_of.get(id.as_str()) {
                        if k <= target {
                            srcs.push(k);
                        }
                    }
                }
            }
            srcs.sort_unstable();
            for s in srcs {
                out.push((s, target, Some(relation_id(&frames[s].id, &f.id))));
            }
            continue;
        }
        if target == 0 || f.reset {
            continue;
        }
        let before = target - 1;
        let source = if lane_of[before] == lane_of[target] { run_start[before] as isize - 1 } else { before as isize };
        if source >= 0 {
            out.push((source as usize, target, None));
        }
    }
    let mut used: HashSet<String> = out.iter().filter_map(|r| r.2.clone()).collect();
    out.into_iter()
        .map(|(source, target, id)| {
            let id = id.unwrap_or_else(|| {
                let base = relation_id(&frames[source].id, &frames[target].id);
                let mut id = base.clone();
                let mut n = 2;
                while used.contains(&id) {
                    id = format!("{base}@{n}");
                    n += 1;
                }
                used.insert(id.clone());
                id
            });
            Relation { source, target, id }
        })
        .collect()
}
