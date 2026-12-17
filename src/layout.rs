//! Layout for dense ER graphs.
//!
//! Layered (Sugiyama) layouts put every table on a rank and route all edges
//! between ranks, so a hub table such as `users` pulls dozens of edges into a
//! few shared trunks. This instead treats the schema as a graph: stress
//! majorization places tables so that graph distance matches drawn distance
//! (hubs end up central, their neighbours around them), then boxes are pushed
//! apart until they no longer overlap. Disconnected groups are laid out
//! separately and packed.

#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

#[derive(Clone)]
pub struct Params {
    pub gap: f32,
    pub margin: f32,
    pub stress_iters: usize,
    /// varies the initial spiral, so restarts explore different layouts
    pub seed: u32,
    /// one start, a short polish: much faster, somewhat more crossings
    pub fast: bool,
    /// extra clearance (horizontal, vertical) for a pair of tables (sorted ids), so the cardinality
    /// markers and the label between them fit whichever way the pair ends up stacked
    pub pair_extra: std::sync::Arc<std::collections::HashMap<(usize, usize), (f32, f32)>>,
}

impl Default for Params {
    fn default() -> Self {
        Params { gap: 70.0, margin: 36.0, stress_iters: 300, seed: 0, fast: false, pair_extra: Default::default() }
    }
}

/// Lays out with several differently seeded starts and keeps the one with the
/// lowest straight-line cost. Small schemas are cheap, so they get more starts.
pub fn layout(sizes: &[Size], edges: &[(usize, usize)], p: &Params) -> Vec<(f32, f32)> {
    let starts = if p.fast { 1 } else { match edges.len() {
        0..=80 => 12,
        81..=300 => 3,
        _ => 1,
    } };
    let unique: Vec<(usize, usize)> = {
        let mut u: Vec<_> = edges.iter().filter(|e| e.0 != e.1).map(|&(a, b)| (a.min(b), a.max(b))).collect();
        u.sort();
        u.dedup();
        u
    };
    let mean_w = sizes.iter().map(|s| s.w).sum::<f32>() / sizes.len().max(1) as f32;
    // starts are independent, so run them on separate threads; ties go to the lowest seed
    let mut results: Vec<(f32, Vec<P>)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..starts)
            .map(|seed| {
                let (unique, p) = (&unique, p);
                sc.spawn(move || {
                    let pos = layout_once(sizes, edges, &Params { seed, ..p.clone() });
                    (straight_cost(sizes, unique, &pos, mean_w), pos)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().expect("layout thread")).collect()
    });
    let mut best = 0;
    for (i, r) in results.iter().enumerate() {
        if r.0 < results[best].0 {
            best = i;
        }
    }
    if results.is_empty() { Vec::new() } else { results.swap_remove(best).1 }
}

fn straight_cost(sizes: &[Size], edges: &[(usize, usize)], pos: &[P], mean_w: f32) -> f32 {
    let c = |i: usize| (pos[i].0 + sizes[i].w / 2.0, pos[i].1 + sizes[i].h / 2.0);
    let (mut x, mut t, mut len) = (0.0f32, 0.0f32, 0.0f32);
    for (k, &(a, b)) in edges.iter().enumerate() {
        let (pa, pb) = (c(a), c(b));
        len += ((pa.0 - pb.0).powi(2) + (pa.1 - pb.1).powi(2)).sqrt();
        for &(cc, d) in &edges[k + 1..] {
            if cc != a && cc != b && d != a && d != b && cross(pa, pb, c(cc), c(d)) {
                x += 1.0;
            }
        }
        for v in 0..sizes.len() {
            if v != a && v != b && through(pa, pb, pos[v].0, pos[v].1, sizes[v].w, sizes[v].h) {
                t += 1.0;
            }
        }
    }
    x + 3.0 * t + 0.5 * len / mean_w
}

/// Returns the top-left corner of every node.
impl Params {
    fn extra(&self, a: usize, b: usize) -> (f32, f32) {
        self.pair_extra.get(&(a.min(b), a.max(b))).copied().unwrap_or((0.0, 0.0))
    }
}

