//! The model a flowchart parse builds: the plain data of Mermaid 13's `FlowModel` (what its
//! `prepare()` returns for a `flowchart` / `graph`), and the builder the parser drives, which
//! does what v12's `FlowDB` did with each parsed statement, in the same order.

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

use serde::Serialize;
use serde_json::Value;

use super::yaml::{self, YamlMap, is_js_space, js_number, js_string, js_truthy};

/// How a label is to be read: `text` (plain), `string` (it was written in quotes) or `markdown`
/// (written as a markdown string, or anything else Mermaid reads as one).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LabelType {
    Text,
    String,
    Markdown,
}

/// The pinned top-left corner of a node (`A@{ x: 40, y: 120 }`), in pixels.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
pub struct Pin {
    pub x: i64,
    pub y: i64,
}

/// A node.
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Vertex {
    /// the id as written (`A`, `my-node`)
    pub id: String,
    /// the label; the id when none was written
    pub text: String,
    pub label_type: LabelType,
    /// the shape: a bracket shape (`square`, `round`, `stadium`, `subroutine`, `cylinder`,
    /// `circle`, `doublecircle`, `diamond`, `hexagon`, `odd`, `ellipse`, `trapezoid`,
    /// `inv_trapezoid`, `lean_right`, `lean_left`, `rect` for `[|field:value|text]`), `embed`, or
    /// a name from `@{ shape: name }` (`rect`, `rounded`, `diam`, `hex`, `fork`, …; see
    /// [`SHAPE_NAMES`]). `None` for a bare id.
    #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
    pub r#type: Option<&'static str>,
    /// `style A fill:#f9f,stroke:#333` (one entry per comma-separated part)
    pub styles: Vec<String>,
    /// classes from `class`, `:::` and `click` (`clickable`), in the order they were given
    pub classes: Vec<String>,
    /// `[|field:value|text]` properties
    pub props: BTreeMap<String, String>,
    /// `click A "url"`: the url as written, trimmed
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    /// `click A "url" _blank`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_target: Option<String>,
    /// `@{ icon: … }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    /// `@{ form: … }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub form: Option<String>,
    /// `@{ pos: … }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pos: Option<String>,
    /// `@{ img: … }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub img: Option<String>,
    /// `@{ constraint: … }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub constraint: Option<String>,
    /// `@{ x: …, y: … }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pin: Option<Pin>,
    /// every key of the node's `@{ … }` blocks, later blocks over earlier ones
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<YamlMap>,
    /// `@{ w: … }`
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "ser_num_opt")]
    pub asset_width: Option<f64>,
    /// `@{ h: … }`
    #[serde(skip_serializing_if = "Option::is_none", serialize_with = "ser_num_opt")]
    pub asset_height: Option<f64>,
    /// a folded embedded block (`id@{ view: collapsed }`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub folded: Option<bool>,
}

fn ser_num_opt<S: serde::Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(f) => yaml::number_value(*f).serialize(s),
        None => s.serialize_none(),
    }
}

/// A link between two nodes (one `A --> B` makes one per start and end).
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Edge {
    /// `L_<start>_<end>_<n>` (n counts the edges between the pair, first 0, then 2, 3, …), or
    /// the author's `e1@` id
    pub id: String,
    pub is_user_defined_id: bool,
    pub start: String,
    pub end: String,
    /// `arrow_point`, `arrow_open`, `arrow_cross`, `arrow_circle`, `double_arrow_point`,
    /// `double_arrow_cross`, `double_arrow_circle`, or `INVALID` (mismatched ends)
    #[serde(rename = "type")]
    pub r#type: &'static str,
    /// `normal`, `thick`, `dotted`, `invisible`, or `INVALID`
    pub stroke: &'static str,
    /// the label; empty for none
    pub text: String,
    pub label_type: LabelType,
    pub classes: Vec<String>,
    /// extra dashes/dots in the arrow, as Mermaid counts them (at most 10); None for `INVALID`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub length: Option<u32>,
    /// `linkStyle 0 stroke:red`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<Vec<String>>,
    /// `linkStyle 0 interpolate basis`, or `@{ curve: … }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub interpolate: Option<String>,
    /// `e1@{ animate: true }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animate: Option<bool>,
    /// `e1@{ animation: fast }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub animation: Option<String>,
    /// `e1@{ step: 2 }`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub step: Option<u32>,
}

/// `classDef name fill:#f9f,color:#000`
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Class {
    pub id: String,
    pub styles: Vec<String>,
    /// the styles that name a `color`, with `fill` read as `bgFill`
    pub text_styles: Vec<String>,
}

