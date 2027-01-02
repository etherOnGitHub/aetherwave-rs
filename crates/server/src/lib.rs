pub mod config;
pub mod shutdown;

mod private;
mod routes;
mod shell;

use axum::{Router, routing::get};

use leptos::prelude::*;
use leptos_axum::render_app_to_stream;
use tower_http::services::ServeDir;

#[tokio::test]
async fn liveness_survives_database_failure() {
    use axum::{
        body::Body,
        http::{Request, StatusCode},
    };
    use tower::ServiceExt;
    let pool = sqlx::PgPool::connect_lazy("postgres://localhost/test").unwrap();
    pool.close().await;
    let app = create_app_with_database(
        LeptosOptions::builder().output_name("aetherwave").build(),
        Some(pool),
    );
    for (path, status) in [
        ("/health", StatusCode::OK),
        ("/ready", StatusCode::SERVICE_UNAVAILABLE),
    ] {
        let response = app
            .clone()
            .oneshot(Request::get(path).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(response.status(), status);
    }
}

pub fn create_app(options: LeptosOptions) -> Router {
    create_app_with_database(options, None)
}

pub fn create_app_with_database(options: LeptosOptions, database: Option<sqlx::PgPool>) -> Router {
    let package_directory =
        std::path::PathBuf::from(options.site_root.as_ref()).join(options.site_pkg_dir.as_ref());

    let shell_options = options.clone();

    let private = private::routes(shell_options.clone(), private::load());
    Router::new()
        .merge(private)
        .route(
            "/",
            get(render_app_to_stream(move || {
                shell::shell(shell_options.clone(), None)
            })),
        )
        .route("/ready", get(routes::ready).with_state(database))
        .route("/health", get(routes::health))
        .route("/styles.css", get(routes::styles))
        .nest_service("/pkg", ServeDir::new(package_directory))
        .nest_service("/audio", ServeDir::new("assets/audio"))
}
