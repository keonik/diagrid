//! Mermaid 13's `compass` layout engine for architecture diagrams (`core/src/layout/compass`):
//! grid placement from the sides each edge names (`grid.rs`), a pixel pass that sizes cells from
//! the measured boxes and edge labels and insets groups for their padding and titles, and an
//! orthogonal router (`route.rs`). Deterministic by construction: no randomness, no clock.
//!
//! Left out because architecture diagrams never use them: edge ends that are groups (an edge to
//! a group id is an error), start and end labels and markers, `titlePosition`.

use super::grid::{BOTTOM, DX, DY, GridEdge, GridInput, LEFT, RIGHT, TOP, place_on_grid};
use super::route::{
    Blocked, Port, Rect, Space, alongside, clear_spot, cleared, fold_jog, is_clear, rect_hits, route, simplify,
};

/// every length the engine uses: Mermaid's `METRICS`
const ICON_SIZE: f64 = 80.0;
const GAP: f64 = 60.0;
const EMPTY_HEIGHT: f64 = 40.0;
const LABEL_GAP_X: f64 = 28.0;
const LABEL_GAP_Y: f64 = 24.0;
const LABEL_PAD: f64 = 8.0;
const LABEL_CLEAR: f64 = 4.0;
const TITLE_GAP: f64 = 12.0;
const TITLE_TOP: f64 = 6.0;
const TITLE_LEFT: f64 = 10.0;
const TITLE_CLEAR: f64 = 6.0;
const TITLE_RIGHT: f64 = 4.0;
const TITLE_ROOM: f64 = 20.0;
const LOOP_PART: f64 = 8.0;
const ROUTE_MARGIN: f64 = 4.0;

pub(crate) struct LNode {
    pub w: f64,
    pub h: f64,
    /// where `left` and `right` ends meet, down from the top
    pub anchor_y: f64,
    /// index of its group, or -1
    pub parent: i32,
}

pub(crate) struct LGroup {
    pub parent: i32,
    pub pad: f64,
    pub title: Option<(f64, f64)>,
}

pub(crate) struct LEdge {
    pub a: usize,
    pub b: usize,
    /// side indexes (`LEFT`, `RIGHT`, `TOP`, `BOTTOM`)
    pub sa: usize,
    pub sb: usize,
    /// an end meets the border of its group
    pub border: (bool, bool),
    pub label: Option<(f64, f64)>,
}

pub(crate) struct LGraph {
    pub nodes: Vec<LNode>,
    pub groups: Vec<LGroup>,
    pub edges: Vec<LEdge>,
    pub hints: Vec<(bool, usize, usize)>,
    pub padding: f64,
}

pub(crate) struct LaidEdge {
    pub points: Vec<(f64, f64)>,
    pub label: Option<(f64, f64)>,
}

pub(crate) struct LaidGroup {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub title: (f64, f64),
}

pub(crate) struct Laid {
    pub width: f64,
    pub height: f64,
    /// each node's box centre and size
    pub nodes: Vec<(f64, f64)>,
    pub node_w: Vec<f64>,
    pub node_h: Vec<f64>,
    pub edges: Vec<LaidEdge>,
    pub groups: Vec<LaidGroup>,
}

/// Maps the grid lines in use to consecutive indexes, so empty rows and columns take no room.
fn rank(mut values: Vec<i32>) -> Vec<i32> {
    values.sort_unstable();
    values.dedup();
    values
}

fn index_of(ranked: &[i32], v: i32) -> usize {
    ranked.binary_search(&v).unwrap_or(0)
}

fn pick(d: f64, lo: f64, mid: f64, hi: f64) -> f64 {
    if d < 0.0 {
        lo
    } else if d > 0.0 {
        hi
    } else {
        mid
    }
}

/// `r` half a pixel bigger each way, so a run with no width or height can meet another
fn wider(r: &Rect) -> Rect {
    Rect { x0: r.x0 - 0.5, y0: r.y0 - 0.5, x1: r.x1 + 0.5, y1: r.y1 + 0.5 }
}

