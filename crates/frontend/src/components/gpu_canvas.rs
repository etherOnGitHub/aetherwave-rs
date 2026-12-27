use leptos::{html, prelude::*};

#[component]
pub fn GpuCanvas() -> impl IntoView {
    let canvas_ref = NodeRef::<html::Canvas>::new();
    let ready = RwSignal::new(false);

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use aetherwave_renderer::start_renderer_with_audio;
        use wasm_bindgen_futures::spawn_local;

        let session = expect_context::<crate::audio_session::AudioSession>();

        canvas_ref.on_load(move |canvas| {
            spawn_local(async move {
                match start_renderer_with_audio(canvas, move || session.enabled_untracked()).await {
                    Ok(()) => {
                        ready.set(true);
                    }

                    Err(error) => {
                        web_sys::console::warn_2(
                            &"aetherwave GPU initialisation failed:".into(),
                            &error,
                        );
                    }
                }
            });
        });
    }

    view! {
        <div
            class="gpu-viewport"
            aria-hidden="true"
        >
            <div class="gpu-fallback"></div>
            <canvas
                node_ref=canvas_ref
                class="gpu-canvas"
                class:gpu-ready=move || ready.get()
            ></canvas>
        </div>
    }
}
