//! A machine-readable quality report, so a person or an AI that moved things
//! can see what is now wrong without looking at the picture.
use crate::render::Scene;
use serde::Serialize;

#[derive(Serialize)]
pub struct Report {
    pub entities: usize,
    pub relations: usize,
    /// pairs of boxes that overlap
    pub overlaps: Vec<Overlap>,
    /// relation lines passing through a table that is not one of their ends
    pub through_tables: Vec<Through>,
    /// the same, counted per table, worst first
    pub through_by_table: Vec<ThroughCount>,
    /// relation labels that sit on a table, on another label, or on a cardinality marker
    /// (their own or another relation's)
    pub label_collisions: Vec<LabelHit>,
    pub crossings: usize,
    /// the relations involved in the most crossings, worst first (at most 10), with who they cross
    pub worst_relations: Vec<Worst>,
    pub box_density_pct: f32,
    pub canvas: [f32; 2],
}

#[derive(Serialize)]
pub struct Overlap {
    pub a: String,
    pub b: String,
    pub overlap_w: f32,
    pub overlap_h: f32,
}

#[derive(Serialize)]
pub struct Through {
    pub relation: String,
    pub from: String,
    pub to: String,
    pub table: String,
}

#[derive(Serialize)]
pub struct LabelHit {
    pub relation: String,
    pub label: String,
    /// `table:NAME`, `label:rN` or `marker:rN`
    pub with: String,
}

#[derive(Serialize)]
pub struct ThroughCount {
    pub table: String,
    pub relations: usize,
}

#[derive(Serialize)]
pub struct Worst {
    pub relation: String,
    pub from: String,
    pub to: String,
    pub crossings: usize,
    /// ids of the relations it crosses (at most 8)
    pub crosses: Vec<String>,
}

type P = (f32, f32);

fn crosses(p: P, q: P, r: P, s: P) -> bool {
    let d = (q.0 - p.0) * (s.1 - r.1) - (q.1 - p.1) * (s.0 - r.0);
    if d.abs() < 1e-9 {
        return false;
    }
    let t = ((r.0 - p.0) * (s.1 - r.1) - (r.1 - p.1) * (s.0 - r.0)) / d;
    let u = ((r.0 - p.0) * (q.1 - p.1) - (r.1 - p.1) * (q.0 - p.0)) / d;
    t > 0.001 && t < 0.999 && u > 0.001 && u < 0.999
}

fn hits_box(p: P, q: P, x: f32, y: f32, w: f32, h: f32) -> bool {
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    for (pp, qq) in [(-dx, p.0 - x), (dx, x + w - p.0), (-dy, p.1 - y), (dy, y + h - p.1)] {
        if pp.abs() < 1e-9 {
            if qq <= 0.0 {
                return false;
            }
        } else {
            let t = qq / pp;
            if pp < 0.0 {
                t0 = t0.max(t);
            } else {
                t1 = t1.min(t);
            }
            if t0 >= t1 {
                return false;
            }
        }
    }
    true
}

