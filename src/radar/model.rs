use serde::Serialize;

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Axis {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Entry {
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Curve {
    pub name: String,
    pub label: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub markdown: bool,
    pub entries: Vec<Entry>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Options {
    pub show_legend: bool,
    pub ticks: f64,
    /// the value at the outer ring; none: the largest value
    pub max: Option<f64>,
    pub min: f64,
    /// `circle` or `polygon`
    pub graticule: &'static str,
}

/// What Mermaid's radar parser builds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    pub axes: Vec<Axis>,
    pub curves: Vec<Curve>,
    pub options: Options,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
}
