pub mod config;
pub mod shutdown;

mod routes;
mod shell;

use axum::{Router, routing::get};

use leptos::prelude::*;
use leptos_axum::render_app_to_stream;
use tower_http::services::ServeDir;

pub fn create_app(options: LeptosOptions) -> Router {
    let package_directory =
        std::path::PathBuf::from(options.site_root.as_ref()).join(options.site_pkg_dir.as_ref());

    let shell_options = options.clone();

    Router::new()
        .route(
            "/",
            get(render_app_to_stream(move || {
                shell::shell(shell_options.clone())
            })),
        )
        .route("/health", get(routes::health))
        .route("/styles.css", get(routes::styles))
        .nest_service("/pkg", ServeDir::new(package_directory))
        .nest_service("/audio", ServeDir::new("assets/audio"))
}
