use leptos::prelude::*;

/// Site branding and decorative status indicators.
#[component]
pub fn Footer() -> impl IntoView {
    view! {
        <footer class="site-footer">

            <span>
                "RUST / WEBASSEMBLY / AETHERWAVE"
            </span>

            <span
                class="status-dots"
                aria-hidden="true"
            >
                <i></i>
                <i></i>
            </span>

        </footer>
    }
}
