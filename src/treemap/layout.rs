//! The treemap layout: d3-hierarchy 3.1.2's squarified treemap as Mermaid 13's treemap calls it
//! (`hierarchy(root).sum(...).sort(...)`, then `treemap().size([w, h]).paddingTop(...)
//! .paddingInner(padding).round(true)` with the golden-ratio squarify), operation for
//! operation, so the rectangles are d3's. d3-hierarchy: https://github.com/d3/d3-hierarchy,
//! ISC License, Copyright 2010-2021 Mike Bostock.
//!
//! One change from d3 (the same as Mermaid 13's): d3 tiles by `value`, and a value that is not
//! finite, or so large its products overflow, writes NaN or Infinity. Tiling here reads `weight`,
//! which is `value` for every tree whose values add up to less than 1e150; a leaf whose value is
//! not finite and positive weighs 0, and past that total every leaf's weight is scaled by the
//! same power of two, which keeps the proportions.

use super::model::Node;

/// the section header band, and the padding inside a section (left, right, bottom)
pub(crate) const SECTION_HEADER: f64 = 25.0;
pub(crate) const SECTION_PAD: f64 = 10.0;
const PAD_TOP: f64 = SECTION_HEADER + SECTION_PAD;
const GOLDEN: f64 = 1.618_033_988_749_895;
/// past this total weight d3's arithmetic overflows
const MAX_TILE_WEIGHT: f64 = 3.273390607896142e150; // 2^500

pub(crate) struct Tile<'a> {
    /// the model row; None for the hidden root that holds the top-level rows
    pub node: Option<&'a Node>,
    /// d3's depth: 0 for the hidden root
    pub depth: usize,
    pub parent: usize,
    /// in d3's order (by value, descending, stable)
    pub children: Vec<usize>,
    /// d3's `value`: the node's own value (`+v || 0`) plus its children's
    pub value: f64,
    pub weight: f64,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

pub(crate) struct Tiled<'a> {
    pub tiles: Vec<Tile<'a>>,
    /// nodes with children, the root first, breadth first
    pub branches: Vec<usize>,
    /// nodes without children, depth first
    pub leaves: Vec<usize>,
}

/// JS `Math.round`
pub(crate) fn js_round(x: f64) -> f64 {
    let r = x.floor();
    if x - r >= 0.5 { r + 1.0 } else { r }
}

fn each_before(tiles: &[Tile]) -> Vec<usize> {
    let mut out = Vec::with_capacity(tiles.len());
    let mut stack = vec![0usize];
    while let Some(t) = stack.pop() {
        out.push(t);
        for &c in tiles[t].children.iter().rev() {
            stack.push(c);
        }
    }
    out
}

pub(crate) fn tile_treemap<'a>(roots: &'a [Node], width: f64, height: f64, padding: f64) -> Tiled<'a> {
    let mut tiles: Vec<Tile<'a>> = Vec::with_capacity(16);
    let blank = |node, depth, parent| Tile { node, depth, parent, children: vec![], value: 0.0, weight: 0.0, x0: 0.0, y0: 0.0, x1: 0.0, y1: 0.0 };
    tiles.push(blank(None, 0, usize::MAX));
    // hierarchy: a node's children are its model children
    let mut stack: Vec<(usize, &'a [Node])> = vec![];
    if !roots.is_empty() {
        stack.push((0, roots));
    }
    while let Some((parent, rows)) = stack.pop() {
        let depth = tiles[parent].depth + 1;
        let mut kids = Vec::with_capacity(rows.len());
        for row in rows {
            let id = tiles.len();
            tiles.push(blank(Some(row), depth, parent));
            if !row.children.is_empty() {
                stack.push((id, &row.children));
            }
            kids.push(id);
        }
        tiles[parent].children = kids;
    }
    // sum
    let order = each_before(&tiles);
    let mut largest = 0f64;
    let mut leaf_count = 0usize;
    for &i in order.iter().rev() {
        let mut value = tiles[i].node.and_then(|n| n.value).map_or(0.0, |v| if v.is_nan() { 0.0 } else { v });
        let mut weight = 0.0;
        if tiles[i].children.is_empty() {
            weight = if value.is_finite() && value > 0.0 { value } else { 0.0 };
            largest = largest.max(weight);
            leaf_count += 1;
        } else {
            for &c in tiles[i].children.iter().rev() {
                value += tiles[c].value;
                weight += tiles[c].weight;
            }
        }
        tiles[i].value = value;
        tiles[i].weight = weight;
    }
    if tiles[0].weight > MAX_TILE_WEIGHT {
        let scale = 2f64.powf(500.0 - largest.log2().ceil() - (leaf_count as f64).log2().ceil());
        for &i in order.iter().rev() {
            tiles[i].weight = if tiles[i].children.is_empty() { tiles[i].weight * scale } else { tiles[i].children.iter().map(|&c| tiles[c].weight).sum() };
        }
    }
    // sort
    for i in 0..tiles.len() {
        if tiles[i].children.len() > 1 {
            let mut kids = std::mem::take(&mut tiles[i].children);
            kids.sort_by(|&a, &b| (tiles[b].value - tiles[a].value).partial_cmp(&0.0).unwrap_or(std::cmp::Ordering::Equal));
            tiles[i].children = kids;
        }
    }
    let order = each_before(&tiles);
    position(&mut tiles, &order, width, height, padding);
    let leaves: Vec<usize> = order.iter().copied().filter(|&i| tiles[i].children.is_empty()).collect();
    let mut branches = vec![];
    if !tiles[0].children.is_empty() {
        branches.push(0);
        let mut k = 0;
        while k < branches.len() {
            let t = branches[k];
            for &c in &tiles[t].children {
                if !tiles[c].children.is_empty() {
                    branches.push(c);
                }
            }
            k += 1;
        }
    }
    Tiled { tiles, branches, leaves }
}

