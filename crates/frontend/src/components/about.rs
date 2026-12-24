use leptos::prelude::*;

/// Personal introduction and engineering interests.
#[component]
pub fn About() -> impl IntoView {
    view! {
        <section
            id="about"
            class="content-section"
            aria-labelledby="about-title"
        >
            <p class="eyebrow">
                "02 / ABOUT"
            </p>

            <h2 id="about-title">
                "Systems, sound and creative computing."
            </h2>

            <p class="body-copy">
                "I build software across web development, performance engineering, graphics and audio. This website is itself an ongoing engineering experiment."
            </p>
        </section>
    }
}
