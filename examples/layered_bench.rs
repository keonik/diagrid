//! Benchmark and comparison driver for `diagrid::layered`.
//!
//!   cargo run --release --example layered_bench -- time [sizes...]      timings over graph shapes
//!   cargo run --release --example layered_bench -- gen SHAPE N OUT.json  write a graph (for the Mermaid comparison)
//!   cargo run --release --example layered_bench -- solve IN.json OUT.json [fast]  lay out a graph file, dump routes
//!
//! Shapes: random (local DAG), layered, tree, clusters, labels.

use std::time::Instant;

use diagrid::layered::{layout, Cluster, Direction, Edge, Layout, Node, Params};
use serde_json::{json, Value};

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
    clusters: Vec<Cluster>,
}

fn node_sizes(n: usize, r: &mut Rng) -> Vec<Node> {
    (0..n).map(|_| Node { w: 60.0 + r.below(80) as f32, h: 30.0 + r.below(20) as f32 }).collect()
}

fn make_graph(shape: &str, n: usize) -> Graph {
    let mut r = Rng(0x2545F4914F6CDD1D ^ (n as u64).wrapping_mul(0x9E3779B97F4A7C15));
    let target = n + n / 2;
    let mut edges: Vec<Edge> = vec![];
    let mut clusters: Vec<Cluster> = vec![];
    let e = |a: usize, b: usize, label: Option<(f32, f32)>| Edge { from: a, to: b, label, min_len: 0 };
    match shape {
        "random" | "labels" | "clusters" => {
            let span = ((n as f64).sqrt() as usize).max(6);
            // a spanning backbone keeps it (mostly) one component, the rest is local
            for i in 1..n {
                edges.push(e(i - 1 - r.below(i.min(span)), i, None));
            }
            while edges.len() < target {
                let a = r.below(n.saturating_sub(1).max(1));
                let b = (a + 1 + r.below(span)).min(n - 1);
                if a != b {
                    edges.push(e(a, b, None));
                }
            }
            if shape == "labels" {
                for ed in edges.iter_mut() {
                    if r.below(100) < 30 {
                        ed.label = Some((30.0 + r.below(40) as f32, 16.0));
                    }
                }
            }
            if shape == "clusters" {
                // consecutive index ranges are tightly connected: groups of ~12, grouped again by ~5
                let per = 12;
                let ng = n.div_ceil(per);
                for g in 0..ng {
                    clusters.push(Cluster { nodes: (g * per..((g + 1) * per).min(n)).collect(), children: vec![], pad: 10.0, title: (70.0, 18.0) });
                }
                let up = 5;
                for g in 0..ng.div_ceil(up) {
                    let c = Cluster { nodes: vec![], children: (g * up..((g + 1) * up).min(ng)).collect(), pad: 10.0, title: (90.0, 18.0) };
                    clusters.push(c);
                }
            }
        }
        "subgraphs" => {
            // clusters of 12 consecutive nodes, mostly connected inside, a few edges to nearby clusters;
            // groups of 5 clusters are nested into a parent cluster
            let per = 12;
            let ng = n.div_ceil(per);
            for g in 0..ng {
                let (lo, hi) = (g * per, ((g + 1) * per).min(n));
                for i in lo + 1..hi {
                    edges.push(e(lo + r.below(i - lo), i, None));
                }
                for _ in 0..(hi - lo) / 5 {
                    let (a, b) = (lo + r.below(hi - lo), lo + r.below(hi - lo));
                    if a < b {
                        edges.push(e(a, b, None));
                    }
                }
                if g + 1 < ng {
                    let (nlo, nhi) = ((g + 1) * per, ((g + 2) * per).min(n));
                    for _ in 0..((hi - lo) * 2 / 5).max(1) {
                        edges.push(e(lo + r.below(hi - lo), nlo + r.below(nhi - nlo), None));
                    }
                }
                clusters.push(Cluster { nodes: (lo..hi).collect(), children: vec![], pad: 10.0, title: (70.0, 18.0) });
            }
            let up = 5;
            for g in 0..ng.div_ceil(up) {
                clusters.push(Cluster { nodes: vec![], children: (g * up..((g + 1) * up).min(ng)).collect(), pad: 10.0, title: (90.0, 18.0) });
            }
        }
        "big" | "big0" => {
            // a few big subgraphs of ~30 nodes, ~12% of edges cross clusters
            let per = 30;
            let ng = n.div_ceil(per);
            for g in 0..ng {
                let (lo, hi) = (g * per, ((g + 1) * per).min(n));
                for i in lo + 1..hi {
                    edges.push(e(lo + r.below(i - lo).max((i - lo).saturating_sub(1 + r.below(6))), i, None));
                }
                for _ in 0..(hi - lo) / 3 {
                    let (a, b) = (lo + r.below(hi - lo), lo + r.below(hi - lo));
                    if a < b {
                        edges.push(e(a, b, None));
                    }
                }
                clusters.push(Cluster { nodes: (lo..hi).collect(), children: vec![], pad: 10.0, title: (80.0, 18.0) });
            }
            for _ in 0..if shape == "big0" { 0 } else { edges.len() / 8 } {
                let (a, b) = (r.below(n), r.below(n));
                if a / per != b / per && a != b {
                    edges.push(e(a.min(b), a.max(b), None));
                }
            }
        }
        "nested" => {
            // outer system with 4 inner groups plus free nodes: ids 0..free are free, rest split into groups
            let free = (n / 10).max(1);
            let groups = 4;
            let inner = n - free;
            let gsz = inner.div_ceil(groups);
            let grp = |i: usize| (i - free) / gsz;
            for i in 1..n {
                let lo = if i < free { 0 } else { free + grp(i) * gsz };
                if i > lo && r.below(10) < 9 {
                    edges.push(e(lo + r.below(i - lo).max((i - lo).saturating_sub(1 + r.below(6))), i, None));
                } else {
                    edges.push(e(r.below(i), i, None));
                }
            }
            while edges.len() < target {
                let a = r.below(n - 1);
                let same = a >= free && (a + 1 + 5) < n && grp(a) == grp((a + 5).min(n - 1));
                let b = (a + 1 + r.below(if same { 5 } else { 20 })).min(n - 1);
                if a != b && (a < free || b < free || grp(a) == grp(b) || r.below(6) == 0) {
                    edges.push(e(a, b, None));
                }
            }
            let mut ch = vec![];
            for k in 0..groups {
                let lo = free + k * gsz;
                let hi = (free + (k + 1) * gsz).min(n);
                if lo < hi {
                    clusters.push(Cluster { nodes: (lo..hi).collect(), children: vec![], pad: 10.0, title: (70.0, 18.0) });
                    ch.push(clusters.len() - 1);
                }
            }
            clusters.push(Cluster { nodes: (free..free).collect(), children: ch, pad: 12.0, title: (90.0, 18.0) });
        }
        "dag" => {
            // mimics scripts/gen_flowcharts.py dag: each node links to a random earlier node within 30 back,
            // half of them also to a random earlier node anywhere (many long edges), 15% labelled
            for i in 1..n {
                let lab = |r: &mut Rng| if r.below(100) < 15 { Some((30.0 + r.below(20) as f32, 16.0)) } else { None };
                let a = i - 1 - r.below(i.min(30));
                let l = lab(&mut r);
                edges.push(e(a, i, l));
                if r.below(2) == 0 && i > 3 {
                    let a = r.below(i);
                    let l = lab(&mut r);
                    edges.push(e(a, i, l));
                }
            }
        }
        "layered" => {
            let width = ((n as f64).sqrt() as usize).max(3);
            let layers = n.div_ceil(width);
            for i in 0..n {
                let l = i / width;
                if l + 1 >= layers {
                    continue;
                }
                let k = if r.below(2) == 0 { 1 } else { 2 };
                for _ in 0..k {
                    let skip = if r.below(10) == 0 { 2 } else { 1 };
                    let tl = (l + skip).min(layers - 1);
                    let t = tl * width + r.below(width);
                    if t < n {
                        edges.push(e(i, t, None));
                    }
                }
            }
        }
        "tree" => {
            for i in 1..n {
                edges.push(e(r.below(i).max(i.saturating_sub(1 + r.below(8))), i, None));
            }
            while edges.len() < target {
                let a = r.below(n - 1);
                let b = (a + 1 + r.below(30)).min(n - 1);
                if a != b {
                    edges.push(e(a, b, None));
                }
            }
        }
        _ => panic!("unknown shape {shape}"),
    }
    Graph { nodes: node_sizes(n, &mut r), edges, clusters }
}

