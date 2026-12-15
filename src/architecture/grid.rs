//! Grid placement for the `compass` layout engine (`core/src/layout/compass/grid.ts`). Every node
//! takes a cell, an edge `a:R -- L:b` puts `b` in the cell to the right of `a`, and a group is a
//! solid rectangle of cells, so a group never encloses a node that is not in it. Each container
//! (every group, innermost first, then the diagram) is laid out on its own, and a finished group
//! is placed in its parent as one block. Integer arithmetic only: no randomness, no clock.

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

/// a small multiplicative hasher for the integer keys of the cell maps
#[derive(Default, Clone, Copy)]
pub(crate) struct Fx(u64);

impl Hasher for Fx {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.0 = (self.0.rotate_left(5) ^ u64::from(b)).wrapping_mul(0x517c_c1b7_2722_0a95);
        }
    }
    fn write_i64(&mut self, i: i64) {
        self.0 = (self.0.rotate_left(5) ^ (i as u64)).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
}

pub(crate) type FxBuild = BuildHasherDefault<Fx>;

pub(crate) struct GridInput<'a> {
    pub nodes: usize,
    pub node_parent: &'a [i32],
    pub group_parent: &'a [i32],
    pub edges: &'a [GridEdge],
    /// pairs of nodes in order, `row` placing each to the right of the one before
    pub hints: &'a [(bool, usize, usize)],
}

#[derive(Clone, Copy)]
pub(crate) struct GridEdge {
    pub a: usize,
    pub b: usize,
    pub sa: usize,
    pub sb: usize,
}

pub(crate) struct Grid {
    pub col: Vec<i32>,
    pub row: Vec<i32>,
    pub group_col: Vec<i32>,
    pub group_row: Vec<i32>,
    pub group_cols: Vec<i32>,
    pub group_rows: Vec<i32>,
    pub group_empty: Vec<bool>,
}

pub(crate) const LEFT: usize = 0;
pub(crate) const RIGHT: usize = 1;
pub(crate) const TOP: usize = 2;
pub(crate) const BOTTOM: usize = 3;
pub(crate) const DX: [i32; 4] = [-1, 1, 0, 0];
pub(crate) const DY: [i32; 4] = [0, 0, -1, 1];

const SMALL: i32 = 64;
const OFFSET: i64 = 1 << 25;
const SPAN: i64 = 1 << 26;
const SIZE: i64 = 1 << 24;

fn cell_key(cx: i32, cy: i32) -> i64 {
    (i64::from(cx) + OFFSET) * SPAN + i64::from(cy) + OFFSET
}

fn slide_key(rw: i32, rh: i32, sx: i32, sy: i32) -> i64 {
    ((i64::from(rw) * SIZE + i64::from(rh)) * 3 + i64::from(sx) + 1) * 3 + i64::from(sy) + 1
}

#[derive(Clone, Copy)]
enum Lists {
    Hint,
    Edge,
}

struct Placer {
    n: usize,
    g: usize,
    root: usize,
    parent: Vec<usize>,
    depth: Vec<i32>,
    kids: Vec<Vec<usize>>,
    link_a: Vec<usize>,
    link_b: Vec<usize>,
    side_a: Vec<usize>,
    side_b: Vec<usize>,
    item_a: Vec<usize>,
    item_b: Vec<usize>,
    hint_links: Vec<Vec<usize>>,
    edge_links: Vec<Vec<usize>>,
    x: Vec<i32>,
    y: Vec<i32>,
    w: Vec<i32>,
    h: Vec<i32>,
    placed: Vec<bool>,
    order: Vec<usize>,
    cells: HashMap<i64, usize, FxBuild>,
    large: Vec<usize>,
    reach: HashMap<i64, HashMap<i64, i32, FxBuild>, FxBuild>,
    first: usize,
    hints: usize,
    ax: i32,
    ay: i32,
}

fn sign(v: i32) -> i32 {
    v.signum()
}

