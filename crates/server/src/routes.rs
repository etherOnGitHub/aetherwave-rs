use axum::{http::header, response::IntoResponse};

const STYLESHEET: &str = include_str!("../../../styles/main.css");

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
