use leptos::prelude::*;

use crate::components::{About, Contact, Footer, Header, Hero, Projects, Spectrum};

use crate::audio_session::AudioSession;

#[component]
pub fn App() -> impl IntoView {
    provide_context(AudioSession::new());

    view! {
        <div class="site-shell">
            <a class="skip-link" href="#main">
                "Skip to content"
            </a>
            <Header/>
            <main id="main">
                <Hero/>
                <Spectrum/>
                <Projects/>
                <About/>
                <Contact/>
            </main>
            <Footer/>
        </div>
    }
}