fn layout_once(sizes: &[Size], edges: &[(usize, usize)], p: &Params) -> Vec<(f32, f32)> {
    let n = sizes.len();
    let mut adj = vec![Vec::<usize>::new(); n];
    let mut seen = std::collections::HashSet::new();
    for &(a, b) in edges {
        if a == b || !seen.insert((a.min(b), a.max(b))) {
            continue;
        }
        adj[a].push(b);
        adj[b].push(a);
    }

    // connected components, in index order
    let mut comp_of = vec![usize::MAX; n];
    let mut comps: Vec<Vec<usize>> = vec![];
    for s in 0..n {
        if comp_of[s] != usize::MAX {
            continue;
        }
        let id = comps.len();
        let mut q = std::collections::VecDeque::from([s]);
        comp_of[s] = id;
        let mut members = vec![];
        while let Some(u) = q.pop_front() {
            members.push(u);
            for &v in &adj[u] {
                if comp_of[v] == usize::MAX {
                    comp_of[v] = id;
                    q.push_back(v);
                }
            }
        }
        comps.push(members);
    }

    // lay out each component, as top-left corners relative to its own origin
    let mut placed: Vec<(Vec<usize>, Vec<(f32, f32)>, f32, f32)> = vec![];
    for members in comps {
        let (pos, w, h) = layout_component(sizes, &members, &adj, p);
        placed.push((members, pos, w, h));
    }
    let mut pos = pack(sizes.len(), placed, p);
    let unique: Vec<(usize, usize)> = {
        let mut u: Vec<_> = seen.iter().copied().collect();
        u.sort();
        u
    };
    polish(sizes, &unique, &mut pos, p);
    pos
}


type P = (f32, f32);
const FAST_PASSES: usize = 4;

fn cross(p: P, q: P, r: P, s: P) -> bool {
    let d = (q.0 - p.0) * (s.1 - r.1) - (q.1 - p.1) * (s.0 - r.0);
    if d.abs() < 1e-9 {
        return false;
    }
    let t = ((r.0 - p.0) * (s.1 - r.1) - (r.1 - p.1) * (s.0 - r.0)) / d;
    let u = ((r.0 - p.0) * (q.1 - p.1) - (r.1 - p.1) * (q.0 - p.0)) / d;
    t > 0.001 && t < 0.999 && u > 0.001 && u < 0.999
}

/// does segment p-q pass through the interior of the box at (x, y, w, h)?
fn through(p: P, q: P, x: f32, y: f32, w: f32, h: f32) -> bool {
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

/// Greedy local search over table positions. Stress majorization knows only
/// graph distance, not that a straight edge may cut through a third table or
/// cross half the diagram, so this moves tables to remove crossings and
/// pass-throughs, with a pull on total edge length to keep it compact. Costs
/// are evaluated on centre-to-centre segments and only for the edges a move
/// touches, so a move costs a few thousand tests, not a full rescore.
fn polish(sizes: &[Size], edges: &[(usize, usize)], pos: &mut [P], p: &Params) {
    let n = sizes.len();
    if n < 3 || edges.len() < 3 {
        return;
    }
    let mut inc = vec![Vec::<usize>::new(); n];
    for (k, &(a, b)) in edges.iter().enumerate() {
        inc[a].push(k);
        inc[b].push(k);
    }
    let mean_w = sizes.iter().map(|s| s.w).sum::<f32>() / n as f32;
    let centre = |pos: &[P], i: usize| (pos[i].0 + sizes[i].w / 2.0, pos[i].1 + sizes[i].h / 2.0);

    // cost of everything that involves node `i` at its current position
    let local = |pos: &[P], i: usize| -> f32 {
        let (mut crossings, mut thru, mut len) = (0.0f32, 0.0f32, 0.0f32);
        for &k in &inc[i] {
            let (a, b) = edges[k];
            let (pa, pb) = (centre(pos, a), centre(pos, b));
            len += ((pa.0 - pb.0).powi(2) + (pa.1 - pb.1).powi(2)).sqrt();
            for (m, &(c, d)) in edges.iter().enumerate() {
                if m == k || c == a || c == b || d == a || d == b {
                    continue;
                }
                if cross(pa, pb, centre(pos, c), centre(pos, d)) {
                    crossings += 1.0;
                }
            }
            for v in 0..n {
                if v != a && v != b && through(pa, pb, pos[v].0, pos[v].1, sizes[v].w, sizes[v].h) {
                    thru += 1.0;
                }
            }
        }
        // node i's own box in the way of edges that are not its own
        for (m, &(c, d)) in edges.iter().enumerate() {
            if c != i && d != i && through(centre(pos, c), centre(pos, d), pos[i].0, pos[i].1, sizes[i].w, sizes[i].h) {
                let _ = m;
                thru += 1.0;
            }
        }
        crossings + 3.0 * thru + 0.5 * len / mean_w
    };

    let overlaps = |pos: &[P], i: usize, at: P| -> bool {
        (0..n).any(|j| {
            let (ex, ey) = p.extra(i, j);
            let mx = p.margin + ex;
            let my = p.margin + ey;
            j != i
                && (at.0 + sizes[i].w + mx > pos[j].0)
                && (pos[j].0 + sizes[j].w + mx > at.0)
                && (at.1 + sizes[i].h + my > pos[j].1)
                && (pos[j].1 + sizes[j].h + my > at.1)
        })
    };

    let step = mean_w * 0.6;
    let dirs: [P; 8] = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (0.7, -0.7), (-0.7, -0.7)];
    let mut seed = 0x2545_F491u32;
    let mut order: Vec<usize> = (0..n).collect();
    let passes = if p.fast { FAST_PASSES } else { 14 };
    for pass in 0..passes {
        // deterministic shuffle
        for k in (1..n).rev() {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            order.swap(k, (seed >> 8) as usize % (k + 1));
        }
        let scale = if pass < passes / 2 { 1.0 } else { 0.35 };
        let mut improved = false;
        for &i in &order {
            let before = local(pos, i);
            let home = pos[i];
            let mut best = (before, home);
            for mult in [0.5f32, 1.0, 2.0] {
                for d in dirs {
                    let at = (home.0 + d.0 * step * mult * scale, home.1 + d.1 * step * mult * scale);
                    if overlaps(pos, i, at) {
                        continue;
                    }
                    pos[i] = at;
                    let c = local(pos, i);
                    if c < best.0 - 1e-3 {
                        best = (c, at);
                    }
                }
            }
            pos[i] = best.1;
            improved |= best.1 != home;
        }
        if !improved && pass >= passes / 2 {
            break;
        }
    }
}