/// `subgraph id [title] … end`
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subgraph {
    /// the id; `subGraph<n>` when the title has blanks and no id was written
    pub id: String,
    pub title: String,
    pub label_type: LabelType,
    /// member node ids (and nested subgraph ids), in the order Mermaid lists them; a node
    /// belongs to the first subgraph that lists it
    pub nodes: Vec<String>,
    pub classes: Vec<String>,
    /// `direction LR` inside the subgraph (`TB`, `BT`, `RL`, `LR` or `TD`)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dir: Option<String>,
    /// `id@{ … }` on a subgraph
    #[serde(skip_serializing_if = "Option::is_none")]
    pub metadata: Option<YamlMap>,
    /// what each declaration listed when another subgraph already kept a member (swimlane)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub listed: Option<Vec<String>>,
}

/// `click A "https://…" "tooltip" _blank`
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Link {
    /// the node id
    pub id: String,
    pub url: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub target: Option<String>,
}

/// `click A callback` or `click A call fn(args)` (callbacks are recorded, never run)
#[derive(Clone, PartialEq, Debug, Serialize)]
pub struct Callback {
    /// the node id
    pub id: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
}

/// A parsed flowchart: what Mermaid 13's parser builds, field for field (serialized as JSON it is
/// the same object Mermaid's `prepare()` returns, minus AST ids, warnings and source ranges).
#[derive(Clone, PartialEq, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// `TB`, `BT`, `LR` or `RL` (`TD`, `v`, `<`, `>`, `^` are mapped); the header's `BR` stays
    pub direction: String,
    /// nodes in the order they were first mentioned
    pub vertices: Vec<Vertex>,
    /// links in source order
    pub edges: Vec<Edge>,
    /// `linkStyle default interpolate …`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_interpolate: Option<String>,
    /// `linkStyle default …`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_style: Option<Vec<String>>,
    pub classes: Vec<Class>,
    pub subgraphs: Vec<Subgraph>,
    /// `[node id, tooltip]` in the order the ids first got one
    pub tooltips: Vec<(String, String)>,
    /// `click … "url"` statements, in source order
    pub links: Vec<Link>,
    /// `click … callback` statements
    pub callbacks: Vec<Callback>,
    /// the front matter's `title`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// true for a `swimlane-beta` diagram
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub swimlane: bool,
    pub acc_title: String,
    pub acc_descr: String,
}

// ---------------------------------------------------------------------------------------------
// shape names

const SHAPE_GROUPS: &[&[&str]] = &[
    &["rect", "proc", "process", "rectangle", "squareRect", "note"],
    &["rounded", "event", "roundedRect", "state"],
    &["stadium", "terminal", "pill"],
    &["fr-rect", "subprocess", "subproc", "framed-rectangle", "subroutine"],
    &["cyl", "db", "database", "cylinder"],
    &["circle", "circ"],
    &["diam", "decision", "diamond", "question"],
    &["hex", "hexagon", "prepare"],
    &["lean-r", "lean-right", "in-out", "lean_right"],
    &["lean-l", "lean-left", "out-in", "lean_left"],
    &["trap-b", "priority", "trapezoid-bottom", "trapezoid"],
    &["trap-t", "manual", "trapezoid-top", "inv-trapezoid", "inv_trapezoid"],
    &["dbl-circ", "double-circle", "doublecircle"],
    &["notch-rect", "card", "notched-rectangle"],
    &["lin-rect", "lined-rectangle", "lined-process", "lin-proc", "shaded-process"],
    &["sm-circ", "start", "small-circle", "stateStart"],
    &["fr-circ", "stop", "framed-circle", "stateEnd"],
    &["fork", "join", "forkJoin"],
    &["hourglass", "collate"],
    &["brace", "comment", "brace-l"],
    &["bolt", "com-link", "lightning-bolt"],
    &["doc", "document"],
    &["delay", "half-rounded-rectangle"],
    &["h-cyl", "das", "horizontal-cylinder"],
    &["lin-cyl", "disk", "lined-cylinder"],
    &["curv-trap", "curved-trapezoid", "display"],
    &["div-rect", "div-proc", "divided-rectangle", "divided-process"],
    &["tri", "extract", "triangle"],
    &["win-pane", "internal-storage", "window-pane"],
    &["f-circ", "junction", "filled-circle"],
    &["notch-pent", "loop-limit", "notched-pentagon"],
    &["flip-tri", "manual-file", "flipped-triangle"],
    &["sl-rect", "manual-input", "sloped-rectangle"],
    &["docs", "documents", "st-doc", "stacked-document"],
    &["st-rect", "procs", "processes", "stacked-rectangle"],
    &["bow-rect", "stored-data", "bow-tie-rectangle"],
    &["cross-circ", "summary", "crossed-circle"],
    &["tag-doc", "tagged-document"],
    &["tag-rect", "tagged-rectangle", "tag-proc", "tagged-process"],
    &["flag", "paper-tape"],
    &["odd", "rect_left_inv_arrow"],
    &["lin-doc", "lined-document"],
    &["datastore", "data-store"],
    &["folder", "directory"],
];