struct Pixels<'a> {
    g: &'a LGraph,
    n: usize,
    gn: usize,
    grid: super::grid::Grid,
    anchor: Vec<f64>,
    col_vals: Vec<i32>,
    row_vals: Vec<i32>,
    col_w: Vec<f64>,
    row_a: Vec<f64>,
    row_d: Vec<f64>,
    row_h: Vec<f64>,
    gap_x: Vec<f64>,
    gap_y: Vec<f64>,
    node_col: Vec<usize>,
    node_row: Vec<usize>,
    c0: Vec<usize>,
    c1: Vec<usize>,
    r0: Vec<usize>,
    r1: Vec<usize>,
    ins_l: Vec<f64>,
    ins_r: Vec<f64>,
    ins_t: Vec<f64>,
    ins_b: Vec<f64>,
    head_w: Vec<f64>,
    head_h: Vec<f64>,
    col_l: Vec<f64>,
    col_r: Vec<f64>,
    row_t: Vec<f64>,
    row_b: Vec<f64>,
    xs: Vec<f64>,
    ys: Vec<f64>,
    node_rects: Vec<Rect>,
    bounds: Rect,
    node_space: Space,
    lines: Space,
    paths: Vec<Vec<f64>>,
    runs: Vec<f64>,
}

impl<'a> Pixels<'a> {
    fn new(g: &'a LGraph) -> Self {
        let n = g.nodes.len();
        let gn = g.groups.len();
        let node_parent: Vec<i32> = g.nodes.iter().map(|x| x.parent).collect();
        let group_parent: Vec<i32> = g.groups.iter().map(|x| x.parent).collect();
        let edges: Vec<GridEdge> = g.edges.iter().map(|e| GridEdge { a: e.a, b: e.b, sa: e.sa, sb: e.sb }).collect();
        let grid = place_on_grid(&GridInput { nodes: n, node_parent: &node_parent, group_parent: &group_parent, edges: &edges, hints: &g.hints });
        let anchor = g.nodes.iter().map(|x| x.h.min(x.anchor_y)).collect();
        Pixels {
            g,
            n,
            gn,
            grid,
            anchor,
            col_vals: vec![],
            row_vals: vec![],
            col_w: vec![],
            row_a: vec![],
            row_d: vec![],
            row_h: vec![],
            gap_x: vec![],
            gap_y: vec![],
            node_col: vec![],
            node_row: vec![],
            c0: vec![],
            c1: vec![],
            r0: vec![],
            r1: vec![],
            ins_l: vec![],
            ins_r: vec![],
            ins_t: vec![],
            ins_b: vec![],
            head_w: vec![],
            head_h: vec![],
            col_l: vec![],
            col_r: vec![],
            row_t: vec![],
            row_b: vec![],
            xs: vec![],
            ys: vec![],
            node_rects: vec![],
            bounds: Rect::default(),
            node_space: Space::new(1.0),
            lines: Space::new(1.0),
            paths: vec![],
            runs: vec![],
        }
    }