/// edge crossings and total length of the final polylines (straight segments), grid bucketed
fn metrics(g: &Graph, l: &Layout) -> (u64, f64) {
    let mut len = 0f64;
    let mut segs: Vec<(usize, (f32, f32), (f32, f32))> = vec![];
    for (e, r) in l.routes.iter().enumerate() {
        for w in r.windows(2) {
            len += (((w[1].0 - w[0].0) as f64).powi(2) + ((w[1].1 - w[0].1) as f64).powi(2)).sqrt();
            segs.push((e, w[0], w[1]));
        }
    }
    let cell = 200.0f32;
    let mut grid: std::collections::HashMap<(i32, i32), Vec<u32>> = Default::default();
    for (i, s) in segs.iter().enumerate() {
        let (x0, x1) = (s.1.0.min(s.2.0), s.1.0.max(s.2.0));
        let (y0, y1) = (s.1.1.min(s.2.1), s.1.1.max(s.2.1));
        for cx in (x0 / cell).floor() as i32..=(x1 / cell).floor() as i32 {
            for cy in (y0 / cell).floor() as i32..=(y1 / cell).floor() as i32 {
                grid.entry((cx, cy)).or_default().push(i as u32);
            }
        }
    }
    let mut crossings = 0u64;
    for (cellkey, list) in grid.iter() {
        for (ia, &a) in list.iter().enumerate() {
            for &b in &list[ia + 1..] {
                let (sa, sb) = (&segs[a as usize], &segs[b as usize]);
                let (ea, eb) = (&g.edges[sa.0], &g.edges[sb.0]);
                if sa.0 == sb.0 || ea.from == eb.from || ea.from == eb.to || ea.to == eb.from || ea.to == eb.to {
                    continue;
                }
                if seg_cross(sa.1, sa.2, sb.1, sb.2) {
                    // count each pair once: only in the cell holding the crossing point's minimum corner
                    let p = cross_point(sa.1, sa.2, sb.1, sb.2);
                    if ((p.0 / cell).floor() as i32, (p.1 / cell).floor() as i32) == *cellkey {
                        crossings += 1;
                    }
                }
            }
        }
    }
    (crossings, len)
}