const UNDOCUMENTED: &[&str] = &[
    "bucket", "console", "browser", "person", "bang", "cloud", "text", "brace-r", "braces", "choice", "composite", "rectWithTitle", "labelRect", "block_arrow", "collapsedGroup", "iconSquare", "iconCircle", "icon", "iconRounded", "imageSquare", "anchor", "kanbanItem", "mindmapCircle", "defaultMindmapNode", "classBox", "erBox", "requirementBox", "usecaseActor", "usecaseActorHollow", "usecaseActorAwesome", "usecaseActorIcon", "usecaseBusiness", "usecaseEllipse", "usecaseJsonTable", "bpmn-start", "bpmn-intermediate", "bpmn-boundary", "bpmn-end", "bpmn-gateway", "bpmn-activity", "bpmn-data", "bpmn-data-store", "bpmn-annotation",
];

/// Every name `@{ shape: name }` accepts, as Mermaid's `isValidShape` does (aliases included).
/// Mermaid's model reports `UNKNOWN_SHAPE` for names with capitals or `_`, so a parse yields only
/// the lowercase ones without `_`.
pub fn shape_names() -> impl Iterator<Item = &'static str> {
    SHAPE_GROUPS.iter().flat_map(|g| g.iter().copied()).chain(UNDOCUMENTED.iter().copied())
}

fn static_shape(name: &str) -> Option<&'static str> {
    shape_names().find(|n| *n == name)
}

// ---------------------------------------------------------------------------------------------
// limits

/// Resource limits, with Mermaid 13's defaults (`DEFAULT_LIMITS`): a breach rejects the diagram.
#[derive(Clone, Copy, Debug)]
pub struct Limits {
    /// characters (UTF-16 units) of text, front matter and directives included
    pub max_source_length: usize,
    /// edges a diagram may make (`A & B --> C & D` makes four)
    pub max_edges: usize,
    /// nodes a diagram may make
    pub max_nodes: usize,
    /// how deep subgraphs may nest
    pub max_depth: usize,
}

impl Limits {
    /// Mermaid 13's defaults: 50,000 characters, 5,000 edges, 10,000 nodes, 100 levels.
    pub const MERMAID: Limits = Limits { max_source_length: 50_000, max_edges: 5_000, max_nodes: 10_000, max_depth: 100 };
    /// No limits.
    pub const NONE: Limits = Limits { max_source_length: usize::MAX, max_edges: usize::MAX, max_nodes: usize::MAX, max_depth: usize::MAX };
}

impl Default for Limits {
    fn default() -> Limits {
        Limits::MERMAID
    }
}

// ---------------------------------------------------------------------------------------------
// a small fast hasher (FxHash), for the id maps

#[derive(Default, Clone, Copy)]
pub(crate) struct Fx(u64);

impl Hasher for Fx {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        const K: u64 = 0x517c_c1b7_2722_0a95;
        let mut h = self.0;
        let mut chunks = bytes.chunks_exact(8);
        for c in &mut chunks {
            h = (h.rotate_left(5) ^ u64::from_le_bytes(c.try_into().unwrap())).wrapping_mul(K);
        }
        let rest = chunks.remainder();
        if !rest.is_empty() {
            let mut buf = [0u8; 8];
            buf[..rest.len()].copy_from_slice(rest);
            h = (h.rotate_left(5) ^ u64::from_le_bytes(buf) ^ ((rest.len() as u64) << 56)).wrapping_mul(K);
        }
        self.0 = h;
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.0 = (self.0.rotate_left(5) ^ i as u64).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

// ---------------------------------------------------------------------------------------------
// the builder

type R<T> = Result<T, String>;

/// A label as the parser read it.
pub(crate) struct Label<'a> {
    pub text: Cow<'a, str>,
    /// None where Mermaid's `type` is undefined
    pub ty: LabelType,
}

/// What one mention of a vertex sets.
#[derive(Default)]
pub(crate) struct Parts<'a> {
    pub label: Option<Label<'a>>,
    pub typ: Option<&'static str>,
    pub styles: Option<Vec<String>>,
    pub props: Option<(String, String)>,
    pub data: Option<YamlMap>,
}

