#[cfg(target_arch = "wasm32")]
mod context;

#[cfg(target_arch = "wasm32")]
mod renderer;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub async fn start_renderer(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
    let context = context::GpuContext::new(canvas)
        .await
        .map_err(|error| JsValue::from_str(&error))?;
    let renderer = renderer::Renderer::new(context);
    renderer
        .render()
        .map_err(|error| JsValue::from_str(&error.to_string()))?;
    Ok(())
}