    /// Ranks the rows and columns in use and sizes each from the boxes in it.
    fn size_cells(&mut self) {
        let grid = &self.grid;
        let mut col_values: Vec<i32> = grid.col.clone();
        let mut row_values: Vec<i32> = grid.row.clone();
        for gi in 0..self.gn {
            if grid.group_empty[gi] {
                col_values.push(grid.group_col[gi]);
                row_values.push(grid.group_row[gi]);
            }
        }
        self.col_vals = rank(col_values);
        self.row_vals = rank(row_values);
        let (cn, rn) = (self.col_vals.len(), self.row_vals.len());
        self.col_w = vec![0.0; cn];
        self.row_a = vec![0.0; rn];
        self.row_d = vec![0.0; rn];
        self.row_h = vec![0.0; rn];
        self.gap_x = vec![GAP; cn];
        self.gap_y = vec![GAP; rn];
        self.node_col = vec![0; self.n];
        self.node_row = vec![0; self.n];
        for i in 0..self.n {
            let c = index_of(&self.col_vals, grid.col[i]);
            let r = index_of(&self.row_vals, grid.row[i]);
            self.node_col[i] = c;
            self.node_row[i] = r;
            let node = &self.g.nodes[i];
            self.col_w[c] = self.col_w[c].max(node.w);
            self.row_a[r] = self.row_a[r].max(self.anchor[i]);
            self.row_d[r] = self.row_d[r].max(node.h - self.anchor[i]);
        }
        for r in 0..rn {
            self.row_h[r] = self.row_a[r] + self.row_d[r];
        }
        for gi in 0..self.gn {
            if !grid.group_empty[gi] {
                continue;
            }
            let c = index_of(&self.col_vals, grid.group_col[gi]);
            let r = index_of(&self.row_vals, grid.group_row[gi]);
            self.col_w[c] = self.col_w[c].max(ICON_SIZE);
            self.row_h[r] = self.row_h[r].max(EMPTY_HEIGHT);
        }
    }

    /// An edge label needs the gap its edge crosses to be wide enough to hold it.
    fn label_gaps(&mut self) {
        for e in &self.g.edges {
            let Some((lw, lh)) = e.label else { continue };
            if lw == 0.0 {
                continue;
            }
            let (a, b) = (e.a, e.b);
            if self.node_col[a] != self.node_col[b] {
                let c = self.node_col[a].min(self.node_col[b]);
                self.gap_x[c] = self.gap_x[c].max(lw.ceil() + LABEL_GAP_X);
                continue;
            }
            let c = self.node_col[a];
            self.col_w[c] = self.col_w[c].max(2.0 * (lw / 2.0).ceil() + LABEL_PAD);
            if self.node_row[a] != self.node_row[b] {
                let r = self.node_row[a].min(self.node_row[b]);
                self.gap_y[r] = self.gap_y[r].max(lh.ceil() + LABEL_GAP_Y);
            }
        }
    }

    /// Each group's first and last columns and rows.
    fn group_cells(&mut self) {
        let grid = &self.grid;
        for gi in 0..self.gn {
            self.c0.push(index_of(&self.col_vals, grid.group_col[gi]));
            self.c1.push(index_of(&self.col_vals, grid.group_col[gi] + grid.group_cols[gi] - 1));
            self.r0.push(index_of(&self.row_vals, grid.group_row[gi]));
            self.r1.push(index_of(&self.row_vals, grid.group_row[gi] + grid.group_rows[gi] - 1));
        }
    }

    /// Room around each group, kept on the rows and columns at its edges. A group that shares an
    /// edge with a group inside it stands that much further out.
    fn inset_groups(&mut self) {
        let gn = self.gn;
        self.ins_l = vec![0.0; gn];
        self.ins_r = vec![0.0; gn];
        self.ins_t = vec![0.0; gn];
        self.ins_b = vec![0.0; gn];
        self.col_l = vec![0.0; self.col_vals.len()];
        self.col_r = vec![0.0; self.col_vals.len()];
        self.row_t = vec![0.0; self.row_vals.len()];
        self.row_b = vec![0.0; self.row_vals.len()];
        self.head_w = self.g.groups.iter().map(|x| x.title.map_or(0.0, |t| t.0)).collect();
        self.head_h = self.g.groups.iter().map(|x| x.title.map_or(0.0, |t| t.1)).collect();
        for gi in (0..gn).rev() {
            self.inset(gi);
        }
    }

