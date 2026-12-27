use axum::{http::header, response::IntoResponse};

const STYLESHEET: &str = include_str!("../../../styles/main.css");

pub async fn health() -> &'static str {
    "ok"
}

// Bound the probe even when every pool connection is busy.
pub async fn ready(
    axum::extract::State(pool): axum::extract::State<Option<sqlx::PgPool>>,
) -> axum::http::StatusCode {
    use axum::http::StatusCode;
    let Some(pool) = pool else {
        return StatusCode::OK;
    };
    match tokio::time::timeout(
        std::time::Duration::from_secs(2),
        sqlx::query("SELECT 1").execute(&pool),
    )
    .await
    {
        Ok(Ok(_)) => StatusCode::OK,
        _ => StatusCode::SERVICE_UNAVAILABLE,
    }
}

#[tokio::test]
async fn readiness_tracks_configured_database() {
    use axum::{extract::State, http::StatusCode};
    assert_eq!(ready(State(None)).await, StatusCode::OK);
    let pool = if let Ok(url) = std::env::var("AETHERWAVE_TEST_DATABASE_URL") {
        let pool = aetherwave_database::connect(&url).await.unwrap();
        assert_eq!(ready(State(Some(pool.clone()))).await, StatusCode::OK);
        pool
    } else {
        sqlx::PgPool::connect_lazy("postgres://localhost/test").unwrap()
    };
    pool.close().await;
    assert_eq!(
        ready(State(Some(pool))).await,
        StatusCode::SERVICE_UNAVAILABLE
    );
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
