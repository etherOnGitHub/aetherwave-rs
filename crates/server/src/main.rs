use aetherwave_server::{config::Config, create_app_with_database, shutdown::shutdown_signal};
use any_spawner::Executor;
use leptos::prelude::*;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    Executor::init_tokio()?;
    let config = Config::from_env()?;

    let leptos_config = get_configuration(None)?;
    let options = leptos_config.leptos_options;

    // Static deployments can omit PostgreSQL. Configured deployments fail fast.
    let database = match std::env::var("DATABASE_URL") {
        Ok(url) => Some(aetherwave_database::connect(&url).await?),
        Err(std::env::VarError::NotPresent) => None,
        Err(error) => return Err(error.into()),
    };
    let app = create_app_with_database(options, database);

    let listener = TcpListener::bind(config.bind_address).await?;

    tracing::info!(
        address = %&listener.local_addr()?,
        "aetherwave server listening"
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;
    Ok(())
}