    fn inset(&mut self, gi: usize) {
        let pad = self.g.groups[gi].pad;
        let left = pad + self.ins_l[gi];
        let mut right = pad + self.ins_r[gi];
        let (c0, c1, r0, r1) = (self.c0[gi], self.c1[gi], self.r0[gi], self.r1[gi]);
        let head_h = self.head_h[gi];
        let top = (if head_h > 0.0 { pad.max(head_h + TITLE_GAP) } else { pad }) + self.ins_t[gi];
        let bottom = pad + self.ins_b[gi];
        if self.head_w[gi] > 0.0 {
            let mut inner = left + right;
            for c in c0..=c1 {
                inner += self.col_w[c] + if c < c1 { self.col_r[c] + self.gap_x[c] + self.col_l[c + 1] } else { 0.0 };
            }
            if self.head_w[gi] + TITLE_ROOM > inner {
                right += (self.head_w[gi] + TITLE_ROOM - inner).ceil();
            }
        }
        self.ins_l[gi] = left;
        self.ins_r[gi] = right;
        self.ins_t[gi] = top;
        self.ins_b[gi] = bottom;
        self.col_l[c0] = self.col_l[c0].max(left);
        self.col_r[c1] = self.col_r[c1].max(right);
        self.row_t[r0] = self.row_t[r0].max(top);
        self.row_b[r1] = self.row_b[r1].max(bottom);
        let p = self.g.groups[gi].parent;
        if p < 0 {
            return;
        }
        let p = p as usize;
        if self.c0[p] == c0 {
            self.ins_l[p] = self.ins_l[p].max(left);
        }
        if self.c1[p] == c1 {
            self.ins_r[p] = self.ins_r[p].max(right);
        }
        if self.r0[p] == r0 {
            self.ins_t[p] = self.ins_t[p].max(top);
        }
        if self.r1[p] == r1 {
            self.ins_b[p] = self.ins_b[p].max(bottom);
        }
    }

    /// Each row's and column's position, then each node's box.
    fn position(&mut self) {
        let (cn, rn) = (self.col_w.len(), self.row_h.len());
        self.xs = vec![0.0; cn];
        self.ys = vec![0.0; rn];
        let mut inner_w = 0.0;
        for c in 0..cn {
            self.xs[c] = inner_w + self.col_l[c];
            inner_w = self.xs[c] + self.col_w[c] + self.col_r[c] + if c < cn - 1 { self.gap_x[c] } else { 0.0 };
        }
        let mut inner_h = 0.0;
        for r in 0..rn {
            self.ys[r] = inner_h + self.row_t[r];
            inner_h = self.ys[r] + self.row_h[r] + self.row_b[r] + if r < rn - 1 { self.gap_y[r] } else { 0.0 };
        }
        self.bounds = Rect { x0: 0.0, y0: 0.0, x1: inner_w, y1: inner_h };
        self.node_rects = (0..self.n)
            .map(|i| {
                let n = &self.g.nodes[i];
                let (c, r) = (self.node_col[i], self.node_row[i]);
                let cx = self.xs[c] + self.col_w[c] / 2.0;
                let top = self.ys[r] + self.row_a[r] - self.anchor[i];
                Rect { x0: cx - n.w / 2.0, y0: top, x1: cx + n.w / 2.0, y1: top + n.h }
            })
            .collect();
        let mean: f64 = self.col_w.iter().map(|w| w / cn as f64).sum();
        self.node_space = Space::new(GAP + mean);
        self.lines = Space::new(GAP + mean);
        for (i, r) in self.node_rects.iter().enumerate() {
            self.node_space.add(*r, i);
        }
    }

    fn grow(&mut self, r: &Rect) {
        let b = &mut self.bounds;
        b.x0 = b.x0.min(r.x0);
        b.y0 = b.y0.min(r.y0);
        b.x1 = b.x1.max(r.x1);
        b.y1 = b.y1.max(r.y1);
    }

