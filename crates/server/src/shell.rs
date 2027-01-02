use aetherwave_frontend::App;
use leptos::prelude::*;
use leptos_meta::MetaTags;

pub fn shell(
    options: LeptosOptions,
    profile: Option<aetherwave_frontend::Profile>,
) -> impl IntoView {
    view! {
        <!DOCTYPE html>
        <html lang="en">
            <head>
                <meta charset="utf-8"/>
                <meta
                    name="viewport"
                    content="width=device-width, initial-scale=1"
                />
                <title>"aetherwave"</title>
                <meta
                    name="description"
                    content="Software, systems, test and sound."
                />
                <link rel="stylesheet" href="/styles.css"/>
                <AutoReload options=options.clone()/>
                <HydrationScripts options/>
                <MetaTags/>
            </head>
            <body>
                <App profile=profile/>
            </body>
        </html>
    }
}
