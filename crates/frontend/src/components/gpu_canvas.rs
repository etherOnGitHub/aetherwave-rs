use leptos::{html, prelude::*};

#[component]
pub fn GpuCanvas() -> impl IntoView {
    let canvas_ref = NodeRef::<html::Canvas>::new();
    let ready = RwSignal::new(false);

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    {
        use aetherwave_renderer::prepare_renderer;
        use leptos::task::spawn_local_scoped_with_cancellation;
        let session = expect_context::<crate::audio_session::AudioSession>();

        canvas_ref.on_load(move |canvas| {
            spawn_local_scoped_with_cancellation(async move {
                let result = async {
                    let animation =
                        prepare_renderer(canvas, move || session.enabled_untracked()).await?;
                    let _ = ready.try_set(true);
                    animation.await
                }
                .await;
                if let Err(error) = result {
                    let _ = ready.try_set(false);
                    web_sys::console::warn_2(&"aetherwave GPU unavailable".into(), &error);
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
