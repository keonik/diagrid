//! The Wardley map model, as Mermaid 13's parser builds it (`wardleyParser.ts` `populateDb`,
//! `wardleyBuilder.ts`). Positions are percentages, 0 to 100: `x` is evolution, `y` visibility.
//! Serialized with `serde` it is the JSON Mermaid builds, minus AST ids, warnings and ranges.

use serde::{Serialize, Serializer};

fn num<S: Serializer>(v: &f64, s: S) -> Result<S::Ok, S::Error> {
    if v.fract() == 0.0 && v.abs() < 9.0e15 {
        s.serialize_i64(*v as i64)
    } else {
        s.serialize_f64(*v)
    }
}

fn nums<S: Serializer>(v: &[f64], s: S) -> Result<S::Ok, S::Error> {
    use serde::ser::SerializeSeq;
    let mut seq = s.serialize_seq(Some(v.len()))?;
    for x in v {
        if x.fract() == 0.0 && x.abs() < 9.0e15 {
            seq.serialize_element(&(*x as i64))?;
        } else {
            seq.serialize_element(x)?;
        }
    }
    seq.end()
}

fn opt_num<S: Serializer>(v: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
    match v {
        Some(v) => num(v, s),
        None => s.serialize_none(),
    }
}

/// a drawn text as the label rule reads it; `markdown` marks a double-quoted markdown string
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Label {
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown: Option<bool>,
}

impl Label {
    pub(crate) fn plain(text: impl Into<String>) -> Label {
        Label { text: text.into(), markdown: None }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Node {
    pub id: String,
    pub label: String,
    pub drawn: Label,
    #[serde(serialize_with = "num")]
    pub x: f64,
    #[serde(serialize_with = "num")]
    pub y: f64,
    #[serde(rename = "className")]
    pub class_name: String,
    #[serde(rename = "labelOffsetX", skip_serializing_if = "Option::is_none", serialize_with = "opt_num")]
    pub label_offset_x: Option<f64>,
    #[serde(rename = "labelOffsetY", skip_serializing_if = "Option::is_none", serialize_with = "opt_num")]
    pub label_offset_y: Option<f64>,
    pub inertia: bool,
    #[serde(rename = "sourceStrategy", skip_serializing_if = "Option::is_none")]
    pub source_strategy: Option<String>,
    #[serde(rename = "inPipeline")]
    pub in_pipeline: bool,
    #[serde(rename = "isPipelineParent")]
    pub is_pipeline_parent: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Link {
    pub source: String,
    pub target: String,
    pub dashed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub drawn: Option<Label>,
    /// `forward`, `backward` or `bidirectional`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flow: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Trend {
    #[serde(rename = "nodeId")]
    pub node_id: String,
    #[serde(rename = "targetX", serialize_with = "num")]
    pub target_x: f64,
    #[serde(rename = "targetY", serialize_with = "num")]
    pub target_y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pipeline {
    #[serde(rename = "nodeId")]
    pub node_id: String,
    #[serde(rename = "componentIds")]
    pub component_ids: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Note {
    pub text: String,
    pub drawn: Label,
    #[serde(serialize_with = "num")]
    pub x: f64,
    #[serde(serialize_with = "num")]
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Annotation {
    #[serde(serialize_with = "num")]
    pub number: f64,
    #[serde(serialize_with = "num")]
    pub x: f64,
    #[serde(serialize_with = "num")]
    pub y: f64,
    pub text: String,
    pub drawn: Label,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Accelerator {
    pub name: String,
    pub drawn: Label,
    #[serde(serialize_with = "num")]
    pub x: f64,
    #[serde(serialize_with = "num")]
    pub y: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Evolution {
    pub stages: Vec<String>,
    pub drawn: Vec<Label>,
    #[serde(serialize_with = "nums")]
    pub boundaries: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Size {
    #[serde(serialize_with = "num")]
    pub width: f64,
    #[serde(serialize_with = "num")]
    pub height: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Point {
    #[serde(serialize_with = "num")]
    pub x: f64,
    #[serde(serialize_with = "num")]
    pub y: f64,
}

/// An error or a warning, at a 1-based line of the source.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    pub error: bool,
    pub code: &'static str,
    pub message: String,
    /// the 1-based line of the source where it starts
    pub line: usize,
    /// the offset in the source where it starts
    pub at: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Document {
    pub nodes: Vec<Node>,
    pub links: Vec<Link>,
    pub trends: Vec<Trend>,
    pub pipelines: Vec<Pipeline>,
    pub notes: Vec<Note>,
    pub annotations: Vec<Annotation>,
    #[serde(rename = "annotationsBox", skip_serializing_if = "Option::is_none")]
    pub annotations_box: Option<Point>,
    pub accelerators: Vec<Accelerator>,
    pub deaccelerators: Vec<Accelerator>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub evolution: Option<Evolution>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub size: Option<Size>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "drawnTitle", skip_serializing_if = "Option::is_none")]
    pub drawn_title: Option<Label>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
    /// warnings in source order (not in the serialized model)
    #[serde(skip)]
    pub warnings: Vec<Diagnostic>,
}
