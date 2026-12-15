//! d3-sankey 0.12.3's layout, step for step (node depths and heights, the four alignments, six
//! relaxation passes with collision resolution), as Mermaid configures it: node ids, no sorting
//! of nodes or links. Node boxes and link breadths equal d3's, down to the order of every float
//! operation and of every stable sort.
//!
//! Differences from d3, each only where d3 writes NaN: flows are scaled by a power of two first
//! (the scaling is exact, so the boxes are d3's to the bit); when every column's flows sum to 0 the
//! scale `ky` is 0 rather than NaN; a single column has a column step of 0.

use std::cmp::Ordering;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    Left,
    Right,
    Center,
    Justify,
}

pub struct Node {
    /// the larger of the node's in and out flow sums (scaled)
    pub value: f64,
    pub depth: usize,
    pub height: usize,
    pub layer: usize,
    pub x0: f64,
    pub x1: f64,
    pub y0: f64,
    pub y1: f64,
    pub src: Vec<usize>,
    pub tgt: Vec<usize>,
}

pub struct Link {
    pub source: usize,
    pub target: usize,
    pub value: f64,
    pub width: f64,
    pub y0: f64,
    pub y1: f64,
}

pub struct Options {
    pub node_width: f64,
    pub node_padding: f64,
    pub align: Align,
    pub width: f64,
    pub height: f64,
}

pub struct Graph {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    /// the factor the flows were scaled by (a power of two)
    pub scale: f64,
    /// d3's `py`: the padding between the nodes of a column
    #[allow(dead_code)]
    pub padding: f64,
}

const ITERATIONS: usize = 6;
/// `0.99 ** i`, as JavaScript's `Math.pow` gives it (`powi` rounds the last digit differently)
const ALPHA: [f64; ITERATIONS] = [1.0, 0.99, 0.9801, 0.970299, 0.96059601, 0.9509900498999999];
const COLLISION: f64 = 1e-6;

fn flow_scale(flows: impl Iterator<Item = f64>) -> f64 {
    let top = flows.fold(0.0f64, |a, f| if f > a { f } else { a });
    if !(top > 0.0) || !top.is_finite() {
        return 1.0;
    }
    let e = (top.log2().floor() as i32).clamp(-1022, 1023);
    2f64.powi(-e)
}

/// d3-array's `sum`: skips 0 (and so -0) and NaN
fn sum(values: impl Iterator<Item = f64>) -> f64 {
    values.fold(0.0, |s, v| if v != 0.0 && !v.is_nan() { s + v } else { s })
}

fn cmp(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}

struct Layout<'a> {
    nodes: Vec<Node>,
    links: Vec<Link>,
    py: f64,
    y0: f64,
    y1: f64,
    _p: std::marker::PhantomData<&'a ()>,
}

