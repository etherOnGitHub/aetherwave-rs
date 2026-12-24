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
                        "SOFTWARE / SYSTEMS / SOUND"
                    </p>
                </div>

                // Decorative artwork, excluded from screen readers.
                <div class="hero-art" aria-hidden="true">
                    <div class="orbit orbit-one"></div>
                    <div class="orbit orbit-two"></div>
                    <div class="orbit orbit-three"></div>
                </div>
            </div>
        </section>
    }
}