/// An item of a subgraph body as Mermaid's grammar collects it.
pub(crate) enum DocItem {
    One(String),
    Many(Vec<String>),
    Dir(&'static str),
}

pub(crate) struct LinkInfo {
    pub r#type: &'static str,
    pub stroke: &'static str,
    pub length: Option<u32>,
    pub text: Option<(String, LabelType)>,
    pub id: Option<String>,
}

pub(crate) struct Builder {
    pub direction: String,
    pub vertices: Vec<Vertex>,
    vindex: FxMap<String, usize>,
    pub edges: Vec<Edge>,
    edge_by_id: FxMap<String, usize>,
    indexed: usize,
    user_ids: bool,
    pair_count: FxMap<String, u32>,
    classes: Vec<Class>,
    class_index: FxMap<String, usize>,
    tooltips: Vec<(String, String)>,
    tip_index: FxMap<String, usize>,
    links: Vec<Link>,
    callbacks: Vec<Callback>,
    default_interpolate: Option<String>,
    default_style: Option<Vec<String>>,
    pub acc_title: String,
    pub acc_descr: String,
    pub subgraphs: Vec<Subgraph>,
    sg_index: FxMap<String, usize>,
    members: FxMap<String, String>,
    sub_count: usize,
    fold_ids: HashSet<String>,
    block_ids: Vec<String>,
    shaped: HashSet<String>,
    limits: Limits,
    inherit_dir: bool,
}

const INTERNAL_METADATA_KEYS: [&str; 3] = ["laneRole", "laneIndex", "drawnExtent"];

pub(crate) fn label_type_of(v: Option<&Value>) -> LabelType {
    // `flowLabelType`: anything but `text` and `string` is markdown
    match v {
        Some(Value::String(s)) if s == "string" => LabelType::String,
        Some(Value::String(s)) if s == "text" => LabelType::Text,
        _ => LabelType::Markdown,
    }
}

/// `text` without the quotes around it, if it has both
fn unquote(text: &str) -> &str {
    if text.len() >= 2 && text.starts_with('"') && text.ends_with('"') { &text[1..text.len() - 1] } else { text }
}

fn trim(s: &str) -> &str {
    s.trim_matches(is_js_space)
}

impl Builder {
    pub fn new(limits: Limits, inherit_dir: bool) -> Builder {
        Builder {
            direction: "TB".into(),
            vertices: Vec::new(),
            vindex: FxMap::default(),
            edges: Vec::new(),
            edge_by_id: FxMap::default(),
            indexed: 0,
            user_ids: false,
            pair_count: FxMap::default(),
            classes: Vec::new(),
            class_index: FxMap::default(),
            tooltips: Vec::new(),
            tip_index: FxMap::default(),
            links: Vec::new(),
            callbacks: Vec::new(),
            default_interpolate: None,
            default_style: None,
            acc_title: String::new(),
            acc_descr: String::new(),
            subgraphs: Vec::new(),
            sg_index: FxMap::default(),
            members: FxMap::default(),
            sub_count: 0,
            fold_ids: HashSet::new(),
            block_ids: Vec::new(),
            shaped: HashSet::new(),
            limits,
            inherit_dir,
        }
    }

    pub fn has_vertex(&self, id: &str) -> bool {
        self.vindex.contains_key(id)
    }

    // ---- vertices -------------------------------------------------------------------------

