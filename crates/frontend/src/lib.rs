mod app;
mod audio_session;
mod components;

#[cfg(any(test, all(feature = "hydrate", target_arch = "wasm32")))]
mod harmonic_command;

#[cfg(any(test, all(feature = "hydrate", target_arch = "wasm32")))]
mod harmonic_telemetry;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
mod audio;

pub use app::App;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_body(App);
}
