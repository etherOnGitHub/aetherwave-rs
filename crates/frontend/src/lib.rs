mod app;
mod components;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
mod audio;

pub use app::App;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_body(App);
}