impl Placer {
    fn new(input: &GridInput) -> Self {
        let n = input.nodes;
        let g = input.group_parent.len();
        let mut p = Placer {
            n,
            g,
            root: g,
            parent: vec![g; n + g],
            depth: vec![0; g + 1],
            kids: vec![Vec::new(); g + 1],
            link_a: vec![],
            link_b: vec![],
            side_a: vec![],
            side_b: vec![],
            item_a: vec![],
            item_b: vec![],
            hint_links: vec![Vec::new(); n + g],
            edge_links: vec![Vec::new(); n + g],
            x: vec![0; n + g],
            y: vec![0; n + g],
            w: vec![1; n + g],
            h: vec![1; n + g],
            placed: vec![false; n + g],
            order: vec![],
            cells: HashMap::default(),
            large: vec![],
            reach: HashMap::default(),
            first: 0,
            hints: 0,
            ax: 0,
            ay: 0,
        };
        for gi in 0..g {
            let q = input.group_parent[gi];
            if q >= 0 && q as usize != gi {
                p.parent[n + gi] = q as usize;
                p.depth[gi] = p.depth[q as usize] + 1;
            } else {
                p.depth[gi] = 1;
            }
        }
        for i in 0..n {
            let q = input.node_parent[i];
            if q >= 0 {
                p.parent[i] = q as usize;
            }
            let c = p.parent[i];
            p.kids[c].push(i);
        }
        for gi in 0..g {
            let c = p.parent[n + gi];
            p.kids[c].push(n + gi);
        }
        p
    }

    /// The innermost container holding `a` and `b`, and the two of its children they are in.
    fn meet(&self, a: usize, b: usize) -> (usize, usize, usize) {
        let (mut ia, mut ib) = (a, b);
        let (mut ca, mut cb) = (self.parent[a], self.parent[b]);
        while ca != cb {
            if self.depth[ca] >= self.depth[cb] {
                ia = self.n + ca;
                ca = self.parent[ia];
            } else {
                ib = self.n + cb;
                cb = self.parent[ib];
            }
        }
        (ia, ib, ca)
    }

    fn inside(&self, i: usize, c: usize) -> bool {
        let mut p = self.parent[i];
        while p != c && p != self.root {
            p = self.parent[self.n + p];
        }
        p == c
    }

    fn add_link(&mut self, a: usize, b: usize, sa: usize, sb: usize, lists: Lists) {
        if a == b {
            return;
        }
        let (ia, ib, _) = self.meet(a, b);
        let k = self.link_a.len();
        self.link_a.push(a);
        self.link_b.push(b);
        self.side_a.push(sa);
        self.side_b.push(sb);
        self.item_a.push(ia);
        self.item_b.push(ib);
        let l = match lists {
            Lists::Hint => &mut self.hint_links,
            Lists::Edge => &mut self.edge_links,
        };
        l[ia].push(k);
        l[ib].push(k);
    }

    /// sets `ax`, `ay` to `node`'s offset inside `item`, which holds it
    fn anchor(&mut self, node: usize, item: usize) {
        self.ax = 0;
        self.ay = 0;
        let mut cur = node;
        while cur != item {
            self.ax += self.x[cur];
            self.ay += self.y[cur];
            cur = self.n + self.parent[cur];
        }
    }

    fn put(&mut self, item: usize, px: i32, py: i32) {
        self.x[item] = px;
        self.y[item] = py;
        self.placed[item] = true;
        self.order.push(item);
        let (w, h) = (self.w[item], self.h[item]);
        if i64::from(w) * i64::from(h) > i64::from(SMALL) {
            self.large.push(item);
            return;
        }
        for cy in py..py + h {
            for cx in px..px + w {
                self.cells.insert(cell_key(cx, cy), item);
            }
        }
    }

    fn overlaps(&self, item: usize, rx: i32, ry: i32, rw: i32, rh: i32) -> bool {
        self.x[item] < rx + rw && rx < self.x[item] + self.w[item] && self.y[item] < ry + rh && ry < self.y[item] + self.h[item]
    }