#[derive(Clone, Copy)]
struct Span {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

fn position(tiles: &mut [Tile], order: &[usize], width: f64, height: f64, padding: f64) {
    tiles[0].x0 = 0.0;
    tiles[0].y0 = 0.0;
    tiles[0].x1 = width;
    tiles[0].y1 = height;
    let inner = padding / 2.0;
    for &i in order {
        let p = if tiles[i].depth == 0 { 0.0 } else { inner };
        let t = &mut tiles[i];
        let (mut x0, mut y0, mut x1, mut y1) = (t.x0 + p, t.y0 + p, t.x1 - p, t.y1 - p);
        if x1 < x0 {
            x0 = (x0 + x1) / 2.0;
            x1 = x0;
        }
        if y1 < y0 {
            y0 = (y0 + y1) / 2.0;
            y1 = y0;
        }
        t.x0 = x0;
        t.y0 = y0;
        t.x1 = x1;
        t.y1 = y1;
        if !t.children.is_empty() {
            let mut a = Span { x0: x0 + (SECTION_PAD - inner), y0: y0 + (PAD_TOP - inner), x1: x1 - (SECTION_PAD - inner), y1: y1 - (SECTION_PAD - inner) };
            if a.x1 < a.x0 {
                a.x0 = (a.x0 + a.x1) / 2.0;
                a.x1 = a.x0;
            }
            if a.y1 < a.y0 {
                a.y0 = (a.y0 + a.y1) / 2.0;
                a.y1 = a.y0;
            }
            squarify(tiles, i, a);
        }
    }
    for t in tiles.iter_mut() {
        t.x0 = js_round(t.x0);
        t.y0 = js_round(t.y0);
        t.x1 = js_round(t.x1);
        t.y1 = js_round(t.y1);
    }
}

fn squarify(tiles: &mut [Tile], parent: usize, mut area: Span) {
    let nodes = tiles[parent].children.clone();
    let n = nodes.len();
    let mut value = tiles[parent].weight;
    let (mut i0, mut i1) = (0, 0);
    while i0 < n {
        let dx = area.x1 - area.x0;
        let dy = area.y1 - area.y0;
        let mut sum_value;
        loop {
            sum_value = tiles[nodes[i1]].weight;
            i1 += 1;
            if !(sum_value == 0.0 && i1 < n) {
                break;
            }
        }
        let (mut min_value, mut max_value) = (sum_value, sum_value);
        let alpha = (dy / dx).max(dx / dy) / (value * GOLDEN);
        let mut beta = sum_value * sum_value * alpha;
        let mut min_ratio = (max_value / beta).max(beta / min_value);
        while i1 < n {
            let node_value = tiles[nodes[i1]].weight;
            sum_value += node_value;
            if node_value < min_value {
                min_value = node_value;
            }
            if node_value > max_value {
                max_value = node_value;
            }
            beta = sum_value * sum_value * alpha;
            let new_ratio = (max_value / beta).max(beta / min_value);
            // `newRatio > minRatio` is false for NaN, as in d3
            if new_ratio > min_ratio {
                sum_value -= node_value;
                break;
            }
            min_ratio = new_ratio;
            i1 += 1;
        }
        if dx < dy {
            let end = if value != 0.0 { area.y0 + dy * sum_value / value } else { area.y1 };
            dice(tiles, &nodes[i0..i1], sum_value, Span { y1: end, ..area });
            if value != 0.0 {
                area.y0 = end;
            }
        } else {
            let end = if value != 0.0 { area.x0 + dx * sum_value / value } else { area.x1 };
            slice(tiles, &nodes[i0..i1], sum_value, Span { x1: end, ..area });
            if value != 0.0 {
                area.x0 = end;
            }
        }
        value -= sum_value;
        i0 = i1;
    }
}

/// `treemapDice`: the row side by side in x
fn dice(tiles: &mut [Tile], row: &[usize], value: f64, s: Span) {
    let k = if value != 0.0 { (s.x1 - s.x0) / value } else { 0.0 };
    let mut x = s.x0;
    for &i in row {
        let t = &mut tiles[i];
        t.y0 = s.y0;
        t.y1 = s.y1;
        t.x0 = x;
        x += t.weight * k;
        t.x1 = x;
    }
}

/// `treemapSlice`: the row stacked in y
fn slice(tiles: &mut [Tile], row: &[usize], value: f64, s: Span) {
    let k = if value != 0.0 { (s.y1 - s.y0) / value } else { 0.0 };
    let mut y = s.y0;
    for &i in row {
        let t = &mut tiles[i];
        t.x0 = s.x0;
        t.x1 = s.x1;
        t.y0 = y;
        y += t.weight * k;
        t.y1 = y;
    }
}
