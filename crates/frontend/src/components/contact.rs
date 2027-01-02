use leptos::prelude::*;

/// Contact information and external profile links.
#[component]
pub fn Contact() -> impl IntoView {
    let profile = expect_context::<Option<crate::Profile>>();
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
                {if profile.is_some() { "Let’s talk about engineering." } else { "Found a bug or heard something interesting?" }}
            </h2>
            {profile.map(|p| view! {
                <p class="body-copy">{p.contact}</p>
                <a href="https://github.com/etherOnGitHub">"View my GitHub profile"</a>
            })}

            <p class="body-copy">
                "You can "
                <a href="https://github.com/etherOnGitHub/aetherwave-rs/issues">"report an issue"</a>
                " or browse the "

                <a
                    href="https://github.com/etherOnGitHub/aetherwave-rs"
                    rel="noopener noreferrer"
                >
                    "source on GitHub"
                </a>

                "."
            </p>
        </section>
    }
}
