//! The model a sequence diagram parses to: what Mermaid 13's `SequenceModel` holds (serialized
//! with `serde` it is the JSON Mermaid builds, minus AST ids and warnings): participants in
//! first-mention order, boxes, and one ordered statement list in which fragments and `rect`
//! blocks nest their own statements.

use serde::Serialize;
use serde_json::{Map, Value};

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Participant {
    pub id: String,
    /// the description: the alias when one was given, else the id
    pub label: String,
    /// `participant`, `actor`, `boundary`, `control`, `entity`, `database`, `collections`, `queue`
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    /// index into [`Document::boxes`]
    #[serde(rename = "box", skip_serializing_if = "Option::is_none")]
    pub box_index: Option<usize>,
    /// the ordinal (in source order) of the message that creates it
    #[serde(rename = "createdBy", skip_serializing_if = "Option::is_none")]
    pub created_by: Option<usize>,
    /// the ordinal of the message that destroys it
    #[serde(rename = "destroyedBy", skip_serializing_if = "Option::is_none")]
    pub destroyed_by: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub links: Option<Map<String, Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub properties: Option<Map<String, Value>>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct SeqBox {
    pub label: String,
    /// as written; none is transparent
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    pub participants: Vec<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Message {
    pub from: String,
    pub to: String,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    /// Mermaid's line type, lower-cased: `solid` is `->>`, `dotted_open` `-->`, ...
    pub arrow: &'static str,
    /// `activate` for the `+` shorthand, `deactivate` for `-`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub activation: Option<&'static str>,
    /// central connection `()`: `to`, `from` or `both`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub central: Option<&'static str>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Note {
    /// `left`, `right` or `over`
    pub placement: &'static str,
    pub participants: Vec<String>,
    pub text: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Section {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrap: Option<bool>,
    pub statements: Vec<Statement>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Statement {
    Message(Message),
    Note(Note),
    Activation {
        participant: String,
        active: bool,
    },
    Fragment {
        /// `loop`, `alt`, `opt`, `par`, `par_over`, `critical`, `break`
        fragment: &'static str,
        sections: Vec<Section>,
    },
    Rect {
        color: String,
        statements: Vec<Statement>,
    },
    Autonumber {
        #[serde(skip_serializing_if = "Option::is_none")]
        start: Option<f64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        step: Option<f64>,
        visible: bool,
    },
}

#[derive(Clone, Debug, Serialize, PartialEq)]
pub struct Document {
    pub participants: Vec<Participant>,
    pub boxes: Vec<SeqBox>,
    pub statements: Vec<Statement>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(rename = "accTitle")]
    pub acc_title: String,
    #[serde(rename = "accDescr")]
    pub acc_descr: String,
}
