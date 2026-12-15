use serde::Serialize;

/// One point of a plot: v12's `[x, y]` pair
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Datum {
    /// a category, or a number as text (`"1.5"`) on a linear axis
    pub x: String,
    /// absent for a category the plot has no value for
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Plot {
    /// `bar` or `line`
    pub kind: &'static str,
    /// trimmed; empty for an unnamed plot
    pub name: String,
    /// position among the plots, from 0
    pub index: usize,
    /// the values as written
    pub values: Vec<f64>,
    /// the points computed against the x axis this plot saw
    pub data: Vec<Datum>,
    /// a line's point labels, when one is not empty
    #[serde(skip_serializing_if = "Option::is_none")]
    pub point_labels: Option<Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum XAxis {
    /// categories (`x-axis [a, b]`), duplicates kept
    Band { title: String, categories: Vec<String> },
    /// a numeric range
    Linear { title: String, min: f64, max: f64 },
}

impl XAxis {
    pub fn title(&self) -> &str {
        match self {
            XAxis::Band { title, .. } | XAxis::Linear { title, .. } => title,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct YAxis {
    pub kind: &'static str,
    pub title: String,
    pub min: f64,
    pub max: f64,
    /// a `y-axis` gave the range (else it spans the plots' values)
    pub explicit: bool,
}

/// What Mermaid's XY chart parser builds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    /// `vertical` or `horizontal`, from the last header that gives one
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orientation: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
    pub x_axis: XAxis,
    pub y_axis: YAxis,
    pub plots: Vec<Plot>,
    /// texts written as a quoted markdown string, as the model holds them (with backticks)
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown_strings: Option<Vec<String>>,
}
