use leptos::prelude::*;

#[component]
pub fn AudioControl() -> impl IntoView {
    let enabled = RwSignal::new(false);
    let loading = RwSignal::new(false);
    let failed = RwSignal::new(false);

    #[cfg(all(feature = "hydrate", target_arch = "wasm32"))]
    let toggle = {
        use crate::audio::BrowserAudio;
        use std::{cell::RefCell, rc::Rc};
        use wasm_bindgen_futures::spawn_local;

        let engine = Rc::new(RefCell::new(None::<BrowserAudio>));

        move |_| {
            if loading.get_untracked() {
                return;
            }

            if let Some(audio) = engine.borrow().as_ref() {
                let next = !enabled.get_untracked();

                match audio.set_gain(if next { 0.1 } else { 0.0 }) {
                    Ok(()) => enabled.set(next),
                    Err(_) => failed.set(true),
                }
                return;
            }
            loading.set(true);
            failed.set(false);

            let engine = Rc::clone(&engine);

            spawn_local(async move {
                match BrowserAudio::new().await {
                    Ok(audio) => match audio.set_gain(0.1) {
                        Ok(()) => {
                            *engine.borrow_mut() = Some(audio);
                            enabled.set(true);
                        }
                        Err(error) => {
                            failed.set(true);
                            web_sys::console::error_1(&error);
                        }
                    },
                    Err(error) => {
                        failed.set(true);
                        web_sys::console::error_1(&error);
                    }
                }
                loading.set(false);
            });
        }
    };

    #[cfg(not(all(feature = "hydrate", target_arch = "wasm32")))]
    let toggle = |_| {};

    view! {
        <button
            type="button"
            class="audio-control"
            on:click=toggle
            disabled=move || loading.get()
            aria-pressed=move || enabled.get().to_string()
        >
            {move || {
                if loading.get() {
                    "INITIALISING AUDIO"
                } else if failed.get() {
                    "RETRY AUDIO"
                } else if enabled.get() {
                    "SOUND / ON"
                } else {
                    "SOUND / OFF"
                }
            }}
        </button>
    }
}
