//! Pinned nodes for the layered layout (flowchart, class and state diagrams).
//!
//! `Params::pins` fixes some nodes at given top-left positions. The normal layout runs first, so
//! every node that is not pinned stays where it would have been; the pins are laid over it, then:
//!
//! 1. an unpinned node that now overlaps a moved node is nudged clear;
//! 2. every edge that ends at a moved node, or whose route now runs through another box, is routed
//!    again (orthogonal, shortest with few bends, around every other box); all other routes are
//!    kept as they were, so a pin equal to the automatic position changes nothing;
//! 3. a subgraph is refitted around its members and the canvas around everything.
//!
//! Sizes never come from the pins, only positions. The pins and the routes share one coordinate
//! space (the layout's); if a pin puts something left of or above the origin the whole drawing is
//! shifted back by the same amount.

use crate::layered::{Cluster, Edge, Layout, Node, Params};
use std::cmp::Reverse;
use std::collections::{BinaryHeap, HashMap};

type Pt = (f32, f32);

/// clearance kept between a routed edge and the boxes it passes
const MARGIN: f32 = 12.0;
/// clearance an unpinned node is given from a moved one
const GAP: f32 = 20.0;
/// the routing grid is not built beyond this many vertices (the edge is then drawn straight)
const MAX_GRID: usize = 1_500_000;
/// distance between the lines of edges that join the same two boxes
const LANE: f32 = 14.0;
/// a position closer than this to where the layout put the node is "not moved"
const MOVED: f32 = 0.5;

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Rect {
    fn of(p: Pt, n: &Node) -> Rect {
        Rect { x0: p.0, y0: p.1, x1: p.0 + n.w.max(0.0), y1: p.1 + n.h.max(0.0) }
    }
    fn cx(&self) -> f32 {
        (self.x0 + self.x1) * 0.5
    }
    fn cy(&self) -> f32 {
        (self.y0 + self.y1) * 0.5
    }
    fn contains(&self, p: Pt) -> bool {
        p.0 >= self.x0 - 1e-3 && p.0 <= self.x1 + 1e-3 && p.1 >= self.y0 - 1e-3 && p.1 <= self.y1 + 1e-3
    }
}