fn cross_point(p: (f32, f32), q: (f32, f32), r: (f32, f32), s: (f32, f32)) -> (f32, f32) {
    let d = (q.0 - p.0) * (s.1 - r.1) - (q.1 - p.1) * (s.0 - r.0);
    let t = ((r.0 - p.0) * (s.1 - r.1) - (r.1 - p.1) * (s.0 - r.0)) / d;
    (p.0 + t * (q.0 - p.0), p.1 + t * (q.1 - p.1))
}

fn seg_cross(p: (f32, f32), q: (f32, f32), r: (f32, f32), s: (f32, f32)) -> bool {
    let d = (q.0 - p.0) * (s.1 - r.1) - (q.1 - p.1) * (s.0 - r.0);
    if d.abs() < 1e-9 {
        return false;
    }
    let t = ((r.0 - p.0) * (s.1 - r.1) - (r.1 - p.1) * (s.0 - r.0)) / d;
    let u = ((r.0 - p.0) * (q.1 - p.1) - (r.1 - p.1) * (q.0 - p.0)) / d;
    t > 0.0001 && t < 0.9999 && u > 0.0001 && u < 0.9999
}

fn median(v: &mut [f64]) -> f64 {
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v[v.len() / 2]
}

fn time_cmd(args: &[String]) {
    let sizes: Vec<usize> = if args.is_empty() { vec![100, 1000, 10000, 100000] } else { args.iter().map(|s| s.parse().unwrap()).collect() };
    let shapes = ["random", "layered", "tree", "clusters", "subgraphs", "big", "nested", "labels", "dag"];
    println!("{:<9} {:>7} {:>8} | {:>10} {:>10} | {:>9} {:>11}", "shape", "nodes", "edges", "full ms", "fast ms", "crossings", "edge length");
    for shape in shapes {
        for &n in &sizes {
            let g = make_graph(shape, n);
            let reps = if n <= 1000 { 15 } else if n <= 10000 { 5 } else { 2 };
            let mut res = [0.0f64; 2];
            let mut last = None;
            for (k, fast) in [false, true].into_iter().enumerate() {
                let p = Params { fast, ..Params::default() };
                let mut ts = vec![];
                for _ in 0..reps {
                    let t = Instant::now();
                    let l = layout(&g.nodes, &g.edges, &g.clusters, &p);
                    ts.push(t.elapsed().as_secs_f64() * 1000.0);
                    if !fast {
                        last = Some(l);
                    }
                }
                res[k] = median(&mut ts);
            }
            let (cr, len) = if n <= 10000 { metrics(&g, last.as_ref().unwrap()) } else { (0, 0.0) };
            println!("{:<9} {:>7} {:>8} | {:>10.2} {:>10.2} | {:>9} {:>11.0}", shape, n, g.edges.len(), res[0], res[1], if n <= 10000 { cr.to_string() } else { "-".into() }, len);
        }
    }
}

fn to_json(g: &Graph) -> Value {
    json!({
        "nodes": g.nodes.iter().map(|n| json!([n.w, n.h])).collect::<Vec<_>>(),
        "edges": g.edges.iter().map(|e| json!([e.from, e.to, e.label.map(|l| json!([l.0, l.1]))])).collect::<Vec<_>>(),
        "clusters": g.clusters.iter().map(|c| json!({"nodes": c.nodes, "children": c.children, "pad": c.pad, "title": [c.title.0, c.title.1]})).collect::<Vec<_>>(),
    })
}