    /// v12 `addVertex`: create the vertex `id` if it is new, then apply `parts` to it.
    pub fn add_vertex(&mut self, id: &str, parts: Parts) -> R<()> {
        if trim(id).is_empty() {
            return Ok(());
        }
        let mut doc = parts.data;
        if let Some(d) = doc.as_mut() {
            for k in INTERNAL_METADATA_KEYS {
                d.remove(k);
            }
        }
        if let (Some(&si), Some(d)) = (self.sg_index.get(id), doc.as_ref()) {
            if !d.is_empty() {
                let sg = &mut self.subgraphs[si];
                let m = sg.metadata.get_or_insert_with(YamlMap::new);
                for (k, v) in d {
                    m.insert(k.clone(), v.clone());
                }
            }
            return Ok(());
        }
        if let Some(ei) = self.edge_named(id) {
            self.edge_target(ei, doc.as_ref());
            return Ok(());
        }
        if doc.as_ref().and_then(|d| d.get("view")).is_some_and(|v| v == "collapsed") {
            self.fold_ids.insert(id.to_string());
        }
        let vi = match self.vindex.get(id) {
            Some(&vi) => vi,
            None => {
                if self.vertices.len() >= self.limits.max_nodes {
                    return Err(format!("Node limit exceeded: the diagram has more than {} nodes.", self.limits.max_nodes));
                }
                let vi = self.vertices.len();
                self.vertices.push(Vertex {
                    id: id.to_string(),
                    text: id.to_string(),
                    label_type: LabelType::Text,
                    r#type: None,
                    styles: Vec::new(),
                    classes: Vec::new(),
                    props: BTreeMap::new(),
                    link: None,
                    link_target: None,
                    icon: None,
                    form: None,
                    pos: None,
                    img: None,
                    constraint: None,
                    pin: None,
                    metadata: None,
                    asset_width: None,
                    asset_height: None,
                    folded: None,
                });
                self.vindex.insert(id.to_string(), vi);
                vi
            }
        };
        // v12's applyParts
        if parts.label.is_some() || parts.typ.is_some() {
            if parts.typ != Some("embed") && !self.shaped.contains(id) {
                self.shaped.insert(id.to_string());
            }
        }
        let v = &mut self.vertices[vi];
        if let Some(label) = parts.label {
            v.label_type = label.ty;
            v.text = unquote(trim(&label.text)).to_string();
        }
        if let Some(t) = parts.typ {
            v.r#type = Some(t);
        }
        if let Some(styles) = parts.styles {
            v.styles.extend(styles);
        }
        if let Some((k, val)) = parts.props {
            v.props.insert(k, val);
        }
        let Some(doc) = doc else { return Ok(()) };
        let m = v.metadata.get_or_insert_with(YamlMap::new);
        for (k, val) in &doc {
            m.insert(k.clone(), val.clone());
        }
        // the metadata `shape`
        if js_truthy(doc.get("shape").unwrap_or(&Value::Null)) {
            match doc.get("shape") {
                Some(Value::String(shape)) => {
                    if *shape != shape.to_lowercase() || shape.contains('_') {
                        return Err(format!("No such shape: {shape}. Shape names should be lowercase."));
                    }
                    match static_shape(shape) {
                        Some(s) => v.r#type = Some(s),
                        None => return Err(format!("No such shape: {shape}.")),
                    }
                }
                other => return Err(format!("No such shape: {}.", other.map(js_string).unwrap_or_default())),
            }
        }
        // label, icon, img
        let doc_label = match doc.get("label") {
            Some(Value::String(s)) => Some(s.as_str()),
            _ => None,
        };
        if let Some(l) = doc.get("label").filter(|l| js_truthy(l)) {
            let text = js_string(l);
            let lt = doc.get("labelType");
            let md = if lt.is_none() { text_md(trim(&text)) } else { None };
            if let Some(md) = md {
                v.text = md.to_string();
                v.label_type = LabelType::Markdown;
            } else {
                v.text = text;
                v.label_type = if lt.is_none() { LabelType::Text } else { label_type_of(lt) };
            }
        }
        for key in ["icon", "img"] {
            let Some(val) = doc.get(key).filter(|x| js_truthy(x)) else { continue };
            let s = js_string(val);
            if key == "icon" {
                v.icon = Some(s);
            } else {
                v.img = Some(s);
            }
            if doc_label.is_none_or(|l| trim(l).is_empty()) && v.text == v.id {
                v.text = String::new();
            }
        }
        for (key, slot) in [("form", &mut v.form), ("pos", &mut v.pos), ("constraint", &mut v.constraint)] {
            if let Some(val) = doc.get(key).filter(|x| js_truthy(x)) {
                *slot = Some(js_string(val));
            }
        }
        for (key, slot) in [("w", &mut v.asset_width), ("h", &mut v.asset_height)] {
            if let Some(val) = doc.get(key).filter(|x| js_truthy(x)) {
                if let Some(f) = js_number(val).filter(|f| f.is_finite()) {
                    *slot = Some(f);
                }
            }
        }
        // the pin: both `x` and `y` integers within 1e9, else nothing (Mermaid warns)
        let integer = |x: Option<&Value>| x.and_then(|x| x.as_f64()).filter(|f| f.fract() == 0.0 && f.abs() <= 1e9).map(|f| f as i64);
        if let (Some(x), Some(y)) = (integer(doc.get("x")), integer(doc.get("y"))) {
            v.pin = Some(Pin { x, y });
        }
        Ok(())
    }

    // ---- edges ----------------------------------------------------------------------------

    /// the index of the edge `id` names (the first one given it), if any
    fn edge_named(&mut self, id: &str) -> Option<usize> {
        if !self.user_ids && !id.starts_with("L_") {
            return None;
        }
        while self.indexed < self.edges.len() {
            let e = &self.edges[self.indexed];
            if !self.edge_by_id.contains_key(&e.id) {
                self.edge_by_id.insert(e.id.clone(), self.indexed);
            }
            self.indexed += 1;
        }
        self.edge_by_id.get(id).copied()
    }

