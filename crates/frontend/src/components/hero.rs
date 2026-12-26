use super::GpuCanvas;
use leptos::prelude::*;

// Mount the instrument only after the visitor enables browser audio.
#[component]
fn Instrument() -> impl IntoView {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let session = expect_context::<crate::audio_session::AudioSession>();
        return move || {
            session
                .enabled()
                .then(|| view! { <super::harmony::Harmony/> })
        };
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        move || None::<()>
    }
}

/// Homepage introduction and GPU artwork.
#[component]
pub fn Hero() -> impl IntoView {
    view! {
        <section
            class="hero"
            id="top"
            aria-labelledby="hero-title"
        >
            <GpuCanvas/>
            <div class="hero-content">
                <p class="eyebrow">
                "INDEPENDENT DEVELOPER / UK"
                </p>
                <div class="hero-layout">
                    <div>
                        <h1 id="hero-title">
                            "Building beyond the interface."
                        </h1>

                        <p class="hero-subtitle">
                            "SOFTWARE / SYSTEMS / TEST / SOUND"
                        </p>
                    </div>
                </div>
                <Instrument/>
            </div>
        </section>
    }
}
