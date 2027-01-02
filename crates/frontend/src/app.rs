use leptos::prelude::*;

use crate::components::{About, Contact, Footer, Header, Hero, Projects, Spectrum};

use crate::audio_session::AudioSession;

// Values are supplied by the authorised SSR response, never bundled in WASM.
#[derive(Clone, serde::Serialize, serde::Deserialize)]
pub struct Profile {
    pub name: String,
    pub role: String,
    pub work: String,
    pub interests: String,
    pub contact: String,
}

#[component]
pub fn App(profile: Option<Profile>) -> impl IntoView {
    provide_context(AudioSession::new());
    let data = profile
        .as_ref()
        .map(|p| serde_json::to_string(p).expect("profile strings"));
    // Lead with current employment for visitors using the personal link.
    let employment = profile.as_ref().map(|p| p.work.clone());
    provide_context(profile);

    view! {
        <div class="site-shell" data-profile=data>
            <a class="skip-link" href="#main">
                "Skip to content"
            </a>
            <Header/>
            <main id="main">
                <Hero/>
                <Spectrum/>
                {employment.map(|work| view! {
                    <section class="content-section current-role" aria-labelledby="role-title">
                        <p class="eyebrow">"00 / CURRENT ROLE"</p>
                        <h2 id="role-title">"Quality assurance and test automation"</h2>
                        <p class="body-copy">{work}</p>
                    </section>
                })}
                <Projects/>
                <About/>
                <Contact/>
            </main>
            <Footer/>
        </div>
    }
}
