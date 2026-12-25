use super::AudioControl;
use leptos::prelude::*;

#[component]
pub fn Header() -> impl IntoView {
    view! {
        <header class="site-header">

            <a
                class="wordmark"
                href="#top"
                aria-label="Aetherwave home"
            >
                "AETHERWAVE."
            </a>

            <nav aria-label="Primary navigation">
                <a href="#work">"WORK"</a>
                <a href="#about">"ABOUT"</a>
                <a href="#contact">"CONTACT"</a>
            </nav>
            <AudioControl/>
        </header>
    }
}
