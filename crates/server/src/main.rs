//! Sprint 01 native HTTP server. The first response is usable HTML without JS.
use axum::{
    Router,
    http::{HeaderMap, header},
    routing::get,
};
use leptos::prelude::*;
use std::{env, net::SocketAddr};
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();

    // Establish the dedicated PostgreSQL connection before accepting traffic.
    // let database_url = env::var("DATABASE_URL")?;
    // let _pool = aetherwave_database::connect(&database_url).await?;

    let app = Router::new()
        .route("/", get(index))
        .route("/health", get(|| async { "ok" }))
        .route("/styles.css", get(styles));

    let address: SocketAddr = env::var("BIND_ADDRESS")
        .unwrap_or_else(|_| "127.0.0.1:3000".into())
        .parse()?;
    let listener = tokio::net::TcpListener::bind(address).await?;
    tracing::info!(%address, "Aetherwave server listening");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn index() -> (HeaderMap, String) {
    // Leptos renders real semantic content on the server immediately.
    let body = view! {
        <aetherwave_frontend::App/>
    }
    .to_html();
    let html = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><meta name=\"theme-color\" content=\"#080808\"><meta name=\"description\" content=\"Aetherwave: software, systems and sound. Rust-native engineering.\"><title>Aetherwave / Software, Systems, Sound</title><link rel=\"stylesheet\" href=\"/styles.css\"></head><body>{body}</body></html>"
    );
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/html; charset=utf-8".parse().unwrap(),
    );
    (headers, html)
}

async fn styles() -> (HeaderMap, &'static str) {
    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/css; charset=utf-8".parse().unwrap(),
    );
    (headers, include_str!("../../../styles/main.css"))
}