    fn collide(&self, rx: i32, ry: i32, rw: i32, rh: i32) -> Option<usize> {
        if i64::from(rw) * i64::from(rh) > i64::from(SMALL) {
            for i in self.first..self.order.len() {
                if self.overlaps(self.order[i], rx, ry, rw, rh) {
                    return Some(self.order[i]);
                }
            }
            return None;
        }
        for cy in ry..ry + rh {
            for cx in rx..rx + rw {
                if let Some(&hit) = self.cells.get(&cell_key(cx, cy)) {
                    return Some(hit);
                }
            }
        }
        self.large.iter().copied().find(|&item| self.overlaps(item, rx, ry, rw, rh))
    }

    /// How far a block must slide along (sx, sy) to be clear. Each step jumps past what it hit,
    /// and the result is kept, because a later block starting from the same place cannot stop
    /// sooner.
    fn slide(&mut self, rx: i32, ry: i32, rw: i32, rh: i32, sx: i32, sy: i32) -> i32 {
        let corner = cell_key(rx, ry);
        let key = slide_key(rw, rh, sx, sy);
        let mut k = self.reach.get(&corner).and_then(|m| m.get(&key)).copied().unwrap_or(0);
        while let Some(hit) = self.collide(rx + k * sx, ry + k * sy, rw, rh) {
            k = if sx > 0 {
                self.x[hit] + self.w[hit] - rx
            } else if sx < 0 {
                rx + rw - self.x[hit]
            } else if sy > 0 {
                self.y[hit] + self.h[hit] - ry
            } else {
                ry + rh - self.y[hit]
            };
        }
        self.reach.entry(corner).or_default().insert(key, k);
        k
    }

    fn follow(&mut self, from: usize, k: usize) {
        let forward = self.item_a[k] == from;
        let to = if forward { self.item_b[k] } else { self.item_a[k] };
        if self.placed[to] {
            return;
        }
        let sp = if forward { self.side_a[k] } else { self.side_b[k] };
        let sq = if forward { self.side_b[k] } else { self.side_a[k] };
        self.anchor(if forward { self.link_a[k] } else { self.link_b[k] }, from);
        let (pax, pay) = (self.ax, self.ay);
        self.anchor(if forward { self.link_b[k] } else { self.link_a[k] }, to);
        let mut dx = DX[sp];
        let mut dy = DY[sp];
        let (mut shift_x, mut shift_y) = (0, 0);
        let facing = DX[sp] + DX[sq] == 0 && DY[sp] + DY[sq] == 0;
        if sp == sq {
            // like sides: the edge loops around, so the nodes stack across the direction it leaves in
            dx = if DX[sp] == 0 { 1 } else { 0 };
            dy = 1 - dx;
        } else if !facing {
            // a bend: one step along the side the edge leaves, one step back from the side it enters
            shift_x = -DX[sq];
            shift_y = -DY[sq];
        }
        let (bx0, by0);
        if dx != 0 {
            bx0 = if dx > 0 { self.x[from] + self.w[from] } else { self.x[from] - self.w[to] };
            by0 = self.y[from] + pay + shift_y - self.ay;
        } else {
            by0 = if dy > 0 { self.y[from] + self.h[from] } else { self.y[from] - self.h[to] };
            bx0 = self.x[from] + pax + shift_x - self.ax;
        }
        let (mut bx, mut by) = (bx0, by0);
        if facing {
            (bx, by) = self.line_up(to, sp, sq, dx, bx, by);
        } else {
            let far = self.slide(bx, by, self.w[to], self.h[to], dx, dy);
            bx += dx * far;
            by += dy * far;
        }
        let (px, py) = if k < self.hints { (bx, by) } else { self.settle(to, from, k, bx, by) };
        self.put(to, px, py);
    }

    /// Where `to` goes when link `k` puts it at (`bx`, `by`) and other placed links into it ask
    /// for another side of their far end: moved by what they ask, then on that way to free cells.
    fn settle(&mut self, to: usize, from: usize, k: usize, bx: i32, by: i32) -> (i32, i32) {
        let Some((nx, ny)) = self.asked(to, from, k, bx, by) else { return (bx, by) };
        let sx = if ny == 0 { sign(nx) } else { 0 };
        let sy = sign(ny);
        let far = self.slide(bx + nx, by + ny, self.w[to], self.h[to], sx, sy);
        let cx = bx + nx + sx * far;
        let cy = by + ny + sy * far;
        let list = self.edge_links[to].clone();
        let fails = list.iter().any(|&j| self.need(j, to, cx, cy, if j == k { None } else { Some(from) }).is_some());
        if fails { (bx, by) } else { (cx, cy) }
    }

