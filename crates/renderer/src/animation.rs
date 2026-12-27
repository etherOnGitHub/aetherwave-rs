use crate::renderer::Renderer;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::JsFuture;

async fn next_frame() -> Result<f64, JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("Window unavailiable"))?;
    let promise = js_sys::Promise::new(&mut |resolve, reject| {
        if let Err(error) = window.request_animation_frame(&resolve) {
            let _ = reject.call1(&JsValue::UNDEFINED, &error);
        }
    });

    JsFuture::from(promise)
        .await?
        .as_f64()
        .ok_or_else(|| JsValue::from_str("Invalid frame timestamp"))
}

pub async fn run(mut renderer: Renderer, audio_enabled: impl Fn() -> bool) -> Result<(), JsValue> {
    let start = next_frame().await?;
    loop {
        let timestamp = next_frame().await?;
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
