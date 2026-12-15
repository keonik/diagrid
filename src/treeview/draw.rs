pub struct Rendered {
    pub svg: String,
    pub notes: Vec<String>,
    pub phases: (f64, f64, f64),
}
pub fn render(_: &str, _: &str, _: bool) -> Result<Rendered, String> { Err("todo".into()) }
pub fn render_document(_: &super::Document, _: &str, _: bool) -> Result<Rendered, String> { Err("todo".into()) }
