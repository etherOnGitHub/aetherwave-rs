use super::Orbital;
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
                <Orbital/>
            </div>
        </section>
    }
}
