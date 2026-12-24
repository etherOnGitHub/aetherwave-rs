pub mod config;
pub mod shutdown;

mod routes;

use axum::{
    Router, body::Bytes, extract::State, http::header, response::IntoResponse, routing::get,
};

#[derive(Clone)]
struct AppState {
    homepage: Bytes,
}

pub fn create_app() -> Router {
    let state = AppState {
        homepage: Bytes::from(routes::render_homepage()),
    };

    Router::new()
        .route("/", get(index))
        .route("/health", get(routes::health))
        .route("/styles.css", get(routes::styles))
        .with_state(state)
}

async fn index(State(state): State<AppState>) -> impl IntoResponse {
    (
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-cache"),
        ],
        state.homepage,
    )
}