pub fn check(s: &Scene, m: &crate::text::Metrics) -> Report {
    let n = s.boxes.len();
    let name = |i: usize| s.model.entities[i].name.clone();
    let mut overlaps = vec![];
    for i in 0..n {
        for j in (i + 1)..n {
            let ow = (s.pos[i].0 + s.boxes[i].size.w).min(s.pos[j].0 + s.boxes[j].size.w) - s.pos[i].0.max(s.pos[j].0);
            let oh = (s.pos[i].1 + s.boxes[i].size.h).min(s.pos[j].1 + s.boxes[j].size.h) - s.pos[i].1.max(s.pos[j].1);
            if ow > 0.5 && oh > 0.5 {
                overlaps.push(Overlap { a: name(i), b: name(j), overlap_w: (ow * 10.0).round() / 10.0, overlap_h: (oh * 10.0).round() / 10.0 });
            }
        }
    }
    let mut through = vec![];
    for (k, (e, _r)) in s.edges.iter().zip(&s.model.rels).enumerate() {
        for v in 0..n {
            if v == e.a || v == e.b {
                continue;
            }
            let (x, y, w, h) = (s.pos[v].0 + 2.0, s.pos[v].1 + 2.0, s.boxes[v].size.w - 4.0, s.boxes[v].size.h - 4.0);
            if e.pts.windows(2).any(|p| hits_box(p[0], p[1], x, y, w, h)) {
                through.push(Through { relation: format!("r{k}"), from: name(_r.a), to: name(_r.b), table: name(v) });
            }
        }
    }
    let label_collisions = label_hits(s, m);
    let segs: Vec<(usize, P, P)> = s.edges.iter().enumerate().flat_map(|(k, e)| e.pts.windows(2).map(move |p| (k, p[0], p[1]))).collect();
    let mut crossings = 0;
    let mut per = vec![0usize; s.edges.len()];
    let mut with: Vec<std::collections::BTreeSet<usize>> = vec![Default::default(); s.edges.len()];
    for a in 0..segs.len() {
        for b in (a + 1)..segs.len() {
            if segs[a].0 != segs[b].0 && crosses(segs[a].1, segs[a].2, segs[b].1, segs[b].2) {
                crossings += 1;
                per[segs[a].0] += 1;
                per[segs[b].0] += 1;
                with[segs[a].0].insert(segs[b].0);
                with[segs[b].0].insert(segs[a].0);
            }
        }
    }
    let mut order: Vec<usize> = (0..per.len()).filter(|&k| per[k] > 0).collect();
    order.sort_by_key(|&k| std::cmp::Reverse(per[k]));
    let worst_relations = order
        .into_iter()
        .take(10)
        .map(|k| Worst { relation: format!("r{k}"), from: name(s.model.rels[k].a), to: name(s.model.rels[k].b), crossings: per[k], crosses: with[k].iter().take(8).map(|o| format!("r{o}")).collect() })
        .collect();
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for th in &through {
        *counts.entry(th.table.clone()).or_default() += 1;
    }
    let mut through_by_table: Vec<ThroughCount> = counts.into_iter().map(|(table, relations)| ThroughCount { table, relations }).collect();
    through_by_table.sort_by_key(|c| std::cmp::Reverse(c.relations));
    let (x0, y0, x1, y1) = crate::render::bounds(s);
    let area: f32 = s.boxes.iter().map(|b| b.size.w * b.size.h).sum();
    Report {
        entities: n,
        relations: s.edges.len(),
        overlaps,
        through_tables: through,
        through_by_table,
        label_collisions,
        crossings,
        worst_relations,
        box_density_pct: (10_000.0 * area / ((x1 - x0) * (y1 - y0))).round() / 100.0,
        canvas: [(x1 - x0).round(), (y1 - y0).round()],
    }
}

/// Labels that land on something. Each label pill is tested against every table, every other
/// pill, and the marker at each end of every relation (sampled along the marker's reach).
fn label_hits(s: &Scene, m: &crate::text::Metrics) -> Vec<LabelHit> {
    let spots = crate::render::label_spots(s, m);
    let pill = |k: usize| spots[k].map(|c| {
        let w = m.width(&s.model.rels[k].label, crate::render::FONT - 2.0) + 10.0;
        (c.0 - w / 2.0, c.1 - 8.5, c.0 + w / 2.0, c.1 + 8.5)
    });
    let inside = |r: (f32, f32, f32, f32), p: P| p.0 > r.0 && p.0 < r.2 && p.1 > r.1 && p.1 < r.3;
    let mut hits = vec![];
    for k in 0..s.edges.len() {
        let Some(r) = pill(k) else { continue };
        let label = s.model.rels[k].label.clone();
        let mut hit = |with: String| hits.push(LabelHit { relation: format!("r{k}"), label: label.clone(), with });
        for v in 0..s.boxes.len() {
            let (x, y) = s.pos[v];
            let (ow, oh) = (r.2.min(x + s.boxes[v].size.w) - r.0.max(x), r.3.min(y + s.boxes[v].size.h) - r.1.max(y));
            if ow > 0.5 && oh > 0.5 {
                hit(format!("table:{}", s.model.entities[v].name));
            }
        }
        for j in (k + 1)..s.edges.len() {
            if let Some(o) = pill(j) {
                if r.0.max(o.0) < r.2.min(o.2) && r.1.max(o.1) < r.3.min(o.3) {
                    hit(format!("label:r{j}"));
                }
            }
        }
        for (j, (e, rel)) in s.edges.iter().zip(&s.model.rels).enumerate() {
            let n = e.pts.len();
            if n < 2 {
                continue;
            }
            for (end, nb, card) in [(e.pts[0], e.pts[1], rel.ca), (e.pts[n - 1], e.pts[n - 2], rel.cb)] {
                let (dx, dy) = (nb.0 - end.0, nb.1 - end.1);
                let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                let reach = crate::render::marker_reach(card).min(len);
                let steps = (reach / 2.0).ceil() as usize;
                if (0..=steps).any(|i| {
                    let d = reach * i as f32 / steps.max(1) as f32;
                    inside(r, (end.0 + dx / len * d, end.1 + dy / len * d))
                }) {
                    hit(format!("marker:r{j}"));
                }
            }
        }
    }
    hits
}