    fn edge_target(&mut self, ei: usize, doc: Option<&YamlMap>) {
        let Some(doc) = doc else { return };
        let edge = &mut self.edges[ei];
        match doc.get("animate") {
            Some(Value::Bool(b)) => edge.animate = Some(*b),
            Some(Value::String(s)) if s == "true" => edge.animate = Some(true),
            Some(Value::String(s)) if s == "false" => edge.animate = Some(false),
            _ => {}
        }
        if let Some(Value::String(a)) = doc.get("animation") {
            if a == "fast" || a == "slow" {
                edge.animation = Some(a.clone());
            }
        }
        if let Some(Value::String(c)) = doc.get("curve") {
            edge.interpolate = Some(c.clone());
        }
        if let Some(f) = doc.get("step").and_then(|s| s.as_f64()) {
            if f.fract() == 0.0 && f > 0.0 && f <= u32::MAX as f64 {
                edge.step = Some(f as u32);
            }
        }
    }

    /// v12 `addLink`: every start to every end; the user id goes to the last-start/first-end pair
    pub fn add_link(&mut self, starts: &[&str], ends: &[&str], info: &LinkInfo) -> R<()> {
        let wanted = self.edges.len().saturating_add(starts.len().saturating_mul(ends.len()));
        if wanted > self.limits.max_edges {
            return Err(format!("Edge limit exceeded: the diagram asks for {wanted} edges, but the limit is {}.", self.limits.max_edges));
        }
        let id = info.id.as_ref().map(|i| i.replacen('@', "", 1));
        let last_start = starts.last().copied();
        let first_end = ends.first().copied();
        self.edges.reserve(starts.len() * ends.len());
        let mut key = String::new();
        for &start in starts {
            for &end in ends {
                let own = if Some(start) == last_start && Some(end) == first_end { id.as_deref() } else { None };
                key.clear();
                key.push_str(start);
                key.push('\0');
                key.push_str(end);
                let count = self.pair_count.get(&key).copied().unwrap_or(0);
                let mut edge = Edge {
                    id: String::new(),
                    is_user_defined_id: false,
                    start: start.to_string(),
                    end: end.to_string(),
                    r#type: info.r#type,
                    stroke: info.stroke,
                    text: String::new(),
                    label_type: LabelType::Text,
                    classes: Vec::new(),
                    length: info.length.map(|l| l.min(10)),
                    style: None,
                    interpolate: self.default_interpolate.clone(),
                    animate: None,
                    animation: None,
                    step: None,
                };
                if let Some((text, ty)) = &info.text {
                    edge.text = unquote(trim(text)).to_string();
                    edge.label_type = *ty;
                }
                match own.filter(|i| self.edge_named(i).is_none()) {
                    Some(i) => {
                        edge.id = i.to_string();
                        edge.is_user_defined_id = true;
                        self.user_ids = true;
                    }
                    None => {
                        edge.id = format!("L_{start}_{end}_{}", if count == 0 { 0 } else { count + 1 });
                    }
                }
                self.edges.push(edge);
                self.pair_count.insert(key.clone(), count + 1);
            }
        }
        Ok(())
    }

    fn edge_at(&self, pos: &str) -> R<usize> {
        let canonical = pos == "0" || (!pos.is_empty() && !pos.starts_with('0') && pos.bytes().all(|b| b.is_ascii_digit()));
        match pos.parse::<usize>() {
            Ok(i) if canonical && i < self.edges.len() => Ok(i),
            _ => Err(format!("linkStyle {pos} refers to a link that does not exist ({} links above it).", self.edges.len())),
        }
    }

    pub fn update_link_interpolate(&mut self, positions: &[String], interpolate: &str) -> R<()> {
        for pos in positions {
            if pos == "default" {
                self.default_interpolate = Some(interpolate.to_string());
            } else {
                let i = self.edge_at(pos)?;
                self.edges[i].interpolate = Some(interpolate.to_string());
            }
        }
        Ok(())
    }

    pub fn update_link(&mut self, positions: &[String], mut style: Vec<String>) -> R<()> {
        // Mermaid shares one array between all the positions, and adds `fill:none` to it once
        let mut targets = Vec::new();
        let mut to_default = false;
        for pos in positions {
            if pos == "default" {
                to_default = true;
                continue;
            }
            let i = self.edge_at(pos)?;
            if !style.is_empty() && !style.iter().any(|s| s.starts_with("fill")) {
                style.push("fill:none".into());
            }
            targets.push(i);
        }
        for i in targets {
            self.edges[i].style = Some(style.clone());
        }
        if to_default {
            self.default_style = Some(style);
        }
        Ok(())
    }

    // ---- classes, clicks and the rest -----------------------------------------------------