impl Layout<'_> {
    /// ascendingTargetBreadth: by the target's `y0`, then the link's index
    fn by_target(&self, a: usize, b: usize) -> Ordering {
        cmp(self.nodes[self.links[a].target].y0, self.nodes[self.links[b].target].y0).then(a.cmp(&b))
    }

    fn by_source(&self, a: usize, b: usize) -> Ordering {
        cmp(self.nodes[self.links[a].source].y0, self.nodes[self.links[b].source].y0).then(a.cmp(&b))
    }

    fn sort_src(&mut self, n: usize) {
        let mut v = std::mem::take(&mut self.nodes[n].src);
        if !v.windows(2).all(|w| self.by_target(w[0], w[1]) != Ordering::Greater) {
            v.sort_by(|&a, &b| self.by_target(a, b));
        }
        self.nodes[n].src = v;
    }

    fn sort_tgt(&mut self, n: usize) {
        let mut v = std::mem::take(&mut self.nodes[n].tgt);
        if !v.windows(2).all(|w| self.by_source(w[0], w[1]) != Ordering::Greater) {
            v.sort_by(|&a, &b| self.by_source(a, b));
        }
        self.nodes[n].tgt = v;
    }

    fn reorder_links(&mut self, column: &[usize]) {
        for &n in column {
            self.sort_src(n);
            self.sort_tgt(n);
        }
    }

    /// reorderNodeLinks: the sibling links of `n`'s neighbours, sorted again after `n` moved
    fn reorder_node_links(&mut self, n: usize) {
        // d3 sorts a neighbour once per link into it; one sort per neighbour gives the same order
        for k in 0..self.nodes[n].tgt.len() {
            let s = self.links[self.nodes[n].tgt[k]].source;
            self.sort_src(s);
        }
        for k in 0..self.nodes[n].src.len() {
            let t = self.links[self.nodes[n].src[k]].target;
            self.sort_tgt(t);
        }
    }

    fn initialize(&mut self, columns: &[Vec<usize>]) {
        let (py, y0, y1) = (self.py, self.y0, self.y1);
        let mut least: Option<f64> = None;
        for c in columns {
            let v = (y1 - y0 - (c.len() as f64 - 1.0) * py) / sum(c.iter().map(|&n| self.nodes[n].value));
            if v == v && least.is_none_or(|l| l > v) {
                least = Some(v);
            }
        }
        let ky = match least {
            Some(l) if l < f64::INFINITY => l,
            _ => 0.0,
        };
        for column in columns {
            let mut y = y0;
            for &n in column {
                let node = &mut self.nodes[n];
                node.y0 = y;
                node.y1 = y + node.value * ky;
                y = node.y1 + py;
                for k in 0..self.nodes[n].src.len() {
                    let l = self.nodes[n].src[k];
                    self.links[l].width = self.links[l].value * ky;
                }
            }
            y = (y1 - y + py) / (column.len() as f64 + 1.0);
            for (i, &n) in column.iter().enumerate() {
                self.nodes[n].y0 += y * (i as f64 + 1.0);
                self.nodes[n].y1 += y * (i as f64 + 1.0);
            }
            self.reorder_links(column);
        }
    }

    /// the `target.y0` that makes the link from `source` ideal
    fn target_top(&self, source: usize, target: usize) -> f64 {
        let s = &self.nodes[source];
        let mut y = s.y0 - (s.src.len() as f64 - 1.0) * self.py / 2.0;
        for &l in &s.src {
            let l = &self.links[l];
            if l.target == target {
                break;
            }
            y += l.width + self.py;
        }
        for &l in &self.nodes[target].tgt {
            let l = &self.links[l];
            if l.source == source {
                break;
            }
            y -= l.width;
        }
        y
    }

    /// the `source.y0` that makes the link to `target` ideal
    fn source_top(&self, source: usize, target: usize) -> f64 {
        let t = &self.nodes[target];
        let mut y = t.y0 - (t.tgt.len() as f64 - 1.0) * self.py / 2.0;
        for &l in &t.tgt {
            let l = &self.links[l];
            if l.source == source {
                break;
            }
            y += l.width + self.py;
        }
        for &l in &self.nodes[source].src {
            let l = &self.links[l];
            if l.target == target {
                break;
            }
            y -= l.width;
        }
        y
    }

    fn top_to_bottom(&mut self, column: &[usize], mut y: f64, from: usize, alpha: f64) {
        for &n in &column[from.min(column.len())..] {
            let node = &mut self.nodes[n];
            let d = (y - node.y0) * alpha;
            if d > COLLISION {
                node.y0 += d;
                node.y1 += d;
            }
            y = node.y1 + self.py;
        }
    }

    fn bottom_to_top(&mut self, column: &[usize], mut y: f64, from: isize, alpha: f64) {
        let mut i = from;
        while i >= 0 {
            let node = &mut self.nodes[column[i as usize]];
            let d = (node.y1 - y) * alpha;
            if d > COLLISION {
                node.y0 -= d;
                node.y1 -= d;
            }
            y = node.y0 - self.py;
            i -= 1;
        }
    }

    fn resolve_collisions(&mut self, column: &mut [usize], alpha: f64) {
        column.sort_by(|&a, &b| cmp(self.nodes[a].y0, self.nodes[b].y0));
        let i = column.len() >> 1;
        let (sy0, sy1) = (self.nodes[column[i]].y0, self.nodes[column[i]].y1);
        let py = self.py;
        self.bottom_to_top(column, sy0 - py, i as isize - 1, alpha);
        self.top_to_bottom(column, sy1 + py, i + 1, alpha);
        self.bottom_to_top(column, self.y1, column.len() as isize - 1, alpha);
        self.top_to_bottom(column, self.y0, 0, alpha);
    }

    fn relax(&mut self, n: usize, y: f64, w: f64, alpha: f64) {
        if !(w > 0.0) {
            return;
        }
        let d = (y / w - self.nodes[n].y0) * alpha;
        self.nodes[n].y0 += d;
        self.nodes[n].y1 += d;
        self.reorder_node_links(n);
    }

    fn left_to_right(&mut self, columns: &mut [Vec<usize>], alpha: f64, beta: f64) {
        for i in 1..columns.len() {
            for k in 0..columns[i].len() {
                let target = columns[i][k];
                let (mut y, mut w) = (0.0, 0.0);
                for j in 0..self.nodes[target].tgt.len() {
                    let l = &self.links[self.nodes[target].tgt[j]];
                    let source = l.source;
                    let v = l.value * (self.nodes[target].layer as f64 - self.nodes[source].layer as f64);
                    y += self.target_top(source, target) * v;
                    w += v;
                }
                self.relax(target, y, w, alpha);
            }
            let mut c = std::mem::take(&mut columns[i]);
            self.resolve_collisions(&mut c, beta);
            columns[i] = c;
        }
    }

    fn right_to_left(&mut self, columns: &mut [Vec<usize>], alpha: f64, beta: f64) {
        for i in (0..columns.len().saturating_sub(1)).rev() {
            for k in 0..columns[i].len() {
                let source = columns[i][k];
                let (mut y, mut w) = (0.0, 0.0);
                for j in 0..self.nodes[source].src.len() {
                    let l = &self.links[self.nodes[source].src[j]];
                    let target = l.target;
                    let v = l.value * (self.nodes[target].layer as f64 - self.nodes[source].layer as f64);
                    y += self.source_top(source, target) * v;
                    w += v;
                }
                self.relax(source, y, w, alpha);
            }
            let mut c = std::mem::take(&mut columns[i]);
            self.resolve_collisions(&mut c, beta);
            columns[i] = c;
        }
    }
}