    fn asked(&mut self, to: usize, from: usize, k: usize, bx: i32, by: i32) -> Option<(i32, i32)> {
        let (mut nx, mut ny) = (0, 0);
        let list = self.edge_links[to].clone();
        for j in list {
            let need = if j == k { None } else { self.need(j, to, bx, by, Some(from)) };
            let Some(need) = need else { continue };
            if need.0 * nx < 0 || need.1 * ny < 0 {
                return None;
            }
            nx = further(need.0, nx);
            ny = further(need.1, ny);
        }
        if nx == 0 && ny == 0 { None } else { Some((nx, ny)) }
    }

    /// How far `to`, put at (`px`, `py`), must move for link `j` to hold.
    fn need(&mut self, j: usize, to: usize, px: i32, py: i32, skip: Option<usize>) -> Option<(i32, i32)> {
        let to_is_b = self.item_b[j] == to;
        let other = if to_is_b { self.item_a[j] } else { self.item_b[j] };
        let so = if to_is_b { self.side_a[j] } else { self.side_b[j] };
        let st = if to_is_b { self.side_b[j] } else { self.side_a[j] };
        if other == to || Some(other) == skip || !self.placed[other] || so == st {
            return None;
        }
        self.anchor(if to_is_b { self.link_a[j] } else { self.link_b[j] }, other);
        let o = (self.x[other] + self.ax, self.y[other] + self.ay);
        self.anchor(if to_is_b { self.link_b[j] } else { self.link_a[j] }, to);
        shortfall(o, (px + self.ax, py + self.ay), so, st)
    }

    /// Where a node reached through facing sides goes: in line with the middle of the placed
    /// nodes that reach it through the same pair of sides, then moved sideways to the nearer
    /// free place.
    fn line_up(&mut self, to: usize, sp: usize, sq: usize, dx: i32, x0: i32, y0: i32) -> (i32, i32) {
        let (mut bx, mut by) = (x0, y0);
        let list = self.edge_links[to].clone();
        if list.len() > 1 {
            let mut wanted: Vec<i32> = Vec::new();
            for j in list {
                if let Some(at) = self.wanted_at(j, to, sp, sq, dx) {
                    wanted.push(at);
                }
            }
            if wanted.len() > 1 {
                wanted.sort_unstable();
                let mid = wanted[(wanted.len() - 1) >> 1];
                if dx != 0 {
                    by = mid;
                } else {
                    bx = mid;
                }
            }
        }
        let (w, h) = (self.w[to], self.h[to]);
        let px = if dx == 0 { 1 } else { 0 };
        let py = 1 - px;
        let forth = self.slide(bx, by, w, h, px, py);
        let back = if forth == 0 { 0 } else { self.slide(bx, by, w, h, -px, -py) };
        let near = if forth <= back { forth } else { -back };
        (bx + px * near, by + py * near)
    }

    fn wanted_at(&mut self, j: usize, to: usize, sp: usize, sq: usize, dx: i32) -> Option<i32> {
        let to_is_b = self.item_b[j] == to;
        let other = if to_is_b { self.item_a[j] } else { self.item_b[j] };
        if !self.placed[other] || (if to_is_b { self.side_a[j] } else { self.side_b[j] }) != sp || (if to_is_b { self.side_b[j] } else { self.side_a[j] }) != sq {
            return None;
        }
        self.anchor(if to_is_b { self.link_a[j] } else { self.link_b[j] }, other);
        let at = if dx != 0 { self.y[other] + self.ay } else { self.x[other] + self.ax };
        self.anchor(if to_is_b { self.link_b[j] } else { self.link_a[j] }, to);
        Some(at - if dx != 0 { self.ay } else { self.ax })
    }

