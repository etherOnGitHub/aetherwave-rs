use crate::{audio_session::AudioSession, harmonic_command::HarmonicCommand};
use aetherwave_harmony::{mode::Mode, pitch::PitchClass};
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
    let controls_disabled = move || !state.get().ready();

    view! {
        <section class="harmony" aria-label="Drone harmony">
            <div class="harmony-row" role="group" aria-label="Conductor">
                <button disabled=controls_disabled aria-pressed=move || (!state.get().manual).to_string()
                    on:click=move |_| if state.get_untracked().manual { send(HarmonicCommand::Automatic) }>"Automatic"</button>
                <button disabled=controls_disabled aria-pressed=move || state.get().manual.to_string()
                    on:click=move |_| if !state.get_untracked().manual { send(HarmonicCommand::Manual) }>"Manual"</button>
            </div>
            <div class="harmony-row">
                <button disabled=controls_disabled on:click=move |_| send(HarmonicCommand::PreviousFifth)>"← Previous fifth"</button>
                <button disabled=controls_disabled on:click=move |_| send(HarmonicCommand::NextFifth)>"Next fifth →"</button>
                <label>"Glide "
                    <input type="range" min="0" max="60" step="0.5" value="4"
                        on:input=move |ev| if let Ok(value) = event_target_value(&ev).parse() {
                            seconds.set(value);
                            if !state.get_untracked().manual { send(HarmonicCommand::Manual); }
                        }/>
                    {move || format!("{} s", seconds.get())}
                </label>
            </div>
            <div class="harmony-row" role="group" aria-label="Root">
                {PitchClass::ALL.into_iter().map(|root| view! {
                    <button disabled=controls_disabled aria-pressed=move || {
                        state.get().target
                            .is_some_and(|target| target.root == root)
                            .to_string()
                    }
                    on:click=move |_| send(HarmonicCommand::SetRoot(root))>
                    {ROOTS[root.index()]}
                    </button>
                }).collect_view()}
            </div>
            <div class="harmony-row" role="group" aria-label="Mode">
                {Mode::ALL.into_iter().map(|mode| view! {
                    <button
                        disabled=controls_disabled
                            aria-pressed=move || {
                                state.get().target
                                    .is_some_and(|target| target.mode == mode)
                                    .to_string()
                            }
                            on:click=move |_| {
                                send(HarmonicCommand::SetMode(mode))
                            }
                    >
                        {format!("{mode:?}")}
                    </button>
                }).collect_view()}
            </div>
            <div role="status">
                {move || {
                    let current = state.get();

                    if current.pending() {
                        "Sending change.".to_owned()
                    } else if let Some(error) = current.error {
                        error.to_owned()
                    } else if let Some(target) = current.target {
                        format!(
                            "Target / {} {:?}",
                            ROOTS[target.root.index()],
                            target.mode
                        )
                    } else {
                        "Synchronising with audio engine.".to_owned()
                    }
                }}
            </div>
            <Diagnostics/>
        </section>
    }
}

#[component]
fn Diagnostics() -> impl IntoView {
    let session = expect_context::<AudioSession>();

    view! {
        <div class="diagnostics">
            <p>
                {move || session.telemetry().map_or_else(
                    || "waiting for telemetry".to_owned(),
                    |s| format!(
                        "{} {:?} → {} {:?} | {:.1}% | {} moving | {} samples left",

                        ROOTS[s.settled_context.root.index()],
                        s.settled_context.mode,

                        ROOTS[s.target_context.root.index()],
                        s.target_context.mode,

                        s.progress * 100.0,
                        s.moving_voice_count(),
                        s.remaining_samples
                    )
                )}
            </p>
            <p>{move || session.instrument.get().map(|s| format!("{} voices | {} harmonics | {} fractional",s.mask.count_ones(),s.harmonics,s.fractional))}</p>
            <table>
                <thead>
                    <tr>
                        <th>"Lane"</th>
                        <th>"Hz"</th>
                        <th>"Target Hz"</th>
                        <th>"Cents"</th>
                        <th>"Drone Hz / octaves / gain"</th>
                    </tr>
                </thead>
                <tbody>
                    {(0..aetherwave_harmony::registry::LANE_COUNT)
                        .map(|i| {
                            let voice = Memo::new(move |_| {
                                // Skip silent lanes before subscribing to pitch updates.
                                session.instrument.get()?.active_lane(i)?;
                                session.telemetry().map(|s| s.voices[i])
                            });

                            view! {
                                <tr>
                                    <th scope="row">
                                        {i + 1}
                                    </th>
                                    <td>
                                        {move || voice.get().map(|v| {
                                            format!("{:.2}", v.current_hz)
                                        })}
                                    </td>
                                    <td>
                                        {move || voice.get().map(|v| {
                                            format!("{:.2}", v.target_hz)
                                        })}
                                    </td>
                                    <td>
                                        {move || voice.get().map(|v| {
                                            format!("{:+.1}", v.cents_displacement)
                                        })}
                                    </td>
                                    <td>{move || session.instrument.get().map(|s| {
                                        match s.active_lane(i) {
                                            Some([hz, oct, gain]) => format!("{hz:.2} / {oct:+.2} / {gain:.3}"),
                                            None => "off".to_owned(),
                                        }
                                    })}</td>
                                </tr>
                            }
                        })
                        .collect_view()
                    }
                </tbody>
            </table>
        </div>
    }
}
