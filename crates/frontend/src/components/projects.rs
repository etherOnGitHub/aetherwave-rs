use leptos::prelude::*;

/// Selected projects displayed on the homepage.
#[component]
pub fn Projects() -> impl IntoView {
    view! {
        <section
            id="work"
            class="content-section"
            aria-labelledby="work-title"
        >
            <p class="eyebrow">
                "01 / SELECTED WORK"
            </p>

            <h2 id="work-title">
                "Pixels, sound and the code behind them."
            </h2>

            <div class="project-list">

                <article class="project">
                    <span>"01"</span>
                    <div>
                        <h3>"NANOVOX"</h3>
                        <p>
                            "How much of a Minecraft world can the renderer skip? I’m experimenting with grouping blocks into larger regions so the GPU can rule out whole sections of terrain before drawing them."
                        </p>
                    </div>
                </article>

                <article class="project">
                    <span>"02"</span>
                    <div>
                        <h3>"SIGNAL//FORM"</h3>
                        <p>
                            "I built a local audio pipeline that splits a recording into frequencies, then uses a neural network to decide which parts of the sound to emphasise or suppress. I can bypass the processing to hear exactly what changed."
                        </p>
                        <a href="https://github.com/etherongithub/signal--form">"Explore SIGNAL//FORM on GitHub"</a>
                    </div>
                </article>

                <article class="project">
                    <span>"03"</span>
                    <div>
                        <h3>"AETHERWAVE"</h3>
                        <p>
                            "You're playing the third project. Turn on sound and linger over a link. Listen for the notes that hold steady while others slide into place. A Rust synthesiser running in your browser generates the sound as you go."
                        </p>
                        <a href="#top">"Return to the instrument"</a>
                    </div>
                </article>

            </div>
        </section>
    }
}