    fn group_rect(&self, g: usize) -> Rect {
        Rect {
            x0: self.xs[self.c0[g]] - self.ins_l[g],
            y0: self.ys[self.r0[g]] - self.ins_t[g],
            x1: self.xs[self.c1[g]] + self.col_w[self.c1[g]] + self.ins_r[g],
            y1: self.ys[self.r1[g]] + self.row_h[self.r1[g]] + self.ins_b[g],
        }
    }

    /// An end on a node meets its side: `left`/`right` on the anchor line, `top`/`bottom` at the
    /// middle. An end with `border` set meets its group's border instead.
    fn port(&self, end: usize, side: usize, border: bool) -> Port {
        let (dx, dy) = (f64::from(DX[side]), f64::from(DY[side]));
        let pg = self.g.nodes[end].parent;
        let r = if border && pg >= 0 { self.group_rect(pg as usize) } else { self.node_rects[end] };
        let node = self.node_rects[end];
        let mid_y = node.y0 + self.anchor[end];
        let mid_x = (node.x0 + node.x1) / 2.0;
        Port { x: pick(dx, r.x0, mid_x, r.x1), y: pick(dy, r.y0, mid_y, r.y1), dx, dy, r }
    }

    fn route_points(&self, k: usize, s: &Port, e: &Port) -> Vec<f64> {
        let (a, b) = (self.g.edges[k].a, self.g.edges[k].b);
        let at = |i: usize, p: &Port| -> bool {
            let q = &self.paths[i];
            let n = q.len();
            (q[0] == p.x && q[1] == p.y) || (q[n - 2] == p.x && q[n - 1] == p.y)
        };
        let skip_ends = move |o: usize, _: &Rect| o == a || o == b;
        let on_node = |r: &Rect| self.node_space.hit(r, &skip_ends);
        let on_edge = |r: &Rect| {
            self.lines.hit(&wider(r), &|i: usize, run: &Rect| at(i, s) != at(i, e) || !alongside(run, r))
        };
        let either = |r: &Rect| on_node(r).or_else(|| on_edge(r));
        let routed = simplify(&route(s, e));
        let kept = if routed.len() >= 8 { cleared(&routed, &on_node, true) } else { routed.clone() };
        if is_clear(&kept, &either) {
            return kept;
        }
        let apart = cleared(&kept, &either, false);
        if apart == kept {
            return kept;
        }
        let out = self.folded(k, &apart, s, e, &either);
        if routed.len() > 4 || out.len() == 4 { out } else { kept }
    }

    /// `p` with each end of edge `k` moved along its side to take the detour's first jog where
    /// the jog lands on that side, so the route leaves the side straight from there.
    fn folded(&self, k: usize, p: &[f64], s: &Port, e: &Port, blocked: Blocked) -> Vec<f64> {
        if s.dx == e.dx && s.dy == e.dy {
            return p.to_vec();
        }
        let mut q = p.to_vec();
        let edge = &self.g.edges[k];
        fold_jog(&mut q, &self.face(edge.a, s, edge.border.0), false);
        fold_jog(&mut q, &self.face(edge.b, e, edge.border.1), true);
        let out = simplify(&q);
        if is_clear(&out, blocked) { out } else { p.to_vec() }
    }

    /// Port `p` of `end`, bounded to where an end may fold along it: a group's whole border, but
    /// on a node only the square about where its ends meet.
    fn face(&self, end: usize, p: &Port, border: bool) -> Port {
        if border {
            return *p;
        }
        let a = self.anchor[end];
        let mid = (p.r.x0 + p.r.x1) / 2.0;
        let (x0, x1) = (p.r.x0.max(mid - a), p.r.x1.min(mid + a));
        Port { r: Rect { x0, x1, y0: p.r.y0, y1: p.r.y1.min(p.r.y0 + 2.0 * a) }, ..*p }
    }

