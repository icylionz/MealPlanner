use std::net::SocketAddr;

use mealplanner::config::{self, Config};
use mealplanner::web;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    config::load_dotenv(".env");
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()))
        .init();
    let cfg = Config::load()?;
    let db = mealplanner::connect(&cfg.database_url).await?;
    let addr = SocketAddr::from(([0, 0, 0, 0], cfg.port));
    tracing::info!(%addr, base_path = %cfg.base_path, "listening");
    let app = web::router(web::App::new(cfg, db));
    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, app.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
