use serde::Serialize;

/// A label as written: plain and quoted text are not markdown
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Text {
    pub text: String,
    pub markdown: bool,
}

/// A point's or a class's styles, validated; absent keys fall back to the theme
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Styles {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub radius: Option<f64>,
    /// as written: `ff0000` keeps its missing `#`
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Point {
    pub label: Text,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub class_name: Option<String>,
    /// the coordinates as lexed (`"0.3"`, `"1"`)
    pub x: String,
    pub y: String,
    pub styles: Styles,
}

/// an axis: the text before `-->` (left / bottom) and after it (right / top)
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Axis {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<Text>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Class {
    pub styles: Styles,
}

/// What Mermaid's quadrant parser builds.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Document {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub acc_title: String,
    pub acc_descr: String,
    /// the four quadrant labels, `quadrant-1` first
    pub quadrants: [Option<Text>; 4],
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_axis: Option<Axis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_axis: Option<Axis>,
    pub points: Vec<Point>,
    /// `classDef`s as `[name, class]` pairs in the order of their first definition
    pub classes: Vec<(String, Class)>,
}
