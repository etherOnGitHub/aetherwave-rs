use crate::{audio_session::AudioSession, harmonic_command::HarmonicCommand};
use aetherwave_harmony::{context::HarmonicContext, mode::Mode, pitch::PitchClass};
use leptos::prelude::*;

const ROOTS: [&str; 12] = [
    "C", "C♯", "D", "E♭", "E", "F", "F♯", "G", "A♭", "A", "B♭", "B",
];

#[component]
pub(super) fn Harmony() -> impl IntoView {
    let session = expect_context::<AudioSession>();
    let state = session.harmony;
    let seconds = RwSignal::new(4.0_f32);
    let send = move |command| session.send(command, seconds.get_untracked());
    let relative_disabled = move || state.get().pending() || state.get().uncertain;

    // Buttons reflect confirmed values even when the worklet rejects a request.
    view! {
        <section class="harmony" aria-label="Drone harmony">
            <div class="harmony-row">
                <button disabled=relative_disabled on:click=move |_| send(HarmonicCommand::PreviousFifth)>"← Previous fifth"</button>
                <button disabled=relative_disabled on:click=move |_| send(HarmonicCommand::NextFifth)>"Next fifth →"</button>
                <label>"Glide "
                    <input type="range" min="0" max="60" step="0.5" value="4"
                        on:input=move |ev| if let Ok(value) = event_target_value(&ev).parse() { seconds.set(value); }/>
                    {move || format!("{} s", seconds.get())}
                </label>
            </div>
            <div class="harmony-row" role="group" aria-label="Root">
                {PitchClass::ALL.into_iter().map(|root| view! {
                    <button disabled=move || state.get().pending()
                        aria-pressed=move || (!state.get().uncertain && state.get().target.root == root).to_string()
                        on:click=move |_| send(HarmonicCommand::SetContext(HarmonicContext::new(root, state.get_untracked().target.mode)))>
                        {ROOTS[root.index()]}
                    </button>
                }).collect_view()}
            </div>
            <div class="harmony-row" role="group" aria-label="Mode">
                {Mode::ALL.into_iter().map(|mode| view! {
                    <button disabled=relative_disabled
                        aria-pressed=move || (!state.get().uncertain && state.get().target.mode == mode).to_string()
                        on:click=move |_| send(HarmonicCommand::SetMode(mode))>
                        {format!("{mode:?}")}
                    </button>
                }).collect_view()}
            </div>
            <div role="status">{move || {
                let current = state.get();
                if current.pending() { "Sending change…".to_owned() }
                else if let Some(error) = current.error { error.to_owned() }
                else { format!("Target / {} {:?}", ROOTS[current.target.root.index()], current.target.mode) }
            }}</div>
        </section>
    }
}
