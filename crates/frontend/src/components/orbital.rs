use leptos::prelude::*;

#[component]
pub fn Orbital() -> impl IntoView {
    let rotation = RwSignal::new(30.0_f64);
    let spread = RwSignal::new(40.0_f64);
    let orbit_count = RwSignal::new(3_u32);

    view! {
        <div class="orbital-study">
            <div class="orbital-viewport">
                <svg
                    viewBox="0 0 340 240"
                    role="img"
                    aria-label="Procedural orbital geometry"
                >
                    <For
                        each=move || 0..orbit_count.get()
                        key=|index| *index
                        children=move |index| {
                            let angle = move || {
                                rotation.get()
                                    + index as f64
                                    * 180.0
                                    / orbit_count.get() as f64
                            };
                            view! {
                                <ellipse
                                    cx="170"
                                    cy="120"
                                    rx="105"
                                    ry=move || 15.0 + spread.get() * 0.8
                                    fill="none"
                                    stroke=match index % 3 {
                                        0 => "var(--orbital-blue)",
                                        1 => "var(--orbital-ice)",
                                        _ => "var(--orbital-red)",
                                    }
                                    stroke-width="1.2"
                                    transform=move || {
                                        format!(
                                            "rotate({} 170 120)",
                                            angle()
                                        )
                                    }
                                />
                            }
                        }
                    />

                     <circle
                        cx="170"
                        cy="120"
                        r="3"
                        fill="currentColor"
                    />
                </svg>
            </div>

            <div class="orbital-controls">

                <label for="orbit-rotation">
                    "ROTATION / "
                    <span>
                        {move || format!("{:.0}°", rotation.get())}
                    </span>
                </label>

                <input
                    id="orbit-rotation"
                    type="range"
                    min="0"
                    max="360"
                    step="1"
                    prop:value=move || rotation.get().to_string()
                    on:input=move |event| {
                        if let Ok(value) =
                            event_target_value(&event).parse::<f64>()
                        {
                            rotation.set(value);
                        }
                    }
                />

                <label for="orbit-spread">
                    "SPREAD / "
                    <span>
                        {move || format!("{:.0}%", spread.get())}
                    </span>
                </label>

                <input
                    id="orbit-spread"
                    type="range"
                    min="0"
                    max="100"
                    step="1"
                    prop:value=move || spread.get().to_string()
                    on:input=move |event| {
                        if let Ok(value) =
                            event_target_value(&event).parse::<f64>()
                        {
                            spread.set(value);
                        }
                    }
                />

                <label for="orbit-count">
                    "ORBITS / "
                    <span>{move || orbit_count.get()}</span>
                </label>

                <input
                    id="orbit-count"
                    type="range"
                    min="1"
                    max="12"
                    step="1"
                    prop:value=move || orbit_count.get().to_string()
                    on:input=move |event| {
                        if let Ok(value) =
                            event_target_value(&event).parse::<u32>()
                        {
                            orbit_count.set(value.clamp(1, 12));
                        }
                    }
                />

                <button
                    type="button"
                    class="orbital-reset"
                    on:click=move |_| {
                        rotation.set(30.0);
                        spread.set(40.0);
                        orbit_count.set(3);
                    }
                >
                    "RESET PARAMETERS"
                </button>

            </div>
        </div>
    }
}