    /// Places one connected part from `start`: hints as soon as a node is placed, then edges.
    fn grow(&mut self, start: usize) {
        self.cells.clear();
        self.large.clear();
        self.reach.clear();
        self.put(start, 0, 0);
        let mut hint_at = self.first;
        let mut edge_at = self.first;
        let mut link_at = 0;
        loop {
            if hint_at < self.order.len() {
                let from = self.order[hint_at];
                hint_at += 1;
                for idx in 0..self.hint_links[from].len() {
                    let k = self.hint_links[from][idx];
                    self.follow(from, k);
                }
                continue;
            }
            if edge_at >= self.order.len() {
                break;
            }
            let from = self.order[edge_at];
            if link_at >= self.edge_links[from].len() {
                edge_at += 1;
                link_at = 0;
                continue;
            }
            let k = self.edge_links[from][link_at];
            link_at += 1;
            self.follow(from, k);
        }
    }

    fn layout(&mut self, c: usize) {
        let items = self.kids[c].clone();
        if items.is_empty() {
            return;
        }
        self.order.clear();
        let mut starts: Vec<usize> = Vec::new();
        for start in items {
            if self.placed[start] {
                continue;
            }
            self.first = self.order.len();
            starts.push(self.first);
            self.grow(start);
        }
        starts.push(self.order.len());
        let (width, height) = self.pack(&starts);
        if c < self.g {
            self.w[self.n + c] = width;
            self.h[self.n + c] = height;
        }
    }

    /// Unconnected parts go side by side, wrapping into rows that keep the whole roughly square.
    fn pack(&mut self, starts: &[usize]) -> (i32, i32) {
        let count = starts.len() - 1;
        let mut min_x = vec![0; count];
        let mut min_y = vec![0; count];
        let mut part_w = vec![0; count];
        let mut part_h = vec![0; count];
        let mut area: f64 = 0.0;
        let mut widest = 0;
        for p in 0..count {
            let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
            for i in starts[p]..starts[p + 1] {
                let item = self.order[i];
                x0 = x0.min(self.x[item]);
                y0 = y0.min(self.y[item]);
                x1 = x1.max(self.x[item] + self.w[item]);
                y1 = y1.max(self.y[item] + self.h[item]);
            }
            min_x[p] = x0;
            min_y[p] = y0;
            part_w[p] = x1 - x0;
            part_h[p] = y1 - y0;
            area += f64::from(x1 - x0) * f64::from(y1 - y0);
            widest = widest.max(x1 - x0);
        }
        let limit = widest.max((area * 2.0).sqrt().ceil() as i32);
        let (mut cx, mut cy, mut shelf, mut width) = (0, 0, 0, 0);
        for p in 0..count {
            if cx > 0 && cx + part_w[p] > limit {
                cy += shelf;
                cx = 0;
                shelf = 0;
            }
            for i in starts[p]..starts[p + 1] {
                let it = self.order[i];
                self.x[it] = self.x[it] + cx - min_x[p];
                self.y[it] = self.y[it] + cy - min_y[p];
            }
            cx += part_w[p];
            shelf = shelf.max(part_h[p]);
            width = width.max(cx);
        }
        (width, cy + shelf)
    }

    fn result(&self) -> Grid {
        let (n, g, root) = (self.n, self.g, self.root);
        let mut group_col = vec![0; g];
        let mut group_row = vec![0; g];
        let mut group_empty = vec![false; g];
        for gi in 0..g {
            let p = self.parent[n + gi];
            group_col[gi] = self.x[n + gi] + if p == root { 0 } else { group_col[p] };
            group_row[gi] = self.y[n + gi] + if p == root { 0 } else { group_row[p] };
            group_empty[gi] = self.kids[gi].is_empty();
        }
        let mut col = vec![0; n];
        let mut row = vec![0; n];
        for i in 0..n {
            let p = self.parent[i];
            col[i] = self.x[i] + if p == root { 0 } else { group_col[p] };
            row[i] = self.y[i] + if p == root { 0 } else { group_row[p] };
        }
        Grid { col, row, group_col, group_row, group_cols: self.w[n..].to_vec(), group_rows: self.h[n..].to_vec(), group_empty }
    }
}

