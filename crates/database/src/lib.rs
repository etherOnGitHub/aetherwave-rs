//! Database connection and migration boundary.
//! Browser-side WebAssembly never connects directly to PostgreSQL.

use sqlx::{PgPool, postgres::PgPoolOptions};

/// Connect with a conservative pool; increase only when traffic warrants it.
pub async fn connect(database_url: &str) -> Result<PgPool, sqlx::Error> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(database_url)
        .await?;

    // Keep the schema versioned alongside the Rust application.
    sqlx::migrate!("../../migrations").run(&pool).await?;
    Ok(pool)
}
