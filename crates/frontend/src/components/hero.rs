use super::GpuCanvas;
use leptos::prelude::*;

/// Homepage introduction and decorative orbital artwork.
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
            </div>
        </section>
    }
}
