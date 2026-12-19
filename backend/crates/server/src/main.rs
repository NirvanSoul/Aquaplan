use aquaplan_server::platform::{config::Config, state::AppState, telemetry};
use sqlx::postgres::PgPoolOptions;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    telemetry::init();
    let config = Config::from_env()?;
    if !config.bind_addr.ip().is_loopback() {
        tracing::warn!(bind_addr = %config.bind_addr, "BIND_ADDR no es loopback: el servidor es accesible desde la red");
    }
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(&config.database_url)
        .await?;
    config.verify_timezone(&pool).await?;
    let addr = config.bind_addr;
    let app = aquaplan_server::app(AppState::new(pool, config));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!(%addr, "AquaPlan escuchando");
    axum::serve(listener, app)
        .with_graceful_shutdown(telemetry::shutdown_signal())
        .await?;
    tracing::info!("apagado completado");
    Ok(())
}