fn from_json(v: &Value) -> Graph {
    let f = |x: &Value| x.as_f64().unwrap() as f32;
    Graph {
        nodes: v["nodes"].as_array().unwrap().iter().map(|n| Node { w: f(&n[0]), h: f(&n[1]) }).collect(),
        edges: v["edges"]
            .as_array()
            .unwrap()
            .iter()
            .map(|e| Edge { from: e[0].as_u64().unwrap() as usize, to: e[1].as_u64().unwrap() as usize, label: e[2].as_array().map(|l| (f(&l[0]), f(&l[1]))), min_len: 0 })
            .collect(),
        clusters: v["clusters"]
            .as_array()
            .map(|a| {
                a.iter()
                    .map(|c| Cluster {
                        nodes: c["nodes"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect(),
                        children: c["children"].as_array().unwrap().iter().map(|x| x.as_u64().unwrap() as usize).collect(),
                        pad: f(&c["pad"]),
                        title: (f(&c["title"][0]), f(&c["title"][1])),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("time") => time_cmd(&args[1..]),
        Some("gen") => {
            let g = make_graph(&args[1], args[2].parse().unwrap());
            std::fs::write(&args[3], to_json(&g).to_string()).unwrap();
        }
        Some("svg") => {
            // svg SHAPE N OUT.svg [LR|RL|BT] [fast]
            let g = make_graph(&args[1], args[2].parse().unwrap());
            let dir = match args.get(4).map(|s| s.as_str()) {
                Some("LR") => Direction::LR,
                Some("RL") => Direction::RL,
                Some("BT") => Direction::BT,
                _ => Direction::TB,
            };
            let l = layout(&g.nodes, &g.edges, &g.clusters, &Params { direction: dir, fast: args.get(5).is_some(), ..Params::default() });
            let mut s = format!("<svg xmlns='http://www.w3.org/2000/svg' width='{}' height='{}' viewBox='-10 -10 {} {}'><rect x='-10' y='-10' width='100%' height='100%' fill='white'/>", l.size.0 + 20.0, l.size.1 + 20.0, l.size.0 + 20.0, l.size.1 + 20.0);
            let mut cs = l.clusters.clone();
            cs.sort_by(|a, b| (b.2 * b.3).partial_cmp(&(a.2 * a.3)).unwrap());
            for c in &cs {
                s += &format!("<rect x='{}' y='{}' width='{}' height='{}' fill='#eef' stroke='#99c'/>", c.0, c.1, c.2, c.3);
            }
            for (i, r) in l.routes.iter().enumerate() {
                let pts: Vec<String> = r.iter().map(|p| format!("{},{}", p.0, p.1)).collect();
                s += &format!("<polyline points='{}' fill='none' stroke='#c44' stroke-width='1.2'/>", pts.join(" "));
                if let (Some(lb), Some(sz)) = (l.labels[i], g.edges[i].label) {
                    let (w, h) = if dir == Direction::LR || dir == Direction::RL { (sz.0, sz.1) } else { sz };
                    s += &format!("<rect x='{}' y='{}' width='{}' height='{}' fill='#ffd' stroke='#aa4'/>", lb.0, lb.1, w, h);
                }
            }
            for (i, p) in l.pos.iter().enumerate() {
                s += &format!("<rect x='{}' y='{}' width='{}' height='{}' fill='#fff' stroke='#333'/><text x='{}' y='{}' font-size='10'>{}</text>", p.0, p.1, g.nodes[i].w, g.nodes[i].h, p.0 + 3.0, p.1 + 12.0, i);
            }
            s += "</svg>";
            std::fs::write(&args[3], s).unwrap();
        }
        Some("solve") => {
            let v: Value = serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
            let g = from_json(&v);
            let dir = match v["direction"].as_str() {
                Some("LR") => Direction::LR,
                Some("RL") => Direction::RL,
                Some("BT") => Direction::BT,
                _ => Direction::TB,
            };
            let mut p = Params { fast: args.get(3).map(|s| s == "fast").unwrap_or(false), direction: dir, ..Params::default() };
            if let Some(v) = std::env::var("EDGE_GAP").ok().and_then(|v| v.parse().ok()) {
                p.edge_gap = v;
            }
            let mut best = f64::INFINITY;
            let mut l = None;
            for _ in 0..7 {
                let t = Instant::now();
                let r = layout(&g.nodes, &g.edges, &g.clusters, &p);
                best = best.min(t.elapsed().as_secs_f64() * 1000.0);
                l = Some(r);
            }
            let l = l.unwrap();
            let (cr, len) = metrics(&g, &l);
            let out = json!({
                "ms": best,
                "crossings": cr,
                "length": len,
                "size": [l.size.0, l.size.1],
                "pos": l.pos,
                "routes": l.routes,
                "clusters": l.clusters,
            });
            std::fs::write(&args[2], out.to_string()).unwrap();
        }
        _ => eprintln!("usage: time [sizes..] | gen SHAPE N OUT | solve IN OUT [fast]"),
    }
}
