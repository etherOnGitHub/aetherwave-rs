use super::GpuCanvas;
use leptos::prelude::*;

// Mount the instrument only after the visitor enables browser audio.
#[component]
fn Instrument() -> impl IntoView {
    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        let session = expect_context::<crate::audio_session::AudioSession>();
        let private = expect_context::<Option<crate::Profile>>().is_some();
        return move || {
            (private && session.enabled()).then(|| {
                view! {
                    <details class="instrument-panel">
                        <summary>"Harmony controls"</summary>
                        <super::harmony::Harmony/>
                    </details>
                }
            })
        };
    }
    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    {
        move || None::<()>
    }
}

/// Homepage introduction and GPU artwork.
#[component]
pub fn Hero() -> impl IntoView {
    let profile = expect_context::<Option<crate::Profile>>();
    let private = profile.is_some();
    let label = profile
        .as_ref()
        .map(|p| p.role.clone())
        .unwrap_or_else(|| "INDEPENDENT DEVELOPER / UK".into());
    view! {
        <section
            class="hero"
            id="top"
            aria-labelledby="hero-title"
        >
            <GpuCanvas/>
            <div class="hero-content">
                <p class="eyebrow">
                {label}
                </p>
                <div class="hero-layout" class:portrait-layout=private>
                    <div>
                        <h1 id="hero-title">
                            {profile.map_or_else(|| "Building beyond the interface.".to_owned(), |p| p.name)
                                .split_whitespace().enumerate().map(|(i, word)| view! {
                                    {if i == 0 { "" } else { " " }}<span class="decode">{word.to_owned()}</span>
                                }).collect_view()}
                        </h1>

                        <p class="hero-subtitle">
                            "SOFTWARE / SYSTEMS / TEST / SOUND"
                        </p>
                    </div>
                    {private.then(|| view! {
                        <img class="portrait" src="portrait.jpg" alt="" width="800" height="800"/>
                    })}
                </div>
                // Keep a stable canvas in both versions, even before sound is enabled.
                <canvas class="infrared" width="640" height="96" aria-hidden="true"></canvas>
                <Instrument/>
            </div>
        </section>
    }
}
