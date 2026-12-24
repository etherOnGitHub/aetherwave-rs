use leptos::prelude::*;

use crate::components::{About, Contact, Footer, Header, Hero, Projects, Spectrum};

#[component]
pub fn App() -> impl IntoView {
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
