//! The gantt model: what Mermaid 13's parser makes of the text (`diagram-gantt`'s `GanttModel`):
//! the raw data of v12's gantt DB, nothing scheduled. Serialized with `serde` it is the JSON
//! Mermaid builds, minus the source text, AST ids, warnings and source ranges.

use serde::Serialize;

/// one `section <name>`: the name as written after `section `
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Section {
    pub text: String,
}

/// one task, as v12's `addTask` recorded it: nothing is scheduled. The data after `:` is split on
/// `,`; leading tags are taken off (any order), the rest are the `fields`, trimmed.
///
/// | fields | id         | start                    | end |
/// | ------ | ---------- | ------------------------ | --- |
/// | 1      | `task<n>`  | the previous task's end  | 1st |
/// | 2      | `task<n>`  | 1st                      | 2nd |
/// | 3      | 1st        | 2nd                      | 3rd |
/// | 4+     | `''`       | 2nd                      | 3rd (a schedule error) |
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Task {
    pub id: String,
    /// the text before `:`, trailing blanks kept
    pub text: String,
    /// `active`, `done`, `crit`, `milestone`, `vert`, each once, in the order written
    pub tags: Vec<String>,
    pub fields: Vec<String>,
    pub end: String,
    /// index into [`Document::sections`]; none before the first section
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<usize>,
    /// a date in `dateFormat`, or `after <ids>`; none with one field (the task starts where the
    /// task before it ends)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<String>,
    /// the id of the task written before this one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub prev_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Call {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub args: Option<String>,
}

/// `click <ids> href "<url>"` and/or `call <fn>(<args>)`
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Click {
    pub ids: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub href: Option<String>,
    #[serde(rename = "call", skip_serializing_if = "Option::is_none")]
    pub call: Option<Call>,
    /// how many tasks were written before this click (a click names the latest task with each id
    /// written before it)
    #[serde(skip)]
    pub after_tasks: usize,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub acc_title: String,
    pub acc_descr: String,
    /// `dateFormat <format>`, the last one; empty when none
    pub date_format: String,
    pub axis_format: String,
    pub today_marker: String,
    /// lower-cased tokens split on blanks and commas, each once, over every line
    pub includes: Vec<String>,
    pub excludes: Vec<String>,
    pub inclusive_end_dates: bool,
    pub top_axis: bool,
    /// `friday` or `saturday`
    pub weekend: String,
    pub sections: Vec<Section>,
    pub tasks: Vec<Task>,
    pub clicks: Vec<Click>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tick_interval: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weekday: Option<String>,
}
