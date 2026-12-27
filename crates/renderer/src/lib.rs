#[cfg(target_arch = "wasm32")]
mod context;

#[cfg(target_arch = "wasm32")]
mod renderer;

#[cfg(target_arch = "wasm32")]
mod uniforms;

#[cfg(target_arch = "wasm32")]
mod animation;

#[cfg(target_arch = "wasm32")]
mod resolution;

#[cfg(target_arch = "wasm32")]
use wasm_bindgen::prelude::*;

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen]
pub async fn start_renderer(canvas: web_sys::HtmlCanvasElement) -> Result<(), JsValue> {
    start_renderer_with_audio(canvas, || false).await
}

#[cfg(target_arch = "wasm32")]
pub async fn start_renderer_with_audio(
    canvas: web_sys::HtmlCanvasElement,
    audio_enabled: impl Fn() -> bool + 'static,
) -> Result<(), JsValue> {
    let context = context::GpuContext::new(canvas)
        .await
        .map_err(|error| JsValue::from_str(&error))?;
    let renderer = renderer::Renderer::new(context);
    renderer
        .render()
        .map_err(|error| JsValue::from_str(&error.to_string()))?;

    let reduced_motion = web_sys::window()
        .and_then(|window| {
            window
                .match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|query| query.matches());

    if !reduced_motion {
        wasm_bindgen_futures::spawn_local(async move {
            if let Err(error) = animation::run(renderer, audio_enabled).await {
                web_sys::console::error_2(&"aetherwave animation stopped".into(), &error);
            }
        });
    }

    Ok(())
}
