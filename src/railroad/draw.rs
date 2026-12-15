//! placeholder until the renderer is written
pub struct Rendered {
    pub svg: String,
    pub notes: Vec<String>,
    pub phases: (f64, f64, f64),
}

pub fn render(_src: &str, _theme: &str, _fast: bool) -> Result<Rendered, String> {
    Err("not yet".into())
}