    pub fn add_class(&mut self, ids: &str, styles: &[String]) {
        let joined = styles.join(",");
        let style: Vec<String> = if joined.contains("\\,") || joined.contains("§§§") {
            joined.replace("\\,", "§§§").replace(',', ";").replace("§§§", ",").split(';').map(String::from).collect()
        } else {
            joined.split([',', ';']).map(String::from).collect()
        };
        for id in ids.split(',') {
            let ci = match self.class_index.get(id) {
                Some(&c) => c,
                None => {
                    self.classes.push(Class { id: id.to_string(), styles: Vec::new(), text_styles: Vec::new() });
                    self.class_index.insert(id.to_string(), self.classes.len() - 1);
                    self.classes.len() - 1
                }
            };
            let def = &mut self.classes[ci];
            for s in &style {
                if s.contains("color") {
                    def.text_styles.push(s.replacen("fill", "bgFill", 1));
                }
                def.styles.push(s.clone());
            }
        }
    }

    pub fn set_direction(&mut self, dir: &str) {
        let mut d = trim(dir).to_string();
        if d.contains('<') {
            d = "RL".into();
        }
        if d.contains('^') {
            d = "BT".into();
        }
        if d.contains('>') {
            d = "LR".into();
        }
        if d.contains('v') {
            d = "TB".into();
        }
        if d == "TD" {
            d = "TB".into();
        }
        self.direction = d;
    }

    pub fn set_class(&mut self, ids: &str, class: &str) {
        for id in ids.split(',') {
            if let Some(&vi) = self.vindex.get(id) {
                self.vertices[vi].classes.push(class.to_string());
            }
            if let Some(ei) = self.edge_named(id) {
                self.edges[ei].classes.push(class.to_string());
            }
            if let Some(&si) = self.sg_index.get(id) {
                self.subgraphs[si].classes.push(class.to_string());
            }
        }
    }

    pub fn set_tooltip(&mut self, ids: &str, tooltip: &str) {
        for id in ids.split(',') {
            match self.tip_index.get(id) {
                Some(&i) => self.tooltips[i].1 = tooltip.to_string(),
                None => {
                    self.tip_index.insert(id.to_string(), self.tooltips.len());
                    self.tooltips.push((id.to_string(), tooltip.to_string()));
                }
            }
        }
    }

    pub fn set_link(&mut self, ids: &str, url: &str, target: Option<&str>) {
        let trimmed = trim(url);
        for id in ids.split(',') {
            self.links.push(Link { id: id.to_string(), url: trimmed.to_string(), target: target.map(String::from) });
            if let Some(&vi) = self.vindex.get(id) {
                let v = &mut self.vertices[vi];
                v.link = Some(trimmed.to_string());
                v.link_target = target.map(String::from);
            }
        }
        self.set_class(ids, "clickable");
    }

    pub fn set_click_event(&mut self, ids: &str, name: &str, args: Option<&str>) {
        for id in ids.split(',') {
            self.callbacks.push(Callback { id: id.to_string(), name: name.to_string(), args: args.map(String::from) });
        }
        self.set_class(ids, "clickable");
    }

    pub fn set_acc_title(&mut self, text: &str) {
        self.acc_title = text.trim_start_matches(is_js_space).to_string();
    }

    pub fn set_acc_description(&mut self, text: &str) {
        // /\n\s+/g -> \n
        let mut out = String::with_capacity(text.len());
        let mut it = text.char_indices().peekable();
        while let Some((_, c)) = it.next() {
            out.push(c);
            if c == '\n' {
                while it.peek().is_some_and(|(_, n)| is_js_space(*n)) {
                    it.next();
                }
            }
        }
        self.acc_descr = out;
    }

    // ---- subgraphs ------------------------------------------------------------------------

    /// v12 `addSubGraph`; returns the subgraph id.
    pub fn add_subgraph(&mut self, id_text: Option<&Label>, title_is_id: bool, list: &[DocItem], title: Option<&Label>) -> R<String> {
        let mut id: Option<String> = id_text.map(|l| trim(&l.text).to_string());
        if let (Some(it), true) = (id_text, title_is_id) {
            if it.text.chars().any(is_js_space) {
                id = None;
            }
        }
        let (node_list, seen, mut dir) = listed(list);
        if dir.is_none() && self.inherit_dir {
            dir = Some(self.direction.clone());
        }
        let id = match id {
            Some(i) => i,
            None => format!("subGraph{}", self.sub_count),
        };
        self.sub_count += 1;
        let label_type = title.map_or(LabelType::Markdown, |t| t.ty);
        let nodes: Vec<String> = node_list.iter().filter(|n| !self.members.contains_key(**n) && **n != id).map(|n| n.to_string()).collect();
        for n in &nodes {
            self.members.insert(n.clone(), id.clone());
        }
        // a member another, earlier subgraph kept, for swimlane's shared-node warning
        let lost = node_list.iter().any(|n| *n != id && !inside(&self.members, &id, &seen, self.members.get(*n)));
        let existing = self.sg_index.get(&id).copied();
        if lost {
            let target = match existing {
                Some(i) => &mut self.subgraphs[i],
                None => {
                    // the new subgraph is not pushed yet: handled below
                    return self.finish_subgraph(id, title, label_type, nodes, dir, Some(node_list.iter().map(|s| s.to_string()).collect()));
                }
            };
            target.listed.get_or_insert_with(Vec::new).extend(node_list.iter().map(|s| s.to_string()));
        }
        self.finish_subgraph(id, title, label_type, nodes, dir, None)
    }

