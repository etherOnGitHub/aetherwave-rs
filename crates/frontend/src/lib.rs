//! Shared HTML component tree for server rendering and future WASM hydration.
use leptos::prelude::*;

/// Aetherwave's intentionally semantic, keyboard-accessible page.
#[component]
pub fn App() -> impl IntoView {
    view! {
        <div class="site-shell">
            <a class="skip-link" href="#main">"Skip to content"</a>
            <header class="site-header">
                <a class="wordmark" href="#top" aria-label="Aetherwave home">"AETHERWAVE."</a>
                <nav aria-label="Primary navigation">
                    <a href="#work">"WORK"</a>
                    <a href="#about">"ABOUT"</a>
                    <a href="#contact">"CONTACT"</a>
                </nav>
            </header>

            <main id="main">
                <section class="hero" id="top" aria-labelledby="hero-title">
                    <p class="eyebrow">"INDEPENDENT DEVELOPER / UK"</p>
                    <div class="hero-layout">
                        <div>
                            <h1 id="hero-title">"Building beyond the interface."</h1>
                            <p class="hero-subtitle">"SOFTWARE / SYSTEMS / SOUND"</p>
                        </div>
                        <div class="hero-art" aria-hidden="true">
                            <div class="orbit orbit-one"></div>
                            <div class="orbit orbit-two"></div>
                            <div class="orbit orbit-three"></div>
                        </div>
                    </div>
                </section>

                <div class="spectrum" aria-hidden="true"></div>

                <section id="work" class="content-section" aria-labelledby="work-title">
                    <p class="eyebrow">"01 / SELECTED WORK"</p>
                    <h2 id="work-title">"Engineering, with personality."</h2>
                    <div class="project-list">
                        <article class="project"><span>"01"</span><div><h3>"NANOVOX"</h3><p>"Hierarchical voxel rendering experiments."</p></div></article>
                        <article class="project"><span>"02"</span><div><h3>"SIGNAL//FORM"</h3><p>"Digital signal processing and machine learning."</p></div></article>
                        <article class="project"><span>"03"</span><div><h3>"AETHERWAVE"</h3><p>"Rust and WebAssembly-first web engineering."</p></div></article>
                    </div>
                </section>

                <section id="about" class="content-section" aria-labelledby="about-title">
                    <p class="eyebrow">"02 / ABOUT"</p>
                    <h2 id="about-title">"Systems, sound and creative computing."</h2>
                    <p class="body-copy">"I build software across web development, performance engineering, graphics and audio. This website is itself an ongoing engineering experiment."</p>
                </section>

                <section id="contact" class="content-section" aria-labelledby="contact-title">
                    <p class="eyebrow">"03 / CONTACT"</p>
                    <h2 id="contact-title">"Make something interesting."</h2>
                    <p class="body-copy">"Find the source and follow development on " <a href="https://github.com/etherOnGitHub/aetherwave-rs" rel="noopener noreferrer">"GitHub"</a> "."</p>
                </section>
            </main>

            <footer class="site-footer">
                <span>"RUST / WEBASSEMBLY / AETHERWAVE"</span>
                <span class="status-dots" aria-hidden="true"><i></i><i></i></span>
            </footer>
        </div>
    }
}

/// WASM hydration entry point; a later build cycle adds the bootstrapping bundle.
#[cfg(feature = "hydrate")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn hydrate() {
    leptos::mount::hydrate_body(App);
}
