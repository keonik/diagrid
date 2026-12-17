//! The JavaScript surface of the WebAssembly build. Three string-in, string-out functions; a
//! failure is thrown as a JS `Error` carrying eel's message.

use wasm_bindgen::prelude::*;

fn js(e: String) -> JsError {
    JsError::new(&e)
}

/// the diagram as SVG; `theme` is a preset name ("" for the default)
#[wasm_bindgen(js_name = render_svg)]
pub fn render_svg(src: &str, theme: &str) -> Result<String, JsError> {
    crate::api::render_svg(src, theme).map_err(js)
}

/// the diagram as the JSON of an Excalidraw scene
#[wasm_bindgen(js_name = to_excalidraw)]
pub fn to_excalidraw(src: &str) -> Result<String, JsError> {
    crate::api::to_excalidraw(src).map_err(js)
}

/// the diagram as SVG with its Excalidraw scene embedded (`.excalidraw.svg`)
#[wasm_bindgen(js_name = to_excalidraw_svg)]
pub fn to_excalidraw_svg(src: &str, theme: &str) -> Result<String, JsError> {
    crate::api::to_excalidraw_svg(src, theme).map_err(js)
}
