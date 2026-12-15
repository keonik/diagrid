//! The orthogonal router of Mermaid 13's `compass` layout engine (`core/src/layout/compass/route.ts`):
//! each end leaves along its side's normal, straight when the ends face and are in line, one bend
//! when the sides are perpendicular and the corner is ahead of both, a turn midway when they
//! face but are offset, and otherwise a detour between or around the two boxes. Runs that would
//! cross another node or run along another edge slide off it.

use std::collections::HashMap;

pub(crate) const GAP: f64 = 60.0;
pub(crate) const STUB: f64 = 12.0;
pub(crate) const LABEL_CLEAR: f64 = 4.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Rect {
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Port {
    pub x: f64,
    pub y: f64,
    pub dx: f64,
    pub dy: f64,
    pub r: Rect,
}

pub(crate) fn rect_hits(a: &Rect, b: &Rect) -> bool {
    a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1
}

/// the same keys as the grid's cell map
pub(crate) fn bucket_key(cx: i64, cy: i64) -> i64 {
    const OFFSET: i64 = 1 << 25;
    const SPAN: i64 = 1 << 26;
    (cx + OFFSET) * SPAN + cy + OFFSET
}

/// Rects bucketed by a uniform grid of `cell`-sized squares, so asking what a small rect hits
/// looks at the few rects near it rather than at all of them. Each rect has an owner (an edge or
/// node index, or `usize::MAX`) that a query may skip.
pub(crate) struct Space {
    cell: f64,
    pub rects: Vec<Rect>,
    owners: Vec<usize>,
    buckets: HashMap<i64, Vec<u32>, crate::architecture::grid::FxBuild>,
}


impl Space {
    pub fn new(cell: f64) -> Self {
        Space { cell: if cell > 0.0 && cell.is_finite() { cell } else { 1.0 }, rects: vec![], owners: vec![], buckets: HashMap::default() }
    }

    fn span(&self, r: &Rect) -> (i64, i64, i64, i64) {
        let c = self.cell;
        ((r.x0 / c).floor() as i64, (r.y0 / c).floor() as i64, (r.x1 / c).floor() as i64, (r.y1 / c).floor() as i64)
    }

    pub fn add(&mut self, r: Rect, owner: usize) {
        let k = self.rects.len() as u32;
        self.rects.push(r);
        self.owners.push(owner);
        let (cx0, cy0, cx1, cy1) = self.span(&r);
        for cx in cx0..=cx1 {
            for cy in cy0..=cy1 {
                self.buckets.entry(bucket_key(cx, cy)).or_default().push(k);
            }
        }
    }

    /// The first-added rect `r` overlaps, other than those `skip` says to skip (given the owner
    /// and the rect).
    pub fn hit(&self, r: &Rect, skip: &dyn Fn(usize, &Rect) -> bool) -> Option<Rect> {
        let mut best: Option<u32> = None;
        let (cx0, cy0, cx1, cy1) = self.span(r);
        for cx in cx0..=cx1 {
            for cy in cy0..=cy1 {
                let Some(list) = self.buckets.get(&bucket_key(cx, cy)) else { continue };
                for &k in list {
                    // a bucket lists its rects in the order they were added
                    if best.is_some_and(|b| k >= b) {
                        break;
                    }
                    let rect = &self.rects[k as usize];
                    if rect_hits(rect, r) && !skip(self.owners[k as usize], rect) {
                        best = Some(k);
                    }
                }
            }
        }
        best.map(|k| self.rects[k as usize])
    }
}

/// what blocks a run of a route with box `r`
pub(crate) type Blocked<'a> = &'a dyn Fn(&Rect) -> Option<Rect>;

/// Perpendicular sides: one bend when the corner is ahead of both ends, else out and back.
fn turn(s: &Port, e: &Port) -> Vec<f64> {
    let cx = if s.dx != 0.0 { e.x } else { s.x };
    let cy = if s.dx != 0.0 { s.y } else { e.y };
    if (cx - s.x) * s.dx + (cy - s.y) * s.dy > 0.0 && (cx - e.x) * e.dx + (cy - e.y) * e.dy > 0.0 {
        return vec![s.x, s.y, cx, cy, e.x, e.y];
    }
    let (s1x, s1y) = (s.x + s.dx * STUB, s.y + s.dy * STUB);
    let (e1x, e1y) = (e.x + e.dx * STUB, e.y + e.dy * STUB);
    if s.dx != 0.0 {
        vec![s.x, s.y, s1x, s1y, s1x, e1y, e1x, e1y, e.x, e.y]
    } else {
        vec![s.x, s.y, s1x, s1y, e1x, s1y, e1x, e1y, e.x, e.y]
    }
}

/// Facing sides with the target ahead: straight, or a turn midway between the two boxes.
fn facing(s: &Port, e: &Port, offset: f64) -> Vec<f64> {
    if offset.abs() < 0.5 {
        return vec![s.x, s.y, e.x, e.y];
    }
    if s.dx != 0.0 {
        let lo = if s.dx > 0.0 { s.r.x1 } else { e.r.x1 };
        let hi = if s.dx > 0.0 { e.r.x0 } else { s.r.x0 };
        let mx = if lo < hi { (lo + hi) / 2.0 } else { (s.x + e.x) / 2.0 };
        return vec![s.x, s.y, mx, s.y, mx, e.y, e.x, e.y];
    }
    let lo = if s.dy > 0.0 { s.r.y1 } else { e.r.y1 };
    let hi = if s.dy > 0.0 { e.r.y0 } else { s.r.y0 };
    let my = if lo < hi { (lo + hi) / 2.0 } else { (s.y + e.y) / 2.0 };
    vec![s.x, s.y, s.x, my, e.x, my, e.x, e.y]
}

/// Like sides, offset: out past the further end and back.
fn alike(s: &Port, e: &Port) -> Vec<f64> {
    if s.dx != 0.0 {
        let x = if s.dx > 0.0 { s.x.max(e.x) + STUB } else { s.x.min(e.x) - STUB };
        return vec![s.x, s.y, x, s.y, x, e.y, e.x, e.y];
    }
    let y = if s.dy > 0.0 { s.y.max(e.y) + STUB } else { s.y.min(e.y) - STUB };
    vec![s.x, s.y, s.x, y, e.x, y, e.x, e.y]
}

/// A lane between two boxes along one axis, or past both when they overlap on it.
fn lane(a0: f64, a1: f64, b0: f64, b1: f64) -> f64 {
    if a1 + STUB <= b0 {
        return (a1 + b0) / 2.0;
    }
    if b1 + STUB <= a0 {
        return (b1 + a0) / 2.0;
    }
    a1.max(b1) + STUB
}

/// The straight way is blocked by one of the two nodes: go between them, or around both.
fn around(s: &Port, e: &Port) -> Vec<f64> {
    let (s1x, s1y) = (s.x + s.dx * STUB, s.y + s.dy * STUB);
    let (e1x, e1y) = (e.x + e.dx * STUB, e.y + e.dy * STUB);
    if s.dx != 0.0 {
        let y = lane(s.r.y0, s.r.y1, e.r.y0, e.r.y1);
        return vec![s.x, s.y, s1x, s.y, s1x, y, e1x, y, e1x, e.y, e.x, e.y];
    }
    let x = lane(s.r.x0, s.r.x1, e.r.x0, e.r.x1);
    vec![s.x, s.y, s.x, s1y, x, s1y, x, e1y, e.x, e1y, e.x, e.y]
}

/// An orthogonal route from one port to another, each left along its side's normal.
pub(crate) fn route(s: &Port, e: &Port) -> Vec<f64> {
    if s.dx * e.dx + s.dy * e.dy == 0.0 {
        return turn(s, e);
    }
    let offset = if s.dx != 0.0 { e.y - s.y } else { e.x - s.x };
    if s.dx == -e.dx && s.dy == -e.dy {
        if (e.x - s.x) * s.dx + (e.y - s.y) * s.dy > 0.0 {
            return facing(s, e, offset);
        }
    } else if offset.abs() >= 1.0 {
        return alike(s, e);
    }
    around(s, e)
}

/// Drops repeated points and joins runs that continue in a straight line.
pub(crate) fn simplify(p: &[f64]) -> Vec<f64> {
    let mut out = vec![p[0], p[1]];
    let mut i = 2;
    while i < p.len() {
        let (x, y) = (p[i], p[i + 1]);
        let n = out.len();
        let same_x = (x - out[n - 2]).abs() < 0.01;
        let same_y = (y - out[n - 1]).abs() < 0.01;
        i += 2;
        if same_x && same_y {
            continue;
        }
        if n >= 4 && ((same_x && (out[n - 4] - out[n - 2]).abs() < 0.01) || (same_y && (out[n - 3] - out[n - 1]).abs() < 0.01)) {
            out[n - 2] = x;
            out[n - 1] = y;
        } else {
            out.push(x);
            out.push(y);
        }
    }
    out
}

fn away(v: f64, lo: f64, hi: f64) -> f64 {
    if v >= (lo + hi) / 2.0 { 1.0 } else { -1.0 }
}

/// Where a `w` x `h` label centred at `at` sits clear of every node: `at` itself when it is
/// clear, else the first clear spot at the middle, quarters or eighths of a run (longest run
/// first), on the line or beside it, else `at` pushed across its run past each node it lands on.
pub(crate) fn clear_spot(points: &[f64], at: (f64, f64), size: (f64, f64), upright: bool, nodes: &Space) -> (f64, f64) {
    let (w, h) = size;
    let none = |_: usize, _: &Rect| false;
    let hit = |p: (f64, f64)| nodes.hit(&Rect { x0: p.0 - w / 2.0, y0: p.1 - h / 2.0, x1: p.0 + w / 2.0, y1: p.1 + h / 2.0 }, &none);
    if hit(at).is_none() {
        return at;
    }
    let mut runs: Vec<usize> = (0..).step_by(2).take_while(|i| i + 3 < points.len()).collect();
    let length = |i: usize| (points[i] - points[i + 2]).abs() + (points[i + 1] - points[i + 3]).abs();
    runs.sort_by(|&a, &b| length(b).partial_cmp(&length(a)).unwrap_or(std::cmp::Ordering::Equal).then(a.cmp(&b)));
    for &i in &runs {
        if let Some(spot) = run_spot(points, i, size, &hit) {
            return spot;
        }
    }
    let mut p = at;
    let first = hit(p).unwrap();
    let dir = if upright { away(p.0, first.x0, first.x1) } else { away(p.1, first.y0, first.y1) };
    let mut guard = 0;
    while let Some(n) = hit(p) {
        if upright {
            p.0 = if dir > 0.0 { n.x1 + w / 2.0 + LABEL_CLEAR } else { n.x0 - w / 2.0 - LABEL_CLEAR };
        } else {
            p.1 = if dir > 0.0 { n.y1 + h / 2.0 + LABEL_CLEAR } else { n.y0 - h / 2.0 - LABEL_CLEAR };
        }
        guard += 1;
        if guard > 100_000 {
            break;
        }
    }
    p
}

fn run_spot(points: &[f64], i: usize, size: (f64, f64), hit: &dyn Fn((f64, f64)) -> Option<Rect>) -> Option<(f64, f64)> {
    let vertical = (points[i] - points[i + 2]).abs() < 0.01;
    let off = (if vertical { size.0 } else { size.1 }) / 2.0 + LABEL_CLEAR;
    for t in [1.0 / 2.0, 1.0 / 4.0, 3.0 / 4.0, 1.0 / 8.0, 7.0 / 8.0] {
        let px = points[i] + (points[i + 2] - points[i]) * t;
        let py = points[i + 1] + (points[i + 3] - points[i + 1]) * t;
        for side in [0.0, 1.0, -1.0] {
            let p = if vertical { (px + side * off, py) } else { (px, py + side * off) };
            if hit(p).is_none() {
                return Some(p);
            }
        }
    }
    None
}

/// The box a run from point `k` to point `k + 1` of `p` covers.
fn run_box(p: &[f64], k: usize) -> Rect {
    let (x0, x1) = if p[2 * k] < p[2 * k + 2] { (p[2 * k], p[2 * k + 2]) } else { (p[2 * k + 2], p[2 * k]) };
    let (y0, y1) = if p[2 * k + 1] < p[2 * k + 3] { (p[2 * k + 1], p[2 * k + 3]) } else { (p[2 * k + 3], p[2 * k + 1]) };
    Rect { x0, y0, x1, y1 }
}

fn sign(v: f64) -> f64 {
    if v > 0.0 {
        1.0
    } else if v < 0.0 {
        -1.0
    } else {
        0.0
    }
}

/// Which way run `k` of `p` goes along its axis: 1, -1, or 0 when it has no length.
fn run_way(p: &[f64], k: usize) -> f64 {
    sign(p[2 * k + 2] - p[2 * k] + p[2 * k + 3] - p[2 * k + 1])
}

/// Whether run `j` of `q` still goes the way it went in `p`; a run of no length may go any way.
fn kept(p: &[f64], q: &[f64], j: usize) -> bool {
    run_way(p, j) == 0.0 || run_way(q, j) == run_way(p, j)
}

/// `p` with an elbow a stub out of each port whose run is longer than that: the point twice.
fn elbows(p: &[f64]) -> Vec<f64> {
    let mut q = p.to_vec();
    for (i, j) in [(q.len() - 2, q.len() - 4), (0, 2)] {
        let ux = sign(q[j] - q[i]);
        let uy = sign(q[j + 1] - q[i + 1]);
        if (q[j] - q[i]).abs() + (q[j + 1] - q[i + 1]).abs() <= STUB {
            continue;
        }
        let x = q[i] + ux * STUB;
        let y = q[i + 1] + uy * STUB;
        let at = i.max(j);
        q.splice(at..at, [x, y, x, y]);
    }
    q
}

/// Whether no run of `p` is blocked.
pub(crate) fn is_clear(p: &[f64], blocked: Blocked) -> bool {
    for k in 0..p.len() / 2 - 1 {
        if blocked(&run_box(p, k)).is_some() {
            return false;
        }
    }
    true
}

fn detour(p: &[f64], blocked: Blocked, fixes: &[bool]) -> Option<Vec<f64>> {
    if is_clear(p, blocked) {
        return None;
    }
    let mut out = elbows(p);
    let mut moved = false;
    let mut k = 1;
    while k + 3 <= out.len() / 2 {
        if let Some(b) = blocked(&run_box(&out, k)) {
            if let Some(q) = slid(&out, k, b, blocked, fixes) {
                out = q;
                moved = true;
            }
        }
        k += 1;
    }
    moved.then_some(out)
}

/// `p` (simplified) detoured past what `blocked` reports and simplified again, or `p` itself
/// when nothing moved. When `partial`, a detour may leave a run blocked.
pub(crate) fn cleared(p: &[f64], blocked: Blocked, partial: bool) -> Vec<f64> {
    let fixes: &[bool] = if partial { &[true] } else { &[false, true] };
    let Some(moved) = detour(p, blocked, fixes) else { return p.to_vec() };
    let q = simplify(&moved);
    if partial || is_clear(&q, blocked) { q } else { p.to_vec() }
}

/// Whether run boxes `a` and `b` lie on one line and run together along it for longer than a
/// corner, a stub.
pub(crate) fn alongside(a: &Rect, b: &Rect) -> bool {
    let flat = a.y1 - a.y0 < 0.5 && b.y1 - b.y0 < 0.5 && (a.y0 - b.y0).abs() < 0.5;
    let upright = a.x1 - a.x0 < 0.5 && b.x1 - b.x0 < 0.5 && (a.x0 - b.x0).abs() < 0.5;
    if flat {
        return a.x1.min(b.x1) - a.x0.max(b.x0) > STUB;
    }
    upright && a.y1.min(b.y1) - a.y0.max(b.y0) > STUB
}

/// Folds the jog next to `port` (the first point of `p`, or the last when `last`) into the port,
/// in place.
pub(crate) fn fold_jog(p: &mut [f64], port: &Port, last: bool) {
    if p.len() < 6 {
        return;
    }
    let i = if last { p.len() - 2 } else { 0 } as isize;
    let d: isize = if last { -2 } else { 2 };
    let c: isize = if port.dx != 0.0 { 1 } else { 0 };
    let at = |o: isize| p[(i + o) as usize];
    let v = at(2 * d + c);
    let stub_out = (at(d + c) - at(c)).abs() < 0.01;
    let jog_across = (at(2 * d + 1 - c) - at(d + 1 - c)).abs() < 0.01;
    let (lo, hi) = if c == 1 { (port.r.y0, port.r.y1) } else { (port.r.x0, port.r.x1) };
    if !stub_out || !jog_across || v <= lo || v >= hi {
        return;
    }
    p[(i + c) as usize] = v;
    p[(i + d + c) as usize] = v;
}

/// `p` with run `k` slid off the box `b`, or None when no slide keeps it clear.
fn slid(p: &[f64], k: usize, b: Rect, blocked: Blocked, fixes: &[bool]) -> Option<Vec<f64>> {
    let flat = (p[2 * k + 1] - p[2 * k + 3]).abs() < 0.01;
    let at = p[2 * k + usize::from(flat)];
    let past = |r: &Rect, dir: f64, room: f64| -> f64 {
        let (lo, hi) = if flat { (r.y0, r.y1) } else { (r.x0, r.x1) };
        if dir > 0.0 { hi + room } else { lo - room }
    };
    let mut tries: [(f64, f64); 4] = [(1.0, GAP / 2.0), (-1.0, GAP / 2.0), (1.0, STUB), (-1.0, STUB)];
    // stable sort by distance, as JS's sort
    tries.sort_by(|u, v| (past(&b, u.0, u.1) - at).abs().partial_cmp(&(past(&b, v.0, v.1) - at).abs()).unwrap_or(std::cmp::Ordering::Equal));
    for &fix in fixes {
        for &(dir, room) in &tries {
            if let Some(q) = slide_run(p, k, b, blocked, &|r: &Rect| past(r, dir, room), fix) {
                return Some(q);
            }
        }
    }
    None
}

fn slide_run(p: &[f64], k: usize, b: Rect, blocked: Blocked, to: &dyn Fn(&Rect) -> f64, fix: bool) -> Option<Vec<f64>> {
    let c = if (p[2 * k + 1] - p[2 * k + 3]).abs() < 0.01 { 1 } else { 0 };
    let mut q = p.to_vec();
    let mut hit = Some(b);
    let mut guard = 0;
    while let Some(h) = hit {
        let v = to(&h);
        q[2 * k + c] = v;
        q[2 * k + 2 + c] = v;
        hit = blocked(&run_box(&q, k));
        guard += 1;
        if guard > 100_000 {
            return None;
        }
    }
    if !kept(p, &q, k - 1) || !kept(p, &q, k + 1) {
        return None;
    }
    if fix {
        q = slid_neighbours(q, k, blocked);
    }
    [k - 1, k, k + 1].iter().all(|&j| blocked(&run_box(&q, j)).is_none()).then_some(q)
}

fn slid_neighbours(p: Vec<f64>, k: usize, blocked: Blocked) -> Vec<f64> {
    let last = p.len() / 2 - 2;
    let mut q = p;
    for j in [k - 1, k + 1] {
        let on = if j > 0 && j < last { blocked(&run_box(&q, j)) } else { None };
        if let Some(on) = on {
            if let Some(n) = slid(&q, j, on, blocked, &[false]) {
                q = n;
            }
        }
    }
    q
}
