//! Mermaid's block layout: a grid. Every block is a cell of its parent's grid (`columns` of them
//! per row, a block spanning `span` of them), cells are as wide as the widest block per column and
//! as tall as the tallest, a composite is sized from its children, and the whole is sized again
//! (up to 16 times a block) so that siblings agree. A port of Mermaid 13's `grid.ts`.

pub(crate) struct G {
    pub space: bool,
    pub span: f64,
    pub columns: Option<f64>,
    pub band: f64,
    pub kids: Vec<usize>,
    pub w: f64,
    pub h: f64,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy)]
struct Max {
    w: f64,
    h: f64,
}

const ZERO: Max = Max { w: 0.0, h: 0.0 };

fn advance(columns: f64, pos: f64, span: f64) -> f64 {
    pos + if columns > 0.0 { span.min(columns - (pos % columns)) } else { span }
}

fn row_of(columns: f64, pos: f64) -> usize {
    if columns <= 0.0 {
        0
    } else if columns == 1.0 {
        pos as usize
    } else {
        (pos / columns).floor() as usize
    }
}

fn max_child(g: &[G], n: usize) -> Max {
    let mut m = ZERO;
    for &k in &g[n].kids {
        let c = &g[k];
        if c.space {
            continue;
        }
        let per = c.w / c.span;
        if per > m.w {
            m.w = per;
        }
        if c.h > m.h {
            m.h = c.h;
        }
    }
    m
}

fn set_cells(g: &mut [G], n: usize, m: Max, padding: f64) {
    for i in 0..g[n].kids.len() {
        let k = g[n].kids[i];
        g[k].w = m.w * g[k].span + padding * (g[k].span - 1.0);
        g[k].h = m.h;
    }
}

fn stretch_width(g: &mut [G], n: usize, target: f64, count: f64, padding: f64) {
    let cw = (target - count * padding - padding) / count;
    for i in 0..g[n].kids.len() {
        let k = g[n].kids[i];
        g[k].w = cw;
    }
}

fn stretch_height(g: &mut [G], n: usize, target: f64, rows: f64, band: f64, padding: f64) {
    let ch = ((target - band - rows * padding - padding) / rows).max(0.0);
    for i in 0..g[n].kids.len() {
        let k = g[n].kids[i];
        g[k].h = ch;
    }
}

fn finish(g: &mut [G], n: usize, max: Max, sibling: Max, padding: f64) {
    let columns = g[n].columns.unwrap_or(-1.0);
    let count = g[n].kids.len() as f64;
    let items: f64 = g[n].kids.iter().map(|&k| g[k].span).sum();
    let x_size = if columns > 0.0 && columns < items { columns } else { count };
    let y_size = (items / x_size).ceil();
    let mut width = x_size * (max.w + padding) + padding;
    let mut height = y_size * (max.h + padding) + padding + g[n].band;
    if width < sibling.w {
        width = sibling.w;
        stretch_width(g, n, sibling.w, x_size, padding);
    }
    if height < sibling.h {
        height = sibling.h;
        stretch_height(g, n, sibling.h, y_size, g[n].band, padding);
    }
    let min_w = g[n].w;
    if width < min_w {
        width = min_w;
        let num = if columns > 0.0 { count.min(columns) } else { count };
        stretch_width(g, n, width, num, padding);
    }
    g[n].w = width;
    g[n].h = height;
}

struct Sizing {
    node: usize,
    sibling: Max,
    next: usize,
    second: bool,
    max: Max,
}

pub(crate) fn size_grid(g: &mut [G], root: usize, padding: f64, max_sizings: usize) {
    let mut sizings: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
    let mut stack: Vec<Sizing> = Vec::new();
    let call = |g: &mut [G], stack: &mut Vec<Sizing>, sizings: &mut std::collections::HashMap<usize, usize>, node: usize, sibling: Max| {
        let has_kids = !g[node].kids.is_empty();
        if has_kids {
            if node != root {
                let done = sizings.get(&node).copied().unwrap_or(0);
                if done >= max_sizings {
                    return;
                }
                sizings.insert(node, done + 1);
            } else if max_sizings == 0 {
                return;
            }
        }
        if g[node].w == 0.0 || g[node].w.is_nan() {
            g[node].w = sibling.w;
            g[node].h = sibling.h;
        }
        if has_kids {
            stack.push(Sizing { node, sibling, next: 0, second: false, max: ZERO });
        }
    };
    g[root].w = 0.0;
    call(g, &mut stack, &mut sizings, root, ZERO);
    while let Some(top) = stack.last_mut() {
        let node = top.node;
        if top.next < g[node].kids.len() {
            let kid = g[node].kids[top.next];
            top.next += 1;
            let sib = if top.second { top.max } else { ZERO };
            call(g, &mut stack, &mut sizings, kid, sib);
        } else if !top.second {
            let m = max_child(g, node);
            top.max = m;
            top.second = true;
            top.next = 0;
            set_cells(g, node, m, padding);
        } else {
            let (sibling, max) = (top.sibling, top.max);
            stack.pop();
            finish(g, node, max, sibling, padding);
        }
    }
}

fn place_container(g: &mut [G], n: usize, padding: f64) {
    let columns = g[n].columns.unwrap_or(-1.0);
    let kids = g[n].kids.clone();
    // row heights and offsets
    let mut row_heights: Vec<Option<f64>> = Vec::new();
    let mut pos = 0.0;
    for &k in &kids {
        let py = row_of(columns, pos);
        if row_heights.len() <= py {
            row_heights.resize(py + 1, None);
        }
        if g[k].h > row_heights[py].unwrap_or(0.0) {
            row_heights[py] = Some(g[k].h);
        }
        pos = advance(columns, pos, g[k].span);
    }
    let mut offsets: Vec<f64> = vec![0.0; row_heights.len()];
    let mut offset = 0.0;
    for (r, h) in row_heights.iter().enumerate() {
        if let Some(h) = h {
            offsets[r] = offset;
            offset += h + padding;
        }
    }
    let node = &g[n];
    let left_x = if node.x != 0.0 { node.x + if -node.w / 2.0 != 0.0 { -node.w / 2.0 } else { 0.0 } } else { -padding };
    let top_y = node.y - node.h / 2.0 + node.band;
    let mut start_x = left_x;
    let mut row_pos = 0usize;
    let mut pos = 0.0;
    for &k in &kids {
        let py = row_of(columns, pos);
        if py != row_pos {
            row_pos = py;
            start_x = left_x;
        }
        g[k].x = start_x + padding + g[k].w / 2.0;
        start_x = g[k].x + g[k].w / 2.0;
        let rh = row_heights.get(py).copied().flatten().unwrap_or(g[k].h);
        g[k].y = top_y + offsets.get(py).copied().unwrap_or(0.0) + rh / 2.0 + padding;
        pos = advance(columns, pos, g[k].span);
    }
}

pub(crate) fn place_grid(g: &mut [G], root: usize, padding: f64) {
    g[root].x = 0.0;
    g[root].y = 0.0;
    if g[root].kids.is_empty() {
        return;
    }
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        place_container(g, n, padding);
        for i in (0..g[n].kids.len()).rev() {
            let k = g[n].kids[i];
            if !g[k].kids.is_empty() {
                stack.push(k);
            }
        }
    }
}