/// `a` or `b`, whichever is further from 0; `b` on a tie.
fn further(a: i32, b: i32) -> i32 {
    if a.abs() > b.abs() { a } else { b }
}

/// The cell offset `follow` gives the end with side `sq` from the end with side `sp`.
fn offset(sp: usize, sq: usize) -> Option<(i32, i32)> {
    if sp == sq {
        return None;
    }
    if DX[sp] + DX[sq] == 0 && DY[sp] + DY[sq] == 0 {
        return Some((DX[sp], DY[sp]));
    }
    Some((DX[sp] - DX[sq], DY[sp] - DY[sq]))
}

/// How far point `t` must move to lie at least one cell out of side `so` from point `o`, and one
/// cell back out of side `st` from itself; None when it already does.
fn shortfall(o: (i32, i32), t: (i32, i32), so: usize, st: usize) -> Option<(i32, i32)> {
    let (ox, oy) = o;
    let (tx, ty) = t;
    let (mut mx, mut my) = (0, 0);
    for (ux, uy) in [(DX[so], DY[so]), (-DX[st], -DY[st])] {
        if ux != 0 && (tx - ox) * ux < 1 {
            mx = ox + ux - tx;
        }
        if uy != 0 && (ty - oy) * uy < 1 {
            my = oy + uy - ty;
        }
    }
    if mx == 0 && my == 0 { None } else { Some((mx, my)) }
}

/// The sides of a link that moves one cell `dx`, `dy` (signs).
fn step_sides(dx: i32, dy: i32) -> (usize, usize) {
    let sa = if dx != 0 { [LEFT, RIGHT][((dx + 1) >> 1) as usize] } else { [TOP, BOTTOM][((dy + 1) >> 1) as usize] };
    let sb = if dy != 0 { [BOTTOM, TOP][((dy + 1) >> 1) as usize] } else { [RIGHT, LEFT][((dx + 1) >> 1) as usize] };
    (sa, sb)
}

/// A group is placed whole, so of several links from one item outside it to items inside it, only
/// the first one followed used to decide where its members sit. Two ends that one outside item
/// reaches through two sides are linked to each other, in the places those sides ask for, after
/// every edge, so the block is built the way both sides can hold.
fn add_twins(placer: &mut Placer, edges: &[GridEdge]) {
    let mut last: HashMap<usize, (usize, i32, i32)> = HashMap::new();
    for e in edges {
        add_twin(placer, &mut last, e.a, e.sa, e.b, e.sb);
        add_twin(placer, &mut last, e.b, e.sb, e.a, e.sa);
    }
}

fn add_twin(placer: &mut Placer, last: &mut HashMap<usize, (usize, i32, i32)>, o: usize, so: usize, end: usize, se: usize) {
    let Some(off) = offset(so, se) else { return };
    let prev = last.insert(o, (end, off.0, off.1));
    let Some(prev) = prev else { return };
    if prev.0 == end || placer.inside(o, placer.meet(prev.0, end).2) {
        return;
    }
    let dx = sign(off.0 - prev.1);
    let dy = sign(off.1 - prev.2);
    if dx == 0 && dy == 0 {
        return;
    }
    let (sa, sb) = step_sides(dx, dy);
    placer.add_link(prev.0, end, sa, sb, Lists::Edge);
}

pub(crate) fn place_on_grid(input: &GridInput) -> Grid {
    let mut placer = Placer::new(input);
    for &(row, a, b) in input.hints {
        placer.add_link(a, b, if row { RIGHT } else { BOTTOM }, if row { LEFT } else { TOP }, Lists::Hint);
    }
    placer.hints = placer.link_a.len();
    // an edge between two like sides says least about where its ends go, so those come last
    for like in [false, true] {
        for e in input.edges {
            if (e.sa == e.sb) != like {
                continue;
            }
            placer.add_link(e.a, e.b, e.sa, e.sb, Lists::Edge);
        }
    }
    add_twins(&mut placer, input.edges);
    for c in (0..placer.g).rev() {
        placer.layout(c);
    }
    let root = placer.root;
    placer.layout(root);
    placer.result()
}