    fn finish_subgraph(&mut self, id: String, title: Option<&Label>, label_type: LabelType, nodes: Vec<String>, dir: Option<String>, listed: Option<Vec<String>>) -> R<String> {
        match self.sg_index.get(&id).copied() {
            Some(i) => self.subgraphs[i].nodes.extend(nodes),
            None => {
                let sg = Subgraph {
                    id: id.clone(),
                    title: title.map_or(String::new(), |t| trim(&t.text).to_string()),
                    label_type,
                    nodes,
                    classes: Vec::new(),
                    dir,
                    metadata: None,
                    listed,
                };
                self.sg_index.insert(id.clone(), self.subgraphs.len());
                self.subgraphs.push(sg);
            }
        }
        Ok(id)
    }

    // ---- embedded blocks ------------------------------------------------------------------

    pub fn add_embed(&mut self, id: &str) -> R<()> {
        if self.block_ids.iter().any(|b| b == id) {
            return Err(format!("Duplicate block id `{id}`: another `mermaid {id}` block has it."));
        }
        self.block_ids.push(id.to_string());
        Ok(())
    }

    /// after the document: the fold of embedded blocks, and the ids a block shares
    pub fn finish(&mut self) -> R<()> {
        for id in &self.block_ids {
            if self.fold_ids.contains(id) {
                if let Some(&vi) = self.vindex.get(id.as_str()) {
                    self.vertices[vi].folded = Some(true);
                }
            }
        }
        for id in &self.block_ids {
            if self.sg_index.contains_key(id.as_str()) {
                return Err(format!("Duplicate id `{id}`: a subgraph has the id of the `mermaid {id}` block."));
            }
            if self.shaped.contains(id.as_str()) {
                return Err(format!("Duplicate id `{id}`: it names the `mermaid {id}` block, so it cannot also be a node with its own shape or label."));
            }
        }
        Ok(())
    }

    pub fn into_document(self, title: Option<String>, swimlane: bool) -> Document {
        Document {
            direction: self.direction,
            vertices: self.vertices,
            edges: self.edges,
            default_interpolate: self.default_interpolate,
            default_style: self.default_style,
            classes: self.classes,
            subgraphs: self.subgraphs,
            tooltips: self.tooltips,
            links: self.links,
            callbacks: self.callbacks,
            title,
            swimlane,
            acc_title: self.acc_title,
            acc_descr: self.acc_descr,
        }
    }
}

/// `/^`([^`]*)`$/` on a trimmed label: the text inside the backticks
fn text_md(t: &str) -> Option<&str> {
    let inner = t.strip_prefix('`')?.strip_suffix('`')?;
    if inner.contains('`') { None } else { Some(inner) }
}

/// what a subgraph body lists: its ids (each once, no blank one) and its direction
fn listed(list: &[DocItem]) -> (Vec<&str>, HashSet<&str>, Option<String>) {
    let mut seen: HashSet<&str> = HashSet::new();
    let mut nodes: Vec<&str> = Vec::new();
    let mut dir: Option<String> = None;
    let mut add = |item: &str| {
        // lifetimes: `item` is borrowed from `list`
        let _ = item;
    };
    let _ = &mut add;
    for entry in list {
        match entry {
            DocItem::One(s) => push_item(s, &mut seen, &mut nodes),
            DocItem::Dir(d) => dir = Some((*d).to_string()),
            DocItem::Many(v) => v.iter().for_each(|s| push_item(s, &mut seen, &mut nodes)),
        }
    }
    (nodes, seen, dir)
}

fn push_item<'a>(item: &'a str, seen: &mut HashSet<&'a str>, nodes: &mut Vec<&'a str>) {
    if !trim(item).is_empty() && seen.insert(item) {
        nodes.push(item);
    }
}

/// whether the keeper chain of a member reaches the subgraph `id` or one of the ids it lists
fn inside<'m>(members: &'m FxMap<String, String>, id: &str, seen: &HashSet<&str>, mut k: Option<&'m String>) -> bool {
    let mut walked: HashSet<&String> = HashSet::new();
    while let Some(key) = k {
        if walked.contains(key) {
            break;
        }
        if key == id || seen.contains(key.as_str()) {
            return true;
        }
        walked.insert(key);
        k = members.get(key);
    }
    false
}
