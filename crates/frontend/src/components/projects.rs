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
                "Engineering, with personality."
            </h2>

            <div class="project-list">

                <article class="project">
                    <span>"01"</span>
                    <div>
                        <h3>"NANOVOX"</h3>
                        <p>
                            "Hierarchical voxel rendering experiments."
                        </p>
                    </div>
                </article>

                <article class="project">
                    <span>"02"</span>
                    <div>
                        <h3>"SIGNAL//FORM"</h3>
                        <p>
                            "Digital signal processing and machine learning."
                        </p>
                    </div>
                </article>

                <article class="project">
                    <span>"03"</span>
                    <div>
                        <h3>"AETHERWAVE"</h3>
                        <p>
                            "Rust and WebAssembly-first web engineering."
                        </p>
                    </div>
                </article>

            </div>
        </section>
    }
}