    fn route_edge(&mut self, k: usize) -> LaidEdge {
        let edge = &self.g.edges[k];
        let (label, border) = (edge.label, edge.border);
        let (a, b, sa, sb) = (edge.a, edge.b, edge.sa, edge.sb);
        let mut s = self.port(a, sa, border.0);
        let mut e = self.port(b, sb, border.1);
        if s.x == e.x && s.y == e.y && s.dx == e.dx {
            // an edge from a side back to the same side: part the two ends so it shows as a loop
            if s.dx != 0.0 {
                s.y = s.r.y0.max(s.y - LOOP_PART);
                e.y = e.r.y1.min(e.y + LOOP_PART);
            } else {
                s.x = s.r.x0.max(s.x - LOOP_PART);
                e.x = e.r.x1.min(e.x + LOOP_PART);
            }
        }
        let mut points = self.route_points(k, &s, &e);
        if points.len() < 4 {
            points.push(e.x);
            points.push(e.y);
        }
        let m = ROUTE_MARGIN;
        for i in (0..points.len()).step_by(2) {
            let (x, y) = (points[i], points[i + 1]);
            self.grow(&Rect { x0: x - m, y0: y - m, x1: x + m, y1: y + m });
        }
        // record the runs of this edge, for later routes to keep clear of
        for i in (0..points.len().saturating_sub(3)).step_by(2) {
            let (x0, x1) = if points[i] < points[i + 2] { (points[i], points[i + 2]) } else { (points[i + 2], points[i]) };
            let (y0, y1) = if points[i + 1] < points[i + 3] { (points[i + 1], points[i + 3]) } else { (points[i + 3], points[i + 1]) };
            self.lines.add(Rect { x0, y0, x1, y1 }, k);
        }
        let laid_points = points.chunks(2).map(|c| (c[0], c[1])).collect();
        let label = self.place_label(label, &points, [&s, &e]);
        self.paths.push(points);
        LaidEdge { points: laid_points, label }
    }

    /// The longest run, and the longest flat one; records the upright runs for group titles.
    fn longest_runs(&mut self, points: &[f64]) -> (usize, i64, f64) {
        let (mut best, mut best_length) = (-1_i64, -1.0);
        let (mut flat, mut flat_length) = (-1_i64, -1.0);
        let mut i = 0;
        while i + 3 < points.len() {
            let horizontal = (points[i + 1] - points[i + 3]).abs() < 0.01;
            let length = (points[i] - points[i + 2]).abs() + (points[i + 1] - points[i + 3]).abs();
            if !horizontal {
                let lo = points[i + 1].min(points[i + 3]);
                self.runs.extend([points[i], lo, points[i + 1].max(points[i + 3])]);
            }
            if length > best_length {
                best = i as i64;
                best_length = length;
            }
            if horizontal && length > flat_length {
                flat = i as i64;
                flat_length = length;
            }
            i += 2;
        }
        (best.max(0) as usize, flat, flat_length)
    }

    fn place_label(&mut self, label: Option<(f64, f64)>, points: &[f64], ends: [&Port; 2]) -> Option<(f64, f64)> {
        let (best, flat, flat_length) = self.longest_runs(points);
        let (lw, lh) = label?;
        let at = if flat_length >= lw + LABEL_PAD { flat as usize } else { best };
        let mut x = (points[at] + points[at + 2]) / 2.0;
        let mut y = (points[at + 1] + points[at + 3]) / 2.0;
        let w = lw + LABEL_PAD;
        let h = lh;
        let upright = (points[at] - points[at + 2]).abs() < 0.01;
        // on a short run next to a node the label would land on the node, so it moves off to the side
        for p in ends {
            if !rect_hits(&p.r, &Rect { x0: x - w / 2.0, y0: y - h / 2.0, x1: x + w / 2.0, y1: y + h / 2.0 }) {
                continue;
            }
            if upright {
                x = if x >= (p.r.x0 + p.r.x1) / 2.0 { p.r.x1 + w / 2.0 + LABEL_CLEAR } else { p.r.x0 - w / 2.0 - LABEL_CLEAR };
            } else {
                y = if y >= (p.r.y0 + p.r.y1) / 2.0 { p.r.y1 + h / 2.0 + LABEL_CLEAR } else { p.r.y0 - h / 2.0 - LABEL_CLEAR };
            }
        }
        let spot = clear_spot(points, (x, y), (w, h), upright, &self.node_space);
        let r = Rect { x0: spot.0 - w / 2.0, y0: spot.1 - h / 2.0, x1: spot.0 + w / 2.0, y1: spot.1 + h / 2.0 };
        self.grow(&r);
        Some(spot)
    }