/// the length of the longest path to each node along `next` (in topological order)
fn longest_paths(n: usize, next: &[Vec<usize>]) -> Vec<usize> {
    let mut waiting = vec![0u32; n];
    for t in next.iter().flatten() {
        waiting[*t] += 1;
    }
    let mut x = vec![0usize; n];
    let mut queue: Vec<usize> = (0..n).filter(|&v| waiting[v] == 0).collect();
    let mut at = 0;
    while at < queue.len() {
        let v = queue[at];
        at += 1;
        for &t in &next[v] {
            x[t] = x[t].max(x[v] + 1);
            waiting[t] -= 1;
            if waiting[t] == 0 {
                queue.push(t);
            }
        }
    }
    x
}

/// Lay out `n` nodes and the links between them, `(source, target, flow)`, as d3-sankey's
/// `sankey()` does. The links must have no cycle.
pub fn sankey(n: usize, edges: &[(usize, usize, f64)], o: &Options) -> Graph {
    let scale = flow_scale(edges.iter().map(|e| e.2));
    let mut nodes: Vec<Node> = (0..n).map(|_| Node { value: 0.0, depth: 0, height: 0, layer: 0, x0: 0.0, x1: 0.0, y0: 0.0, y1: 0.0, src: vec![], tgt: vec![] }).collect();
    let mut links: Vec<Link> = Vec::with_capacity(edges.len());
    for (i, &(s, t, f)) in edges.iter().enumerate() {
        links.push(Link { source: s, target: t, value: f * scale, width: 0.0, y0: 0.0, y1: 0.0 });
        nodes[s].src.push(i);
        nodes[t].tgt.push(i);
    }
    if n == 0 {
        return Graph { nodes, links, scale, padding: o.node_padding };
    }
    for node in &mut nodes {
        let out = sum(node.src.iter().map(|&l| links[l].value));
        let inn = sum(node.tgt.iter().map(|&l| links[l].value));
        node.value = out.max(inn);
    }
    let after: Vec<Vec<usize>> = nodes.iter().map(|nd| nd.src.iter().map(|&l| links[l].target).collect()).collect();
    let before: Vec<Vec<usize>> = nodes.iter().map(|nd| nd.tgt.iter().map(|&l| links[l].source).collect()).collect();
    for (i, d) in longest_paths(n, &after).into_iter().enumerate() {
        nodes[i].depth = d;
    }
    for (i, h) in longest_paths(n, &before).into_iter().enumerate() {
        nodes[i].height = h;
    }

    // computeNodeLayers
    let layers = nodes.iter().map(|nd| nd.depth).max().unwrap_or(0) + 1;
    let kx = if layers > 1 { (o.width - o.node_width) / (layers as f64 - 1.0) } else { 0.0 };
    let mut columns: Vec<Vec<usize>> = vec![Vec::new(); layers];
    for i in 0..n {
        let a = match o.align {
            Align::Left => nodes[i].depth as f64,
            Align::Right => layers as f64 - 1.0 - nodes[i].height as f64,
            Align::Justify => {
                if nodes[i].src.is_empty() { layers as f64 - 1.0 } else { nodes[i].depth as f64 }
            }
            Align::Center => {
                if !nodes[i].tgt.is_empty() {
                    nodes[i].depth as f64
                } else if !nodes[i].src.is_empty() {
                    nodes[i].src.iter().map(|&l| nodes[links[l].target].depth).min().unwrap_or(0) as f64 - 1.0
                } else {
                    0.0
                }
            }
        };
        let k = a.floor().min(layers as f64 - 1.0).max(0.0) as usize;
        nodes[i].layer = k;
        nodes[i].x0 = k as f64 * kx;
        nodes[i].x1 = nodes[i].x0 + o.node_width;
        columns[k].push(i);
    }

    // computeNodeBreadths
    let widest = columns.iter().map(Vec::len).max().unwrap_or(1);
    let q = o.height / (widest as f64 - 1.0);
    let py = if q.is_nan() { o.node_padding } else { o.node_padding.min(q) };
    let mut l = Layout { nodes, links, py, y0: 0.0, y1: o.height, _p: std::marker::PhantomData };
    l.initialize(&columns);
    for i in 0..ITERATIONS {
        let alpha = ALPHA[i];
        let beta = (1.0 - alpha).max((i as f64 + 1.0) / ITERATIONS as f64);
        l.right_to_left(&mut columns, alpha, beta);
        l.left_to_right(&mut columns, alpha, beta);
    }
    // computeLinkBreadths
    for ni in 0..l.nodes.len() {
        let mut ys = l.nodes[ni].y0;
        let mut yt = ys;
        for k in 0..l.nodes[ni].src.len() {
            let li = l.nodes[ni].src[k];
            l.links[li].y0 = ys + l.links[li].width / 2.0;
            ys += l.links[li].width;
        }
        for k in 0..l.nodes[ni].tgt.len() {
            let li = l.nodes[ni].tgt[k];
            l.links[li].y1 = yt + l.links[li].width / 2.0;
            yt += l.links[li].width;
        }
    }
    Graph { nodes: l.nodes, links: l.links, scale, padding: l.py }
}
