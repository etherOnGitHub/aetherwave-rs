use aetherwave_frontend::App;

use axum::{http::header, response::IntoResponse};

use leptos::prelude::*;

const STYLESHEET: &str = include_str!("../../../styles/main.css");

pub fn render_homepage() -> String {
    let body = view! {
        <App/>
    }
    .to_html();

    format!(
        r#"<!doctype html>
        <html lang="en">
            <head>
                <meta charset="utf-8">
                <meta name="viewport" content="width=device-width, initial-scale=1">
                <meta name="description" content="Aetherwave: software, systems and sound.">
                <title>Aetherwave / Software, Systems, Sound</title>
                <link rel="stylesheet" href="/styles.css">
            </head>
            <body>
                {body}
            </body>
        </html>"#
    )
}

pub async fn health() -> &'static str {
    "ok"
}

pub async fn styles() -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/css; charset=utf-8"),
            (header::CACHE_CONTROL, "public, max-age=3600"),
        ],
        STYLESHEET,
    )
}
