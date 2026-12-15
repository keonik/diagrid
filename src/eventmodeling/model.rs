//! The event model as Mermaid 13's parser builds it: frames in source order, entities, data
//! blocks, notes and `gwt` specifications, and the text statements. Serialized with `serde` it
//! is the JSON Mermaid builds (minus AST ids, warnings and source ranges).

use serde::Serialize;

/// Data written inline after a frame or as a `data` or `note` block: the text between the
/// braces or quotes, dedented and trimmed.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Data {
    pub text: String,
    /// the data type written between backticks (`json`, ...)
    #[serde(skip_serializing_if = "Option::is_none", rename = "type")]
    pub r#type: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    /// the id as written, one to three digits
    pub id: String,
    /// `rf` / `resetframe`: no relation is inferred to it
    pub reset: bool,
    /// `ui`, `pcr`, `cmd`, `rmo` or `evt`
    pub kind: String,
    /// the kind as written (`processor`, `pcr`, ...)
    pub keyword: String,
    /// the qualified name as written
    pub name: String,
    /// the `->>` source ids, in order, repeats kept
    pub sources: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data_ref: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub data: Option<Data>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entity {
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct DataBlock {
    pub name: String,
    pub data: Data,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Note {
    pub frame: String,
    pub data: Data,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct GwtStep {
    pub kind: String,
    pub keyword: String,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Gwt {
    pub frame: String,
    pub given: Vec<GwtStep>,
    pub when: Vec<GwtStep>,
    pub then: Vec<GwtStep>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub frames: Vec<Frame>,
    pub entities: Vec<Entity>,
    pub data_blocks: Vec<DataBlock>,
    pub notes: Vec<Note>,
    pub gwts: Vec<Gwt>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}
