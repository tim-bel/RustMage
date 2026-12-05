//! Axum 0.8 REST API routes, Scryfall card image endpoint, and static SPA frontend serving.

use crate::catalog::search_catalog;
use crate::deck_import::import_deck_text;
use crate::formats::validate_deck;
use crate::images::{CardImageQuery, ImageError};
use crate::presets::preset_decks;
use crate::state::ServerState;
use crate::ws::ws_handler;
use axum::extract::{Path, Query, State};
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{any, get, post};
use axum::{Json, Router};
use mage_protocol::{
    CardCatalogEntry, CardSearchQuery, CardSearchResponse, DeckFormat, DeckValidationResult,
    FormatsResponse, HealthResponse, ImportDeckRequest, ImportDeckResponse, LobbyState,
    PresetDecksResponse, ReplayResponse, ValidateDeckRequest,
};
use std::path::PathBuf;
use std::sync::Arc;
use tower_http::cors::CorsLayer;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::trace::TraceLayer;
use tracing::warn;

/// Constructs the Axum router exposing `/ws` and `/api/*` (without static file fallback).
pub fn build_router(state: Arc<ServerState>) -> Router {
    build_router_with_static(state, None)
}

/// Constructs the complete Axum router exposing `/ws`, `/api/*`, and optional static SPA
/// frontend serving (e.g. `client/dist`) for single-port Docker hosting.
pub fn build_router_with_static(
    state: Arc<ServerState>,
    static_dir: Option<PathBuf>,
) -> Router {
    let mut router = Router::new()
        .route("/ws", get(ws_handler))
        .route("/api/health", get(health_handler))
        .route("/api/cards", get(search_cards_handler))
        .route("/api/cards/image", get(card_image_handler))
        .route("/api/cards/{name}/image", get(card_image_by_name_handler))
        .route("/api/cards/{name}", get(get_card_by_name_handler))
        .route("/api/formats", get(formats_handler))
        .route("/api/decks/presets", get(preset_decks_handler))
        .route("/api/decks/validate", post(validate_deck_handler))
        .route("/api/decks/import", post(import_deck_handler))
        .route("/api/lobby", get(lobby_handler))
        .route("/api/games/{game_id}/replay", get(game_replay_handler))
        .route("/api/{*rest}", any(api_not_found_handler));

    if let Some(dir) = static_dir.filter(|d| d.is_dir()) {
        let index_path = dir.join("index.html");
        let serve_dir = ServeDir::new(&dir).fallback(ServeFile::new(index_path));
        router = router.fallback_service(serve_dir);
    }

    router
        .layer(CorsLayer::permissive())
        .layer(TraceLayer::new_for_http())
        .with_state(state)
}

async fn api_not_found_handler() -> StatusCode {
    StatusCode::NOT_FOUND
}

async fn health_handler(State(state): State<Arc<ServerState>>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
        card_count: state.card_pool.len(),
    })
}

async fn search_cards_handler(
    State(state): State<Arc<ServerState>>,
    Query(query): Query<CardSearchQuery>,
) -> Json<CardSearchResponse> {
    Json(search_catalog(&state.card_pool, &query))
}

async fn card_image_handler(
    State(state): State<Arc<ServerState>>,
    Query(query): Query<CardImageQuery>,
) -> Response {
    serve_card_image(&state, &query).await
}

async fn card_image_by_name_handler(
    State(state): State<Arc<ServerState>>,
    Path(name): Path<String>,
) -> Response {
    let query = CardImageQuery {
        name: Some(name),
        set: None,
        collector: None,
    };
    serve_card_image(&state, &query).await
}

async fn serve_card_image(state: &ServerState, query: &CardImageQuery) -> Response {
    match state.image_cache.get_or_fetch(query).await {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (CONTENT_TYPE, "image/jpeg"),
                (CACHE_CONTROL, "public, max-age=86400"),
            ],
            bytes,
        )
            .into_response(),
        Err(err) => {
            warn!(
                name = ?query.name,
                set = ?query.set,
                collector = ?query.collector,
                error = %err,
                "Card image lookup failed"
            );
            match err {
                ImageError::InvalidRequest => (
                    StatusCode::BAD_REQUEST,
                    "Query must include 'name' or both 'set' and 'collector'",
                )
                    .into_response(),
                ImageError::NotFound => StatusCode::NOT_FOUND.into_response(),
                ImageError::Upstream(_) | ImageError::Io(_) => {
                    StatusCode::BAD_GATEWAY.into_response()
                }
            }
        }
    }
}

async fn get_card_by_name_handler(
    State(state): State<Arc<ServerState>>,
    Path(name): Path<String>,
) -> Result<Json<CardCatalogEntry>, StatusCode> {
    let def = state
        .card_pool
        .get_by_name(&name)
        .or_else(|| state.card_pool.get_by_id(&name))
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(CardCatalogEntry::from_card_def(def)))
}

async fn formats_handler() -> Json<FormatsResponse> {
    Json(FormatsResponse {
        formats: DeckFormat::all(),
    })
}

async fn preset_decks_handler() -> Json<PresetDecksResponse> {
    Json(PresetDecksResponse {
        decks: preset_decks(),
    })
}

async fn validate_deck_handler(
    State(state): State<Arc<ServerState>>,
    Json(req): Json<ValidateDeckRequest>,
) -> Json<DeckValidationResult> {
    Json(validate_deck(req.format, &req.deck, &state.card_pool))
}

async fn import_deck_handler(Json(req): Json<ImportDeckRequest>) -> Json<ImportDeckResponse> {
    Json(import_deck_text(&req.text, req.name, req.format))
}

async fn lobby_handler(State(state): State<Arc<ServerState>>) -> Json<LobbyState> {
    let inner = state.inner.lock().unwrap();
    Json(inner.lobby.snapshot())
}

async fn game_replay_handler(
    State(state): State<Arc<ServerState>>,
    Path(game_id): Path<String>,
) -> Result<Json<ReplayResponse>, StatusCode> {
    let entries = state
        .replay_for_game(&game_id)
        .ok_or(StatusCode::NOT_FOUND)?;
    Ok(Json(ReplayResponse { game_id, entries }))
}
