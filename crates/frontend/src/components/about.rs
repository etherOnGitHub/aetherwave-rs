use leptos::prelude::*;

/// Personal introduction and engineering interests.
#[component]
pub fn About() -> impl IntoView {
    let profile = expect_context::<Option<crate::Profile>>();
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
                "I test software by day and build instruments after hours."
            </h2>

            {profile.is_none().then(|| view! {
                <p class="body-copy">
                    "I'm a QA apprentice based in North West England. I work with developers and product analysts to turn requirements into testable examples, then use Cypress, Cucumber and TypeScript to automate regression checks."
                </p>
            })}
            <p class="body-copy">
                {profile.map(|p| p.interests).unwrap_or_else(|| "Outside work, I've spent years making music in FL Studio. Lately I've been building my own instruments in Rust. Aetherwave started with a question I usually ask when I'm working on a track. What would that movement sound like?".into())}
            </p>
        </section>
    }
}
