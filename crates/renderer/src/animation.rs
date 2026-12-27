use crate::renderer::Renderer;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

// Cancel the queued callback if the component unmounts in a hidden tab.
struct PendingFrame(web_sys::Window, Option<i32>);
impl Drop for PendingFrame {
    fn drop(&mut self) {
        if let Some(id) = self.1 {
            let _ = self.0.cancel_animation_frame(id);
        }
    }
}

async fn next_frame() -> Result<f64, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("Window unavailable"))?;
    let mut pending = PendingFrame(window, None);
    let promise = js_sys::Promise::new(&mut |resolve, reject| match pending
        .0
        .request_animation_frame(&resolve)
    {
        Ok(id) => pending.1 = Some(id),
        Err(error) => {
            let _ = reject.call1(&JsValue::UNDEFINED, &error);
        }
    });

    let timestamp = JsFuture::from(promise).await?;
    pending.1 = None;
    timestamp
        .as_f64()
        .ok_or_else(|| JsValue::from_str("Invalid frame timestamp"))
}

pub async fn run(
    mut renderer: Renderer,
    canvas: web_sys::HtmlCanvasElement,
    audio_enabled: impl Fn() -> bool,
) -> Result<(), JsValue> {
    let start = next_frame().await?;
    // Release GPU resources when the component leaves the DOM.
    loop {
        let timestamp = next_frame().await?;
        if !canvas.is_connected() {
            return Ok(());
        }
        let elapsed = ((timestamp - start) / 1000.0) as f32;
        renderer.update(elapsed, audio_enabled());
        match renderer.render() {
            Ok(()) => {}

            Err(wgpu::SurfaceError::Timeout) => continue,

            Err(error) => {
                return Err(JsValue::from_str(&error.to_string()));
            }
        }
    }
}