fn layout_component(sizes: &[Size], members: &[usize], adj: &[Vec<usize>], p: &Params) -> (Vec<(f32, f32)>, f32, f32) {
    let n = members.len();
    let local: std::collections::HashMap<usize, usize> = members.iter().enumerate().map(|(i, &g)| (g, i)).collect();
    let sz: Vec<Size> = members.iter().map(|&g| sizes[g]).collect();
    if n == 1 {
        return (vec![(0.0, 0.0)], sz[0].w, sz[0].h);
    }
    let radius: Vec<f32> = sz.iter().map(|s| 0.5 * (s.w * s.h).sqrt()).collect();

    // target distance between neighbours grows with the boxes' size
    let inf = f32::INFINITY;
    let mut d = vec![vec![inf; n]; n];
    for i in 0..n {
        d[i][i] = 0.0;
        for &gj in &adj[members[i]] {
            let j = local[&gj];
            d[i][j] = radius[i] + radius[j] + p.gap;
        }
    }
    for k in 0..n {
        for i in 0..n {
            let dik = d[i][k];
            if dik == inf {
                continue;
            }
            for j in 0..n {
                let v = dik + d[k][j];
                if v < d[i][j] {
                    d[i][j] = v;
                }
            }
        }
    }

    // initial positions: a spiral in BFS order from the highest-degree node
    let deg: Vec<usize> = (0..n).map(|i| adj[members[i]].len()).collect();
    let root = (0..n).max_by_key(|&i| (deg[i], std::cmp::Reverse(i))).unwrap();
    let mut order = vec![];
    let mut mark = vec![false; n];
    let mut q = std::collections::VecDeque::from([root]);
    mark[root] = true;
    while let Some(u) = q.pop_front() {
        order.push(u);
        let mut nb: Vec<usize> = adj[members[u]].iter().map(|g| local[g]).collect();
        nb.sort_by_key(|&v| (std::cmp::Reverse(deg[v]), v));
        for v in nb {
            if !mark[v] {
                mark[v] = true;
                q.push_back(v);
            }
        }
    }
    let unit = radius.iter().sum::<f32>() / n as f32 * 2.0 + p.gap;
    let mut x = vec![0.0f32; n];
    let mut y = vec![0.0f32; n];
    for (k, &i) in order.iter().enumerate() {
        let r = ((k as f32) + 0.5).sqrt() * unit * 0.8;
        let a = k as f32 * 2.399_963 + p.seed as f32 * 0.9;
        x[i] = r * a.cos();
        y[i] = r * a.sin();
    }

    // flat target distances and weights, so the inner loop is straight arithmetic
    let dflat: Vec<f32> = d.iter().flat_map(|r| r.iter().copied()).collect();
    let wflat: Vec<f32> = dflat.iter().map(|&v| if v > 0.0 && v.is_finite() { 1.0 / (v * v) } else { 0.0 }).collect();
    let stress = |x: &mut [f32], y: &mut [f32], iters: usize| {
        for _ in 0..iters {
            for i in 0..n {
                let (mut nx, mut ny, mut den) = (0.0f32, 0.0f32, 0.0f32);
                let (xi, yi) = (x[i], y[i]);
                let (dr, wr) = (&dflat[i * n..(i + 1) * n], &wflat[i * n..(i + 1) * n]);
                for j in 0..n {
                    let w = wr[j]; // 0 for j == i
                    let (dx, dy) = (xi - x[j], yi - y[j]);
                    let k = w * dr[j] / (dx * dx + dy * dy).sqrt().max(1e-3);
                    nx += w * x[j] + k * dx;
                    ny += w * y[j] + k * dy;
                    den += w;
                }
                x[i] = nx / den;
                y[i] = ny / den;
            }
        }
    };

    // push overlapping boxes apart along the axis of least penetration
    let push = |x: &mut [f32], y: &mut [f32], iters: usize| -> bool {
        for it in 0..iters {
            let mut moved = false;
            for i in 0..n {
                for j in (i + 1)..n {
                    let (ex, ey) = p.extra(members[i], members[j]);
                    let ox = (sz[i].w + sz[j].w) / 2.0 + p.margin + ex - (x[i] - x[j]).abs();
                    let oy = (sz[i].h + sz[j].h) / 2.0 + p.margin + ey - (y[i] - y[j]).abs();
                    if ox > 0.0 && oy > 0.0 {
                        moved = true;
                        if ox < oy {
                            let s = if x[i] >= x[j] { 1.0 } else { -1.0 };
                            x[i] += s * ox / 2.0 + 0.01;
                            x[j] -= s * ox / 2.0 + 0.01;
                        } else {
                            let s = if y[i] >= y[j] { 1.0 } else { -1.0 };
                            y[i] += s * oy / 2.0 + 0.01;
                            y[j] -= s * oy / 2.0 + 0.01;
                        }
                    }
                }
            }
            if !moved {
                return true;
            }
            let _ = it;
        }
        false
    };

    stress(&mut x, &mut y, p.stress_iters);
    for _ in 0..4 {
        push(&mut x, &mut y, 400);
        stress(&mut x, &mut y, 25);
    }
    let mut guard = 0;
    while !push(&mut x, &mut y, 3000) && guard < 40 {
        for i in 0..n {
            x[i] *= 1.04;
            y[i] *= 1.04;
        }
        guard += 1;
    }

    // to top-left corners, shifted so the component starts at the origin
    let minx = (0..n).map(|i| x[i] - sz[i].w / 2.0).fold(f32::INFINITY, f32::min);
    let miny = (0..n).map(|i| y[i] - sz[i].h / 2.0).fold(f32::INFINITY, f32::min);
    let maxx = (0..n).map(|i| x[i] + sz[i].w / 2.0).fold(f32::NEG_INFINITY, f32::max);
    let maxy = (0..n).map(|i| y[i] + sz[i].h / 2.0).fold(f32::NEG_INFINITY, f32::max);
    let pos = (0..n).map(|i| (x[i] - sz[i].w / 2.0 - minx, y[i] - sz[i].h / 2.0 - miny)).collect();
    (pos, maxx - minx, maxy - miny)
}

/// shelf-pack component rectangles into a landscape-ish page
fn pack(total: usize, mut comps: Vec<(Vec<usize>, Vec<(f32, f32)>, f32, f32)>, p: &Params) -> Vec<(f32, f32)> {
    let mut out = vec![(0.0, 0.0); total];
    comps.sort_by(|a, b| b.3.partial_cmp(&a.3).unwrap().then(b.2.partial_cmp(&a.2).unwrap()));
    let area: f32 = comps.iter().map(|c| (c.2 + p.gap) * (c.3 + p.gap)).sum();
    let widest = comps.iter().map(|c| c.2).fold(0.0, f32::max);
    let target = (area * 1.6).sqrt().max(widest);
    let (mut cx, mut cy, mut row_h) = (0.0f32, 0.0f32, 0.0f32);
    for (members, pos, w, h) in comps {
        if cx > 0.0 && cx + w > target {
            cx = 0.0;
            cy += row_h + p.gap;
            row_h = 0.0;
        }
        for (k, &g) in members.iter().enumerate() {
            out[g] = (cx + pos[k].0, cy + pos[k].1);
        }
        cx += w + p.gap;
        row_h = row_h.max(h);
    }
    out
}
