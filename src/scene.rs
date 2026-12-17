//! A laid-out drawing as plain shapes: the common ground between a diagram's own SVG writer and
//! the file formats of other drawing tools (see [`crate::scene_export`]).
//!
//! Class and state diagrams draw their SVG straight from their layout; for the other formats the
//! same layout (the same boxes, routes and label places, not a second layout) is written into a
//! [`Scene`] first. A scene is a list of rectangles, ellipses, diamonds, rules, text blocks and
//! links (a routed polyline with an end shape at either end, joined to the shapes it connects),
//! in paint order. Shapes that belong together (a class box and its rows) share a group.

/// the end of a link
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Head {
    None,
    /// a filled triangle (a transition, a dependency)
    Filled,
    /// an outlined triangle (inheritance, realization)
    Hollow,
    /// a filled diamond (composition)
    Diamond,
    /// an outlined diamond (aggregation)
    DiamondOpen,
    /// an outlined circle (a lollipop interface)
    Circle,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dash {
    Solid,
    Dotted,
    Dashed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Left,
    Center,
}

#[derive(Clone, Debug)]
pub enum Kind {
    /// a rectangle; `radius` is the corner radius in SVG units
    Rect { x: f32, y: f32, w: f32, h: f32, radius: f32, fill: Option<String>, stroke: Option<String>, sw: f32, dash: Dash },
    /// an ellipse in the box `x, y, w, h`
    Ellipse { x: f32, y: f32, w: f32, h: f32, fill: Option<String>, stroke: Option<String>, sw: f32 },
    /// a diamond in the box `x, y, w, h`
    Diamond { x: f32, y: f32, w: f32, h: f32, fill: Option<String>, stroke: Option<String>, sw: f32 },
    /// a straight line
    Rule { x1: f32, y1: f32, x2: f32, y2: f32, stroke: String, sw: f32, dash: Dash },
    /// a block of text: `(x, y)` is its top left, `w` x `h` its extent; lines are split by `\n`
    /// and `line_h` apart
    Text { x: f32, y: f32, w: f32, h: f32, text: String, size: f32, line_h: f32, bold: bool, italic: bool, underline: bool, align: Align, color: String },
    /// a routed polyline from shape `from` (an index into `items`, a rectangle, ellipse or
    /// diamond) to shape `to`, with `start` and `end` shapes at its ends
    Link { pts: Vec<(f32, f32)>, color: String, sw: f32, dash: Dash, start: Head, end: Head, from: Option<usize>, to: Option<usize>, rounded: bool },
}

#[derive(Clone, Debug)]
pub struct Item {
    /// what the diagram calls it (a class, a state), for the tool's own metadata
    pub name: String,
    /// `class`, `state`, `note`, `relation`, `label`, ...
    pub role: &'static str,
    /// shapes that move together
    pub group: Option<usize>,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub struct Scene {
    /// the canvas: the SVG's viewBox
    pub x0: f32,
    pub y0: f32,
    pub w: f32,
    pub h: f32,
    pub bg: String,
    pub items: Vec<Item>,
    /// the number of groups
    pub groups: usize,
    /// a label for the file's page
    pub title: &'static str,
    /// the shapes that stand for a node of the layout: (item, node id, the node's top-left in the
    /// layout, which is not always the shape's own corner), so a moved shape can be read back
    pub pins: Vec<(usize, String, (f32, f32))>,
}

impl Scene {
    pub fn new(x0: f32, y0: f32, w: f32, h: f32, bg: &str, title: &'static str) -> Scene {
        Scene { x0, y0, w, h, bg: bg.to_string(), items: Vec::new(), groups: 0, title, pins: Vec::new() }
    }

    pub fn group(&mut self) -> usize {
        self.groups += 1;
        self.groups - 1
    }

    /// records that `item` is the shape of node `id`, laid out with its top-left at `pos`
    pub fn pin(&mut self, item: usize, id: &str, pos: (f32, f32)) {
        self.pins.push((item, id.to_string(), pos));
    }

    /// adds a shape and returns its index
    pub fn push(&mut self, role: &'static str, name: &str, group: Option<usize>, kind: Kind) -> usize {
        self.items.push(Item { name: name.to_string(), role, group, kind });
        self.items.len() - 1
    }

    /// Grows the canvas to hold every shape. A drawing's SVG can reach past its own viewBox (a
    /// label placed beside the layout, a wide title); the other formats have no viewBox to clip
    /// to, so their page is made large enough rather than the shapes cut.
    pub fn fit(&mut self) {
        let (mut x1, mut y1, mut x2, mut y2) = (self.x0, self.y0, self.x0 + self.w, self.y0 + self.h);
        for it in &self.items {
            let e = Scene::extent(&it.kind);
            if [e.0, e.1, e.2, e.3].iter().all(|v| v.is_finite()) {
                x1 = x1.min(e.0 - 10.0);
                y1 = y1.min(e.1 - 10.0);
                x2 = x2.max(e.2 + 10.0);
                y2 = y2.max(e.3 + 10.0);
            }
        }
        self.x0 = x1;
        self.y0 = y1;
        self.w = x2 - x1;
        self.h = y2 - y1;
    }

    /// the box a shape covers: `(x1, y1, x2, y2)`, with a rule's or link's ends and every point
    pub fn extent(kind: &Kind) -> (f32, f32, f32, f32) {
        match kind {
            Kind::Rect { x, y, w, h, .. } | Kind::Ellipse { x, y, w, h, .. } | Kind::Diamond { x, y, w, h, .. } | Kind::Text { x, y, w, h, .. } => (*x, *y, x + w, y + h),
            Kind::Rule { x1, y1, x2, y2, .. } => (x1.min(*x2), y1.min(*y2), x1.max(*x2), y1.max(*y2)),
            Kind::Link { pts, .. } => {
                let mut b = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
                for p in pts {
                    b = (b.0.min(p.0), b.1.min(p.1), b.2.max(p.0), b.3.max(p.1));
                }
                b
            }
        }
    }

    /// the box a group covers
    pub fn group_extent(&self, g: usize) -> Option<(f32, f32, f32, f32)> {
        let mut b: Option<(f32, f32, f32, f32)> = None;
        for it in self.items.iter().filter(|i| i.group == Some(g) && !matches!(i.kind, Kind::Link { .. })) {
            let e = Scene::extent(&it.kind);
            b = Some(match b {
                None => e,
                Some(b) => (b.0.min(e.0), b.1.min(e.1), b.2.max(e.2), b.3.max(e.3)),
            });
        }
        b
    }

    /// the position at half the length of a polyline
    pub fn midpoint(pts: &[(f32, f32)]) -> (f32, f32) {
        let total: f32 = pts.windows(2).map(|w| (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1)).sum();
        let mut left = total / 2.0;
        for w in pts.windows(2) {
            let l = (w[1].0 - w[0].0).hypot(w[1].1 - w[0].1);
            if l >= left && l > 0.0 {
                let t = left / l;
                return (w[0].0 + (w[1].0 - w[0].0) * t, w[0].1 + (w[1].1 - w[0].1) * t);
            }
            left -= l;
        }
        pts.last().copied().unwrap_or((0.0, 0.0))
    }
}

/// the text formats a scene can be written as
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Drawio,
    Excalidraw,
    Tldraw,
}

impl ExportFormat {
    /// from a file name; None for `.svg`, `.png` and anything else
    pub fn from_path(path: &str) -> Option<ExportFormat> {
        match path.rsplit('.').next()? {
            "drawio" => Some(ExportFormat::Drawio),
            "excalidraw" => Some(ExportFormat::Excalidraw),
            "tldr" => Some(ExportFormat::Tldraw),
            _ => None,
        }
    }
}