/// does the segment `p`-`q` pass through the inside of `r` (shrunk by `shrink`)?
pub fn seg_hits(p: Pt, q: Pt, r: Rect, shrink: f32) -> bool {
    let (x, y, x1, y1) = (r.x0 + shrink, r.y0 + shrink, r.x1 - shrink, r.y1 - shrink);
    if x1 <= x || y1 <= y {
        return false;
    }
    let (mut t0, mut t1) = (0.0f32, 1.0f32);
    let (dx, dy) = (q.0 - p.0, q.1 - p.1);
    for (pp, qq) in [(-dx, p.0 - x), (dx, x1 - p.0), (-dy, p.1 - y), (dy, y1 - p.1)] {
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

fn route_hits(route: &[Pt], r: Rect, shrink: f32) -> bool {
    route.windows(2).any(|w| seg_hits(w[0], w[1], r, shrink))
}

pub fn apply(nodes: &[Node], edges: &[Edge], clusters: &[Cluster], p: &Params, lay: &mut Layout) {
    let n = lay.pos.len();
    let vertical = matches!(p.direction, crate::layered::Direction::TB | crate::layered::Direction::BT);
    let auto = lay.pos.clone();
    let mut pinned = vec![false; n];
    for &(i, (x, y)) in &p.pins {
        if i < n && x.is_finite() && y.is_finite() {
            lay.pos[i] = (x, y);
            pinned[i] = true;
        }
    }
    let mut moved: Vec<bool> = (0..n).map(|i| pinned[i] && (lay.pos[i].0 - auto[i].0).abs() + (lay.pos[i].1 - auto[i].1).abs() > MOVED).collect();
    if !moved.iter().any(|&m| m) {
        lay.pos = auto;
        return;
    }
    // 1. clear unpinned nodes out of the way of moved ones
    for _ in 0..30 {
        let mut changed = false;
        for i in 0..n {
            if pinned[i] {
                continue;
            }
            for j in 0..n {
                if j == i || !moved[j] {
                    continue;
                }
                let (a, b) = (Rect::of(lay.pos[i], &nodes[i]), Rect::of(lay.pos[j], &nodes[j]));
                let dx = a.x1.min(b.x1) - a.x0.max(b.x0) + GAP;
                let dy = a.y1.min(b.y1) - a.y0.max(b.y0) + GAP;
                if dx > 0.0 && dy > 0.0 {
                    if dx < dy {
                        lay.pos[i].0 += if a.cx() >= b.cx() { dx } else { -dx };
                    } else {
                        lay.pos[i].1 += if a.cy() >= b.cy() { dy } else { -dy };
                    }
                    changed = true;
                }
            }
            if (lay.pos[i].0 - auto[i].0).abs() + (lay.pos[i].1 - auto[i].1).abs() > MOVED {
                moved[i] = true;
            }
        }
        if !changed {
            break;
        }
    }

    // 2. routes
    let boxes: Vec<Rect> = (0..n).map(|i| Rect::of(lay.pos[i], &nodes[i])).collect();
    let mut lanes: HashMap<(usize, usize), usize> = HashMap::new();
    // the straight runs already drawn, so a new route keeps off them
    let mut taken: Vec<(Pt, Pt)> = vec![];
    for (k, e) in edges.iter().enumerate() {
        let r = &lay.routes[k];
        let stays = r.len() >= 2 && e.from < n && e.to < n && !moved[e.from] && !moved[e.to] && !(0..n).any(|v| v != e.from && v != e.to && route_hits(r, boxes[v], 1.0));
        if stays {
            taken.extend(r.windows(2).map(|w| (w[0], w[1])));
        }
    }
    for (k, e) in edges.iter().enumerate() {
        if e.from >= n || e.to >= n {
            continue;
        }
        let lane = {
            let c = lanes.entry((e.from.min(e.to), e.from.max(e.to))).or_insert(0);
            *c += 1;
            *c - 1
        };
        let route = &mut lay.routes[k];
        if route.len() < 2 {
            continue;
        }
        if e.from == e.to {
            if moved[e.from] {
                let (dx, dy) = (lay.pos[e.from].0 - auto[e.from].0, lay.pos[e.from].1 - auto[e.from].1);
                for q in route.iter_mut() {
                    *q = (q.0 + dx, q.1 + dy);
                }
                if let Some(l) = lay.labels[k].as_mut() {
                    *l = (l.0 + dx, l.1 + dy);
                }
            }
            continue;
        }
        let through = (0..n).any(|v| v != e.from && v != e.to && route_hits(route, boxes[v], 1.0));
        if !(moved[e.from] || moved[e.to] || through) {
            continue;
        }
        let obstacles: Vec<Rect> = (0..n).filter(|&v| v != e.from && v != e.to).map(|v| boxes[v]).collect();
        let r = route_between(boxes[e.from], boxes[e.to], &obstacles, &taken, lane, vertical);
        if let (Some((w, h)), Some(l)) = (e.label, lay.labels.get_mut(k)) {
            let m = label_spot(&r, (w, h), &taken, &boxes);
            *l = Some((m.0 - w * 0.5, m.1 - h * 0.5));
        }
        taken.extend(r.windows(2).map(|w| (w[0], w[1])));
        *route = r;
    }

    // 3. subgraphs around their members
    let nc = clusters.len();
    if nc > 0 {
        let mut state = vec![0u8; nc];
        let mut rects: Vec<Option<(Rect, bool)>> = vec![None; nc];
        for c in 0..nc {
            fit_cluster(c, clusters, &boxes, &moved, &mut state, &mut rects);
        }
        for c in 0..nc {
            if let Some((r, true)) = rects[c] {
                lay.clusters[c] = (r.x0, r.y0, r.x1 - r.x0, r.y1 - r.y0);
            }
        }
    }

    // 4. canvas
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut grow = |x: f32, y: f32| {
        x0 = x0.min(x);
        y0 = y0.min(y);
        x1 = x1.max(x);
        y1 = y1.max(y);
    };
    for r in &boxes {
        grow(r.x0, r.y0);
        grow(r.x1, r.y1);
    }
    for r in &lay.routes {
        for q in r {
            grow(q.0, q.1);
        }
    }
    for (k, l) in lay.labels.iter().enumerate() {
        if let (Some((x, y)), Some((w, h))) = (l, edges[k].label) {
            grow(*x, *y);
            grow(x + w, y + h);
        }
    }
    for &(x, y, w, h) in &lay.clusters {
        grow(x, y);
        grow(x + w, y + h);
    }
    if !x0.is_finite() {
        return;
    }
    let (sx, sy) = (if x0 < 0.0 { -x0 } else { 0.0 }, if y0 < 0.0 { -y0 } else { 0.0 });
    if sx != 0.0 || sy != 0.0 {
        for q in lay.pos.iter_mut() {
            *q = (q.0 + sx, q.1 + sy);
        }
        for r in lay.routes.iter_mut() {
            for q in r.iter_mut() {
                *q = (q.0 + sx, q.1 + sy);
            }
        }
        for l in lay.labels.iter_mut().flatten() {
            *l = (l.0 + sx, l.1 + sy);
        }
        for c in lay.clusters.iter_mut() {
            c.0 += sx;
            c.1 += sy;
        }
    }
    lay.size = (x1 + sx, y1 + sy);
}

/// the rectangle of cluster `c` around its members; the flag says whether it has to be redrawn
fn fit_cluster(c: usize, cl: &[Cluster], boxes: &[Rect], moved: &[bool], state: &mut [u8], out: &mut [Option<(Rect, bool)>]) -> Option<(Rect, bool)> {
    if state[c] == 2 {
        return out[c];
    }
    if state[c] == 1 {
        return None; // a cycle of subgraphs: cut it here
    }
    state[c] = 1;
    let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
    let mut dirty = false;
    for &v in &cl[c].nodes {
        if let Some(r) = boxes.get(v) {
            x0 = x0.min(r.x0);
            y0 = y0.min(r.y0);
            x1 = x1.max(r.x1);
            y1 = y1.max(r.y1);
            dirty |= moved[v];
        }
    }
    for &d in &cl[c].children {
        if d < cl.len() && d != c {
            if let Some((r, dd)) = fit_cluster(d, cl, boxes, moved, state, out) {
                x0 = x0.min(r.x0);
                y0 = y0.min(r.y0);
                x1 = x1.max(r.x1);
                y1 = y1.max(r.y1);
                dirty |= dd;
            }
        }
    }
    state[c] = 2;
    if !x0.is_finite() {
        return None;
    }
    let (pad, (tw, th)) = (cl[c].pad, cl[c].title);
    let mut r = Rect { x0: x0 - pad, y0: y0 - pad - th, x1: x1 + pad, y1: y1 + pad };
    let short = tw + 2.0 * pad - (r.x1 - r.x0);
    if short > 0.0 {
        r.x0 -= short * 0.5;
        r.x1 += short * 0.5;
    }
    out[c] = Some((r, dirty));
    out[c]
}

/// the point half way along the polyline
pub fn midpoint(route: &[Pt]) -> Pt {
    let total: f32 = route.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
    let mut left = total * 0.5;
    for w in route.windows(2) {
        let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
        if left <= l && l > 0.0 {
            let t = left / l;
            return (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
        }
        left -= l;
    }
    route.last().copied().unwrap_or((0.0, 0.0))
}

/// Where a label goes: the middle of the longest straight run of the route whose label box is
/// clear of every box and every line already drawn; the longest run when none is.
fn label_spot(route: &[Pt], (w, h): (f32, f32), taken: &[(Pt, Pt)], boxes: &[Rect]) -> Pt {
    let mut runs: Vec<(Pt, Pt)> = route.windows(2).map(|w| (w[0], w[1])).collect();
    runs.sort_by(|p, q| (q.1 .0 - q.0 .0).hypot(q.1 .1 - q.0 .1).total_cmp(&(p.1 .0 - p.0 .0).hypot(p.1 .1 - p.0 .1)));
    let spots: Vec<Pt> = runs.iter().map(|r| ((r.0 .0 + r.1 .0) * 0.5, (r.0 .1 + r.1 .1) * 0.5)).collect();
    let clear = |c: Pt| {
        let r = Rect { x0: c.0 - w * 0.5 - 2.0, y0: c.1 - h * 0.5 - 2.0, x1: c.0 + w * 0.5 + 2.0, y1: c.1 + h * 0.5 + 2.0 };
        !boxes.iter().any(|b| r.x0 < b.x1 && r.x1 > b.x0 && r.y0 < b.y1 && r.y1 > b.y0) && !taken.iter().any(|&(p, q)| seg_hits(p, q, r, 0.0))
    };
    spots.iter().copied().find(|&c| clear(c)).or(spots.first().copied()).unwrap_or_else(|| midpoint(route))
}

/// the point where the straight way from `inside` (in `r`) to `outside` leaves `r`
fn leave(r: Rect, inside: Pt, outside: Pt) -> Pt {
    let (dx, dy) = (outside.0 - inside.0, outside.1 - inside.1);
    let tx = if dx > 1e-9 { (r.x1 - inside.0) / dx } else if dx < -1e-9 { (r.x0 - inside.0) / dx } else { f32::INFINITY };
    let ty = if dy > 1e-9 { (r.y1 - inside.1) / dy } else if dy < -1e-9 { (r.y0 - inside.1) / dy } else { f32::INFINITY };
    let t = tx.min(ty).clamp(0.0, 1.0);
    (inside.0 + dx * t, inside.1 + dy * t)
}

fn lane_offset(lane: usize) -> f32 {
    let k = lane.div_ceil(2) as f32 * LANE;
    if lane % 2 == 1 { k } else { -k }
}

/// An orthogonal route from box `a` to box `b` that keeps `MARGIN` from every obstacle: the
/// cheapest path (length plus a charge per bend) over the grid made by the obstacles' padded
/// sides and the two boxes' centre lines. It leaves and enters the boxes along the flow axis
/// (`vertical`: up and down), as the layout's own routes do. Falls back to the straight line between the boxes.
pub fn route_between(a: Rect, b: Rect, obstacles: &[Rect], taken: &[(Pt, Pt)], lane: usize, vertical: bool) -> Vec<Pt> {
    let off = lane_offset(lane);
    let clampc = |r: Rect| (r.cx() + off.clamp(-(r.x1 - r.x0) * 0.5 + 3.0, (r.x1 - r.x0) * 0.5 - 3.0), r.cy() + off.clamp(-(r.y1 - r.y0) * 0.5 + 3.0, (r.y1 - r.y0) * 0.5 - 3.0));
    let (sa, sb) = (clampc(a), clampc(b));
    let straight = || {
        let (p, q) = (leave(a, sa, sb), leave(b, sb, sa));
        vec![p, q]
    };
    let pad: Vec<Rect> = obstacles.iter().map(|o| Rect { x0: o.x0 - MARGIN, y0: o.y0 - MARGIN, x1: o.x1 + MARGIN, y1: o.y1 + MARGIN }).collect();
    let mut xs = vec![sa.0, sb.0];
    let mut ys = vec![sa.1, sb.1];
    for o in &pad {
        xs.extend([o.x0, o.x1]);
        ys.extend([o.y0, o.y1]);
    }
    // room to turn beside and beyond the two boxes
    for r in [a, b] {
        xs.extend([r.x0 - MARGIN, r.x1 + MARGIN]);
        ys.extend([r.y0 - MARGIN, r.y1 + MARGIN]);
        // side lanes, so edges that share a box need not share a line
        for k in [-1.0, 1.0] {
            let (lx, ly) = (r.cx() + k * LANE, r.cy() + k * LANE);
            if lx > r.x0 + 2.0 && lx < r.x1 - 2.0 {
                xs.push(lx);
            }
            if ly > r.y0 + 2.0 && ly < r.y1 - 2.0 {
                ys.push(ly);
            }
        }
    }
    let dedup = |v: &mut Vec<f32>| {
        v.retain(|x| x.is_finite());
        v.sort_by(|p, q| p.total_cmp(q));
        v.dedup_by(|p, q| (*p - *q).abs() < 0.01);
    };
    dedup(&mut xs);
    dedup(&mut ys);
    let (nx, ny) = (xs.len(), ys.len());
    if nx * ny > MAX_GRID || nx < 2 && ny < 2 {
        return straight();
    }
    let ix = |x: f32| xs.iter().position(|&v| (v - x).abs() < 0.01).unwrap_or(0);
    let iy = |y: f32| ys.iter().position(|&v| (v - y).abs() < 0.01).unwrap_or(0);
    // blocked[v]: vertex inside an obstacle; hb[v]: the segment from v to its right neighbour is;
    // vb[v]: the one to its lower neighbour is
    let id = |i: usize, j: usize| j * nx + i;
    let mut blocked = vec![false; nx * ny];
    let mut hb = vec![false; nx * ny];
    let mut vb = vec![false; nx * ny];
    for o in &pad {
        let (i0, i1, j0, j1) = (ix(o.x0), ix(o.x1), iy(o.y0), iy(o.y1));
        for j in j0..=j1 {
            let inside_y = j > j0 && j < j1;
            for i in i0..=i1 {
                let inside_x = i > i0 && i < i1;
                if inside_x && inside_y {
                    blocked[id(i, j)] = true;
                }
                if inside_y && i < i1 {
                    hb[id(i, j)] = true;
                }
                if inside_x && j < j1 {
                    vb[id(i, j)] = true;
                }
            }
        }
    }
    // grid segments that run along a line already drawn cost extra (to keep apart)
    let (mut ht, mut vt) = (vec![false; nx * ny], vec![false; nx * ny]);
    for &(p, q) in taken {
        let find = |v: &[f32], x: f32| v.binary_search_by(|c| c.total_cmp(&x)).ok().or_else(|| {
            let i = v.partition_point(|&c| c < x - 0.01);
            (i < v.len() && (v[i] - x).abs() < 0.01).then_some(i)
        });
        if (p.1 - q.1).abs() < 0.01 {
            if let Some(j) = find(&ys, p.1) {
                let (lo, hi) = (p.0.min(q.0), p.0.max(q.0));
                for i in xs.partition_point(|&c| c < lo - 0.01)..xs.partition_point(|&c| c < hi - 0.01) {
                    ht[id(i, j)] = true;
                }
            }
        } else if (p.0 - q.0).abs() < 0.01 {
            if let Some(i) = find(&xs, p.0) {
                let (lo, hi) = (p.1.min(q.1), p.1.max(q.1));
                for j in ys.partition_point(|&c| c < lo - 0.01)..ys.partition_point(|&c| c < hi - 0.01) {
                    vt[id(i, j)] = true;
                }
            }
        }
    }
    let (start, goal) = (id(ix(sa.0), iy(sa.1)), id(ix(sb.0), iy(sb.1)));
    blocked[start] = false;
    blocked[goal] = false;
    let (gx, gy) = (xs[goal % nx], ys[goal / nx]);
    // states: vertex * 5 + direction (0 right, 1 left, 2 down, 3 up, 4 none)
    let mut best = vec![f32::INFINITY; nx * ny * 5];
    let mut prev = vec![u32::MAX; nx * ny * 5];
    let mut heap: BinaryHeap<Reverse<(u32, u32)>> = BinaryHeap::new();
    let h = |v: usize| (xs[v % nx] - gx).abs() + (ys[v / nx] - gy).abs();
    best[start * 5 + 4] = 0.0;
    heap.push(Reverse((h(start).to_bits(), (start * 5 + 4) as u32)));
    let mut found = None;
    while let Some(Reverse((_, s))) = heap.pop() {
        let (v, d) = (s as usize / 5, s as usize % 5);
        let g = best[s as usize];
        let along = |d: usize| if vertical { d >= 2 } else { d < 2 };
        if v == goal && along(d) {
            found = Some(s as usize);
            break;
        }
        let (i, j) = (v % nx, v / nx);
        // (direction, neighbour, segment blocked, segment already drawn)
        let nbrs: [(usize, Option<usize>, bool, bool); 4] = [
            (0, (i + 1 < nx).then(|| id(i + 1, j)), i + 1 < nx && hb[v], ht[v]),
            (1, (i > 0).then(|| id(i - 1, j)), i > 0 && hb[id(i - 1, j)], i > 0 && ht[id(i - 1, j)]),
            (2, (j + 1 < ny).then(|| id(i, j + 1)), j + 1 < ny && vb[v], vt[v]),
            (3, (j > 0).then(|| id(i, j - 1)), j > 0 && vb[id(i, j - 1)], j > 0 && vt[id(i, j - 1)]),
        ];
        for (nd, w, seg_blocked, drawn) in nbrs {
            let Some(w) = w else { continue };
            if seg_blocked || blocked[w] {
                continue;
            }
            // out of the first box and into the second along the flow axis, with no turn inside
            if d == 4 && !along(nd) {
                continue;
            }
            if d != 4 && d != nd && (a.contains((xs[i], ys[j])) || b.contains((xs[i], ys[j]))) {
                continue;
            }
            let len = ((xs[w % nx] - xs[i]).abs() + (ys[w / nx] - ys[j]).abs()) * if drawn { 4.0 } else { 1.0 };
            let bend = if d != 4 && d != nd { 40.0 } else { 0.0 };
            let ng = g + len + bend;
            let ns = w * 5 + nd;
            if ng < best[ns] {
                best[ns] = ng;
                prev[ns] = s;
                heap.push(Reverse(((ng + h(w)).to_bits(), ns as u32)));
            }
        }
    }
    let Some(mut s) = found else { return straight() };
    let mut path: Vec<Pt> = vec![];
    loop {
        let v = s / 5;
        path.push((xs[v % nx], ys[v / nx]));
        if prev[s] == u32::MAX {
            break;
        }
        s = prev[s] as usize;
    }
    path.reverse();
    // out of the first box and into the second at their borders
    let last_in_a = path.iter().rposition(|&q| a.contains(q)).unwrap_or(0);
    let first_in_b = path.iter().position(|&q| b.contains(q)).unwrap_or(path.len() - 1);
    if last_in_a + 1 >= path.len() || first_in_b == 0 || last_in_a >= first_in_b {
        return straight();
    }
    let mut out = vec![leave(a, path[last_in_a], path[last_in_a + 1])];
    out.extend_from_slice(&path[last_in_a + 1..first_in_b]);
    out.push(leave(b, path[first_in_b], path[first_in_b - 1]));
    // drop collinear and repeated points
    let mut clean: Vec<Pt> = vec![];
    for q in out {
        if clean.last().is_some_and(|l| (l.0 - q.0).abs() < 0.01 && (l.1 - q.1).abs() < 0.01) {
            continue;
        }
        while clean.len() >= 2 {
            let (p0, p1) = (clean[clean.len() - 2], clean[clean.len() - 1]);
            if ((p1.0 - p0.0) * (q.1 - p1.1) - (p1.1 - p0.1) * (q.0 - p1.0)).abs() < 1e-3 {
                clean.pop();
            } else {
                break;
            }
        }
        clean.push(q);
    }
    if clean.len() < 2 { straight() } else { clean }
}
