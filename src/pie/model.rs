use serde::Serialize;

/// One `"label" : value` section: the first occurrence of its label.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Section {
    /// the label as written, quotes removed and `\x` unescaped (a markdown label keeps its backticks)
    pub label: String,
    /// the label was written as a markdown string
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    pub value: f64,
}

/// What Mermaid's pie parser builds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub show_data: bool,
    pub sections: Vec<Section>,
    /// the in-text `title` if not empty, else the front matter's
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}
