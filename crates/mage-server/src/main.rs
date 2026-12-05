//! `mage-server` binary entry point (default port 2060, single-port static SPA + WS + REST).

use mage_dsl::CardPool;
use mage_server::{build_router_with_static, ImageCache, ServerConfig, ServerState};
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("mage_server=info,tower_http=info")),
        )
        .init();

    let cfg = ServerConfig::from_env();

    info!(dir = %cfg.data_dir.display(), "Loading card catalog from data directory...");
    let card_pool = CardPool::load_from_dir(&cfg.data_dir)?;
    info!(cards = card_pool.len(), "Card catalog loaded");

    info!(cache_dir = %cfg.image_cache_dir.display(), "Card image cache configured");
    let image_cache = ImageCache::new(&cfg.image_cache_dir);
    let state = ServerState::with_image_cache(card_pool, image_cache);

    let static_dir = if cfg.static_dir.is_dir() {
        info!(dir = %cfg.static_dir.display(), "Serving static frontend assets with SPA fallback");
        Some(cfg.static_dir.clone())
    } else {
        info!(
            dir = %cfg.static_dir.display(),
            "Static frontend directory not found; serving API and WebSocket routes only"
        );
        None
    };

    let app = build_router_with_static(state, static_dir);

    let bind_addr = cfg.socket_addr();
    let listener = TcpListener::bind(&bind_addr).await?;
    info!(%bind_addr, "XMage Rust server listening");

    axum::serve(listener, app).await?;
    Ok(())
}
