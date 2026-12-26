use leptos::prelude::*;

use crate::audio_session::AudioSession;

#[component]
pub fn AudioControl() -> impl IntoView {
    let session = expect_context::<AudioSession>();

    view! {
        <button
            type="button"
            class="audio-control"
            on:click=move |_| session.toggle()
            disabled=move || session.loading()
            aria-pressed=move || session.enabled().to_string()
        >
            {
                move || {
                    if session.loading() {
                        "INITIALISING AUDIO"
                    } else if session.failed() {
                        "RETRY AUDIO"
                    } else if session.enabled() {
                        "SOUND / ON"
                    } else {
                        "SOUND / OFF"
                    }
                }
            }
        </button>
    }
}
