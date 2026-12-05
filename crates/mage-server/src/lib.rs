//! Async `tokio` + `axum` WebSocket and REST game server for XMage Rust.

pub mod catalog;
pub mod config;
pub mod deck_import;
pub mod formats;
pub mod game_runner;
pub mod http;
pub mod images;
pub mod lobby;
pub mod presets;
pub mod state;
pub mod ws;

pub use config::ServerConfig;
pub use http::{build_router, build_router_with_static};
pub use images::ImageCache;
pub use state::ServerState;
