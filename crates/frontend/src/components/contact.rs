use leptos::prelude::*;

/// Contact information and external profile links.
#[component]
pub fn Contact() -> impl IntoView {
    view! {
        <section
            id="contact"
            class="content-section"
            aria-labelledby="contact-title"
        >
            <p class="eyebrow">
                "03 / CONTACT"
            </p>

            <h2 id="contact-title">
                "Make something interesting."
            </h2>

            <p class="body-copy">
                "Find the source and follow development on "

                <a
                    href="https://github.com/etherOnGitHub/aetherwave-rs"
                    rel="noopener noreferrer"
                >
                    "GitHub"
                </a>

                "."
            </p>
        </section>
    }
}
