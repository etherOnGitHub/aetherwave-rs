mod app;
mod audio_session;
mod components;

#[cfg(any(test, all(feature = "hydrate", target_arch = "wasm32")))]
mod harmonic_command;

#[cfg(any(test, all(feature = "hydrate", target_arch = "wasm32")))]
mod harmonic_telemetry;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
mod audio;

pub use app::{App, Profile};

// Start observing only after Leptos has matched the server-rendered text.
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
mod ghost;
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
mod infrared;
#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
mod interactions;

#[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    let profile = leptos::prelude::document()
        .query_selector(".site-shell")
        .ok()
        .flatten()
        .and_then(|el| el.get_attribute("data-profile"))
        .and_then(|json| serde_json::from_str(&json).ok());
    leptos::mount::hydrate_body(move || leptos::view! { <App profile=profile/> });
    ghost::observe();
}