    /// A group's box and its title's centre: at the left, or after the edges that come down there.
    fn group_box(&mut self, g: usize) -> (Rect, (f64, f64)) {
        let r = self.group_rect(g);
        let (x, y) = (r.x0, r.y0);
        let w = r.x1 - r.x0;
        let head_w = self.head_w[g];
        let depth = self.head_h[g] + TITLE_GAP;
        let (lo, hi) = (y, y + depth);
        let mut crossings: Vec<f64> = Vec::new();
        for t in self.runs.chunks(3) {
            let (rx, from, to) = (t[0], t[1], t[2]);
            if from < hi && to > lo && rx > x && rx < x + w {
                crossings.push(rx);
            }
        }
        crossings.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        crossings.push(x + w - TITLE_RIGHT);
        let mut start = x + TITLE_LEFT;
        for c in crossings {
            if c - TITLE_CLEAR - start >= head_w {
                break;
            }
            start = start.max(c + TITLE_CLEAR);
        }
        if start + head_w > x + w - TITLE_RIGHT {
            start = x + TITLE_LEFT;
        }
        self.grow(&r);
        let drop = TITLE_TOP + self.head_h[g] / 2.0;
        (r, (start + head_w / 2.0, y + drop))
    }

    fn model(mut self) -> Laid {
        let mut edges: Vec<LaidEdge> = Vec::with_capacity(self.g.edges.len());
        for k in 0..self.g.edges.len() {
            let e = self.route_edge(k);
            edges.push(e);
        }
        let boxes: Vec<(Rect, (f64, f64))> = (0..self.gn).map(|g| self.group_box(g)).collect();
        let pad = self.g.padding;
        let ox = pad - self.bounds.x0;
        let oy = pad - self.bounds.y0;
        for e in &mut edges {
            for p in &mut e.points {
                p.0 += ox;
                p.1 += oy;
            }
            if let Some(l) = &mut e.label {
                l.0 += ox;
                l.1 += oy;
            }
        }
        let groups = boxes
            .iter()
            .map(|(r, t)| LaidGroup { x: (r.x0 + r.x1) / 2.0 + ox, y: (r.y0 + r.y1) / 2.0 + oy, w: r.x1 - r.x0, h: r.y1 - r.y0, title: (t.0 + ox, t.1 + oy) })
            .collect();
        let nodes = self.node_rects.iter().map(|r| ((r.x0 + r.x1) / 2.0 + ox, (r.y0 + r.y1) / 2.0 + oy)).collect();
        Laid {
            width: self.bounds.x1 - self.bounds.x0 + 2.0 * pad,
            height: self.bounds.y1 - self.bounds.y0 + 2.0 * pad,
            nodes,
            node_w: self.g.nodes.iter().map(|n| n.w).collect(),
            node_h: self.g.nodes.iter().map(|n| n.h).collect(),
            edges,
            groups,
        }
    }
}

/// Lay the graph out.
pub(crate) fn layout(graph: &LGraph) -> Laid {
    let mut p = Pixels::new(graph);
    p.size_cells();
    p.group_cells();
    p.label_gaps();
    p.inset_groups();
    p.position();
    p.model()
}

/// the side index of `L`, `R`, `T`, `B`
pub(crate) fn side_index(c: char) -> usize {
    match c {
        'L' => LEFT,
        'R' => RIGHT,
        'T' => TOP,
        _ => BOTTOM,
    }
}
