//! End-to-end REST, WebSocket, hidden-zone redaction, and AI match integration tests for `mage-server`.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use mage_dsl::CardPool;
use mage_protocol::{
    AiDifficulty, CardCatalogEntry, CardSearchResponse, ChoiceResponse, ClientMessage, DeckFormat,
    DeckValidationResult, FormatsResponse, HealthResponse, ImportDeckRequest, ImportDeckResponse,
    PendingChoiceView, PlayerAction, PresetDecksResponse, ReplayResponse, ServerMessage,
    ValidateDeckRequest,
};
use mage_server::{build_router, ServerState};
use std::path::Path;
use tokio::net::TcpListener;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tower::ServiceExt;

fn load_vertical_slice_pool() -> CardPool {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let curated_path = manifest_dir
        .join("..")
        .join("..")
        .join("data")
        .join("sets")
        .join("curated")
        .join("vertical_slice.toml");
    let cards = CardPool::load_file(&curated_path)
        .expect("curated vertical_slice.toml should load cleanly");
    CardPool::from_cards(cards)
}

async fn json_response<T: serde::de::DeserializeOwned>(
    app: axum::Router,
    req: Request<Body>,
) -> (StatusCode, T) {
    let resp = app.oneshot(req).await.unwrap();
    let status = resp.status();
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let parsed: T = serde_json::from_slice(&bytes).unwrap_or_else(|e| {
        panic!(
            "Failed to parse JSON (status={status}): {e}\nBody: {}",
            String::from_utf8_lossy(&bytes)
        )
    });
    (status, parsed)
}

#[tokio::test]
async fn rest_api_health_catalog_formats_presets_import_and_validate() {
    let pool = load_vertical_slice_pool();
    assert!(pool.len() >= 35, "expected curated vertical slice cards");
    let state = ServerState::new(pool);

    // 1. /api/health
    let (status, health): (_, HealthResponse) = json_response(
        build_router(state.clone()),
        Request::builder()
            .uri("/api/health")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(health.status, "ok");
    assert!(health.card_count >= 35);

    // 2. /api/cards search
    let (status, search): (_, CardSearchResponse) = json_response(
        build_router(state.clone()),
        Request::builder()
            .uri("/api/cards?q=bolt&color=R")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(search.total >= 1);
    assert!(search.cards.iter().any(|c| c.name == "Lightning Bolt"));

    // 3. /api/cards/{name}
    let (status, bolt): (_, CardCatalogEntry) = json_response(
        build_router(state.clone()),
        Request::builder()
            .uri("/api/cards/Lightning%20Bolt")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(bolt.name, "Lightning Bolt");
    assert_eq!(bolt.cmc, 1);

    // 4. /api/formats
    let (status, formats): (_, FormatsResponse) = json_response(
        build_router(state.clone()),
        Request::builder()
            .uri("/api/formats")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(formats.formats.len(), 5);

    // 5. /api/decks/presets + /api/decks/validate
    let (status, presets): (_, PresetDecksResponse) = json_response(
        build_router(state.clone()),
        Request::builder()
            .uri("/api/decks/presets")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(presets.decks.len(), 3);

    for deck in &presets.decks {
        let req_body = serde_json::to_vec(&ValidateDeckRequest {
            format: DeckFormat::Modern,
            deck: deck.clone(),
        })
        .unwrap();
        let (status, val): (_, DeckValidationResult) = json_response(
            build_router(state.clone()),
            Request::builder()
                .method("POST")
                .uri("/api/decks/validate")
                .header("content-type", "application/json")
                .body(Body::from(req_body))
                .unwrap(),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(
            val.valid,
            "preset deck '{}' failed Modern validation: {:?}",
            deck.name, val.errors
        );
    }

    // 6. /api/decks/import
    let import_body = serde_json::to_vec(&ImportDeckRequest {
        text: "4 [M11:149] Lightning Bolt\n20 Mountain\nSB: 2 Disenchant".to_string(),
        name: Some("Burn Test".to_string()),
        format: Some(DeckFormat::Modern),
    })
    .unwrap();
    let (status, imported): (_, ImportDeckResponse) = json_response(
        build_router(state.clone()),
        Request::builder()
            .method("POST")
            .uri("/api/decks/import")
            .header("content-type", "application/json")
            .body(Body::from(import_body))
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(imported.warnings.is_empty());
    assert_eq!(imported.deck.mainboard_count(), 24);
    assert_eq!(imported.deck.sideboard_count(), 2);
}

async fn send_ws(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    msg: &ClientMessage,
) {
    let text = serde_json::to_string(msg).unwrap();
    ws.send(WsMessage::Text(text.into())).await.unwrap();
}

async fn recv_until<F>(
    ws: &mut tokio_tungstenite::WebSocketStream<
        tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
    >,
    mut predicate: F,
) -> ServerMessage
where
    F: FnMut(&ServerMessage) -> bool,
{
    let deadline = tokio::time::Duration::from_secs(5);
    tokio::time::timeout(deadline, async {
        while let Some(frame) = ws.next().await {
            if let Ok(WsMessage::Text(text)) = frame {
                let msg: ServerMessage = serde_json::from_str(&text).unwrap();
                if predicate(&msg) {
                    return msg;
                }
            }
        }
        panic!("WebSocket closed before matching message arrived");
    })
    .await
    .expect("Timed out waiting for ServerMessage")
}

#[tokio::test]
async fn websocket_vs_ai_match_and_replay_end_to_end() {
    let pool = load_vertical_slice_pool();
    let state = ServerState::new(pool);
    let app = build_router(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let ws_url = format!("ws://{addr}/ws");
    let (mut ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();

    // 1. Authenticate
    send_ws(
        &mut ws,
        &ClientMessage::Authenticate {
            username: "Alice".to_string(),
        },
    )
    .await;
    let auth = recv_until(&mut ws, |m| matches!(m, ServerMessage::Authenticated { .. })).await;
    assert!(matches!(auth, ServerMessage::Authenticated { username, .. } if username == "Alice"));

    // 2. Create vs-AI table
    send_ws(
        &mut ws,
        &ClientMessage::CreateTable {
            name: "AI Duel".to_string(),
            format: DeckFormat::Modern,
            max_players: 2,
            vs_ai: true,
            ai_difficulty: Some(AiDifficulty::Medium),
            deck: None,
        },
    )
    .await;
    let table_msg = recv_until(&mut ws, |m| matches!(m, ServerMessage::TableUpdated { .. })).await;
    let table_id = match table_msg {
        ServerMessage::TableUpdated { table } => table.table_id,
        _ => unreachable!(),
    };

    // 3. Start table
    send_ws(&mut ws, &ClientMessage::StartTable { table_id }).await;
    let started = recv_until(&mut ws, |m| matches!(m, ServerMessage::GameStarted { .. })).await;
    let (game_id, viewer_id, initial_view) = match started {
        ServerMessage::GameStarted {
            game_id,
            viewer_player_id,
            view,
            ..
        } => (game_id, viewer_player_id, view),
        _ => unreachable!(),
    };

    assert!(viewer_id.is_some());
    assert_eq!(initial_view.players.len(), 2);
    // Verify hidden-zone redaction over real WebSocket wire:
    let me = initial_view
        .players
        .iter()
        .find(|p| Some(&p.player_id) == viewer_id.as_ref())
        .unwrap();
    let opp = initial_view
        .players
        .iter()
        .find(|p| Some(&p.player_id) != viewer_id.as_ref())
        .unwrap();
    assert_eq!(me.hand.len(), 7);
    assert_eq!(me.hand_count, 7);
    assert!(
        opp.hand.is_empty(),
        "Opponent hand MUST be redacted over WebSocket!"
    );
    assert_eq!(opp.hand_count, 7);

    // 4. Keep mulligan if prompted
    if let Some(PendingChoiceView::Mulligan { choice_id, .. }) = &initial_view.pending_choice {
        send_ws(
            &mut ws,
            &ClientMessage::GameAction {
                game_id: game_id.clone(),
                action: PlayerAction::SubmitChoice {
                    choice_id: choice_id.clone(),
                    response: ChoiceResponse::Mulligan {
                        keep: true,
                        bottom_card_ids: vec![],
                    },
                },
            },
        )
        .await;
        let _state_after_mull = recv_until(&mut ws, |m| {
            matches!(m, ServerMessage::GameState { .. } | ServerMessage::GameOver { .. })
        })
        .await;
    }

    // 5. Concede cleanly and verify GameOver + replay endpoint
    send_ws(
        &mut ws,
        &ClientMessage::GameAction {
            game_id: game_id.clone(),
            action: PlayerAction::Concede,
        },
    )
    .await;
    let over = recv_until(&mut ws, |m| matches!(m, ServerMessage::GameOver { .. })).await;
    assert!(matches!(over, ServerMessage::GameOver { winner_id: Some(_), .. }));

    // 6. Verify /api/games/{game_id}/replay returns recorded entries
    let (status, replay): (_, ReplayResponse) = json_response(
        build_router(state.clone()),
        Request::builder()
            .uri(format!("/api/games/{game_id}/replay"))
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(replay.game_id, game_id);
    assert!(!replay.entries.is_empty());
}

#[tokio::test]
async fn websocket_two_human_players_redaction_isolation() {
    let pool = load_vertical_slice_pool();
    let state = ServerState::new(pool);
    let app = build_router(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let ws_url = format!("ws://{addr}/ws");
    let (mut ws1, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    let (mut ws2, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();

    send_ws(
        &mut ws1,
        &ClientMessage::Authenticate {
            username: "P1".to_string(),
        },
    )
    .await;
    let _ = recv_until(&mut ws1, |m| matches!(m, ServerMessage::Authenticated { .. })).await;

    send_ws(
        &mut ws2,
        &ClientMessage::Authenticate {
            username: "P2".to_string(),
        },
    )
    .await;
    let _ = recv_until(&mut ws2, |m| matches!(m, ServerMessage::Authenticated { .. })).await;

    // P1 creates PvP table
    send_ws(
        &mut ws1,
        &ClientMessage::CreateTable {
            name: "PvP Table".to_string(),
            format: DeckFormat::Modern,
            max_players: 2,
            vs_ai: false,
            ai_difficulty: None,
            deck: None,
        },
    )
    .await;
    let table_id = match recv_until(&mut ws1, |m| matches!(m, ServerMessage::TableUpdated { .. })).await {
        ServerMessage::TableUpdated { table } => table.table_id,
        _ => unreachable!(),
    };

    // P2 joins table
    send_ws(
        &mut ws2,
        &ClientMessage::JoinTable {
            table_id: table_id.clone(),
            deck: None,
        },
    )
    .await;
    let _ = recv_until(&mut ws2, |m| matches!(m, ServerMessage::TableUpdated { .. })).await;

    // P1 starts match
    send_ws(&mut ws1, &ClientMessage::StartTable { table_id }).await;

    let started1 = recv_until(&mut ws1, |m| matches!(m, ServerMessage::GameStarted { .. })).await;
    let started2 = recv_until(&mut ws2, |m| matches!(m, ServerMessage::GameStarted { .. })).await;

    let (p1_id, view1) = match started1 {
        ServerMessage::GameStarted {
            viewer_player_id,
            view,
            ..
        } => (viewer_player_id.unwrap(), view),
        _ => unreachable!(),
    };
    let (p2_id, view2) = match started2 {
        ServerMessage::GameStarted {
            viewer_player_id,
            view,
            ..
        } => (viewer_player_id.unwrap(), view),
        _ => unreachable!(),
    };
    assert_ne!(p1_id, p2_id);

    // P1 sees own hand, NOT P2's hand
    assert_eq!(view1.players[0].hand.len(), 7);
    assert!(view1.players[1].hand.is_empty());
    // P2 sees own hand, NOT P1's hand
    assert!(view2.players[0].hand.is_empty());
    assert_eq!(view2.players[1].hand.len(), 7);
}

#[tokio::test]
async fn card_image_endpoint_falls_back_to_earliest_version_and_caches_on_disk() {
    use axum::routing::get;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let fake_jpg: Vec<u8> = vec![0xFF, 0xD8, 0xFF, 0xE0, 0x00, 0x10, b'J', b'F', b'I', b'F'];
    let hit_count = Arc::new(AtomicUsize::new(0));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = listener.local_addr().unwrap();
    let img_url = format!("http://{mock_addr}/img/lea_bolt.jpg");

    let hits_search = hit_count.clone();
    let hits_img = hit_count.clone();
    let jpg_payload = fake_jpg.clone();
    let mock_app = axum::Router::new()
        .route(
            "/cards/{set}/{collector}",
            get(|| async { StatusCode::NOT_FOUND }),
        )
        .route(
            "/cards/search",
            get(move || {
                let hits = hits_search.clone();
                let url = img_url.clone();
                async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    axum::Json(serde_json::json!({
                        "data": [
                            {
                                "name": "Lightning Bolt",
                                "set": "proto",
                                "released_at": "1993-01-01",
                                "image_status": "missing"
                            },
                            {
                                "name": "Lightning Bolt",
                                "set": "lea",
                                "released_at": "1993-08-05",
                                "image_status": "highres_scan",
                                "image_uris": { "normal": url }
                            }
                        ]
                    }))
                }
            }),
        )
        .route(
            "/img/lea_bolt.jpg",
            get(move || {
                let hits = hits_img.clone();
                let bytes = jpg_payload.clone();
                async move {
                    hits.fetch_add(1, Ordering::SeqCst);
                    (StatusCode::OK, [("content-type", "image/jpeg")], bytes)
                }
            }),
        );

    tokio::spawn(async move {
        axum::serve(listener, mock_app).await.unwrap();
    });

    let temp_cache = std::env::temp_dir().join(format!(
        "mage_server_img_test_{}",
        uuid::Uuid::new_v4()
    ));
    let image_cache = mage_server::ImageCache::with_api_base(
        &temp_cache,
        format!("http://{mock_addr}"),
        Duration::from_millis(0),
    );
    let state = ServerState::with_image_cache(CardPool::new(), image_cache);

    // 1. Missing requested printing falls back to earliest available version (LEA).
    let resp = build_router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/cards/image?name=Lightning%20Bolt&set=MISSING&collector=999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    assert_eq!(resp.headers().get("content-type").unwrap(), "image/jpeg");
    assert_eq!(
        resp.headers().get("cache-control").unwrap(),
        "public, max-age=86400"
    );
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body.as_ref(), fake_jpg.as_slice());
    let hits_after_first = hit_count.load(Ordering::SeqCst);
    assert_eq!(hits_after_first, 2, "expected 1 search + 1 image download");

    // 2. Second request hits disk cache directly (zero extra Scryfall requests).
    let resp2 = build_router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/cards/image?name=Lightning%20Bolt&set=MISSING&collector=999")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp2.status(), StatusCode::OK);
    let body2 = resp2.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body2.as_ref(), fake_jpg.as_slice());
    assert_eq!(
        hit_count.load(Ordering::SeqCst),
        hits_after_first,
        "cached request must not hit Scryfall again"
    );

    // 3. Convenience `/api/cards/{name}/image` alias works too.
    let resp3 = build_router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/cards/Lightning%20Bolt/image")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp3.status(), StatusCode::OK);

    // 4. Missing query params returns 400 Bad Request.
    let bad = build_router(state)
        .oneshot(
            Request::builder()
                .uri("/api/cards/image")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(bad.status(), StatusCode::BAD_REQUEST);

    let _ = std::fs::remove_dir_all(&temp_cache);
}

#[tokio::test]
async fn static_dir_serves_spa_while_preserving_api_routes() {
    let temp_static = std::env::temp_dir().join(format!(
        "mage_server_static_test_{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&temp_static).unwrap();
    std::fs::write(
        temp_static.join("index.html"),
        "<!doctype html><div id=\"root\">XMage SPA</div>",
    )
    .unwrap();
    std::fs::write(temp_static.join("bundle.js"), "console.log('xmage');").unwrap();

    let state = ServerState::new(CardPool::new());

    // 1. Root serves index.html
    let root = mage_server::build_router_with_static(state.clone(), Some(temp_static.clone()))
        .oneshot(Request::builder().uri("/").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(root.status(), StatusCode::OK);
    let root_text = String::from_utf8(
        root.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(root_text.contains("XMage SPA"));

    // 2. Direct asset served cleanly
    let asset = mage_server::build_router_with_static(state.clone(), Some(temp_static.clone()))
        .oneshot(
            Request::builder()
                .uri("/bundle.js")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(asset.status(), StatusCode::OK);
    let asset_text = String::from_utf8(
        asset.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(asset_text.contains("console.log"));

    // 3. Unknown client route falls back to SPA index.html
    let spa = mage_server::build_router_with_static(state.clone(), Some(temp_static.clone()))
        .oneshot(
            Request::builder()
                .uri("/deckbuilder")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(spa.status(), StatusCode::OK);
    let spa_text = String::from_utf8(
        spa.into_body().collect().await.unwrap().to_bytes().to_vec(),
    )
    .unwrap();
    assert!(spa_text.contains("XMage SPA"));

    // 4. `/api/health` takes precedence over static fallback
    let (health_status, health): (_, HealthResponse) = json_response(
        mage_server::build_router_with_static(state.clone(), Some(temp_static.clone())),
        Request::builder()
            .uri("/api/health")
            .body(Body::empty())
            .unwrap(),
    )
    .await;
    assert_eq!(health_status, StatusCode::OK);
    assert_eq!(health.status, "ok");

    // 5. Unknown `/api/*` route returns 404 (does NOT leak SPA HTML)
    let api_404 = mage_server::build_router_with_static(state, Some(temp_static.clone()))
        .oneshot(
            Request::builder()
                .uri("/api/nonexistent")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(api_404.status(), StatusCode::NOT_FOUND);

    let _ = std::fs::remove_dir_all(&temp_static);
}

#[tokio::test]
async fn card_image_retries_on_429_and_503_before_succeeding() {
    use axum::routing::get;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    let fake_jpg: Vec<u8> = vec![0xFF, 0xD8, 0xFF, 0xDB, 0x00, 0x43];
    let search_attempts = Arc::new(AtomicUsize::new(0));
    let img_attempts = Arc::new(AtomicUsize::new(0));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = listener.local_addr().unwrap();
    let img_url = format!("http://{mock_addr}/img/retry_card.jpg");

    let sa = search_attempts.clone();
    let ia = img_attempts.clone();
    let jpg_payload = fake_jpg.clone();
    let mock_app = axum::Router::new()
        .route(
            "/cards/search",
            get(move || {
                let attempts = sa.clone();
                let url = img_url.clone();
                async move {
                    let n = attempts.fetch_add(1, Ordering::SeqCst);
                    if n == 0 {
                        // 1st attempt: 429 Too Many Requests with Retry-After: 0
                        return (
                            StatusCode::TOO_MANY_REQUESTS,
                            [("retry-after", "0")],
                            axum::Json(serde_json::json!({"status": 429})),
                        );
                    }
                    if n == 1 {
                        // 2nd attempt: 503 Service Unavailable
                        return (
                            StatusCode::SERVICE_UNAVAILABLE,
                            [("retry-after", "0")],
                            axum::Json(serde_json::json!({"status": 503})),
                        );
                    }
                    (
                        StatusCode::OK,
                        [("retry-after", "0")],
                        axum::Json(serde_json::json!({
                            "data": [{
                                "name": "Sol Ring",
                                "image_status": "highres_scan",
                                "image_uris": { "normal": url }
                            }]
                        })),
                    )
                }
            }),
        )
        .route(
            "/img/retry_card.jpg",
            get(move || {
                let attempts = ia.clone();
                let bytes = jpg_payload.clone();
                async move {
                    let n = attempts.fetch_add(1, Ordering::SeqCst);
                    if n == 0 {
                        return (
                            StatusCode::BAD_GATEWAY,
                            [("content-type", "text/plain")],
                            b"transient cdn error".to_vec(),
                        );
                    }
                    (StatusCode::OK, [("content-type", "image/jpeg")], bytes)
                }
            }),
        );

    tokio::spawn(async move {
        axum::serve(listener, mock_app).await.unwrap();
    });

    let temp_cache = std::env::temp_dir().join(format!(
        "mage_server_retry_test_{}",
        uuid::Uuid::new_v4()
    ));
    let image_cache = mage_server::ImageCache::with_options(
        &temp_cache,
        format!("http://{mock_addr}"),
        Duration::from_millis(0),
        Duration::from_millis(5),
    );
    let state = ServerState::with_image_cache(CardPool::new(), image_cache);

    let resp = build_router(state)
        .oneshot(
            Request::builder()
                .uri("/api/cards/image?name=Sol%20Ring")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(resp.status(), StatusCode::OK);
    let body = resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(body.as_ref(), fake_jpg.as_slice());
    assert_eq!(search_attempts.load(Ordering::SeqCst), 3);
    assert_eq!(img_attempts.load(Ordering::SeqCst), 2);

    let _ = std::fs::remove_dir_all(&temp_cache);
}

#[tokio::test]
async fn card_image_resolves_xmage_tokens_and_fuzzy_names() {
    use axum::extract::Query;
    use axum::routing::get;
    use std::collections::HashMap;
    use std::time::Duration;

    let token_jpg: Vec<u8> = vec![0xFF, 0xD8, b'T', b'O', b'K'];
    let fuzzy_jpg: Vec<u8> = vec![0xFF, 0xD8, b'F', b'U', b'Z'];

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mock_addr = listener.local_addr().unwrap();
    let token_img_url = format!("http://{mock_addr}/img/construct_token.jpg");
    let fuzzy_img_url = format!("http://{mock_addr}/img/lothlorien_blade.jpg");

    let tok_url_clone = token_img_url.clone();
    let fuz_url_clone = fuzzy_img_url.clone();
    let tok_bytes = token_jpg.clone();
    let fuz_bytes = fuzzy_jpg.clone();

    let mock_app = axum::Router::new()
        .route(
            "/cards/search",
            get(move |Query(params): Query<HashMap<String, String>>| {
                let tok_url = tok_url_clone.clone();
                async move {
                    let q = params.get("q").cloned().unwrap_or_default();
                    if q == r#"!"Construct" t:token"# {
                        return (
                            StatusCode::OK,
                            axum::Json(serde_json::json!({
                                "data": [{
                                    "name": "Construct",
                                    "image_status": "highres_scan",
                                    "image_uris": { "normal": tok_url }
                                }]
                            })),
                        );
                    }
                    (
                        StatusCode::NOT_FOUND,
                        axum::Json(serde_json::json!({"object": "error", "status": 404})),
                    )
                }
            }),
        )
        .route(
            "/cards/named",
            get(move |Query(params): Query<HashMap<String, String>>| {
                let fuz_url = fuz_url_clone.clone();
                async move {
                    // Exact match 404s for unaccented "Lothlorien Blade", fuzzy match succeeds!
                    if let Some(fuzzy) = params.get("fuzzy") {
                        if fuzzy == "Lothlorien Blade" {
                            return (
                                StatusCode::OK,
                                axum::Json(serde_json::json!({
                                    "name": "Lothlórien Blade",
                                    "image_status": "highres_scan",
                                    "image_uris": { "normal": fuz_url }
                                })),
                            );
                        }
                    }
                    (
                        StatusCode::NOT_FOUND,
                        axum::Json(serde_json::json!({"object": "error", "status": 404})),
                    )
                }
            }),
        )
        .route(
            "/img/construct_token.jpg",
            get(move || {
                let b = tok_bytes.clone();
                async move { (StatusCode::OK, [("content-type", "image/jpeg")], b) }
            }),
        )
        .route(
            "/img/lothlorien_blade.jpg",
            get(move || {
                let b = fuz_bytes.clone();
                async move { (StatusCode::OK, [("content-type", "image/jpeg")], b) }
            }),
        );

    tokio::spawn(async move {
        axum::serve(listener, mock_app).await.unwrap();
    });

    let temp_cache = std::env::temp_dir().join(format!(
        "mage_server_token_fuzzy_test_{}",
        uuid::Uuid::new_v4()
    ));
    let image_cache = mage_server::ImageCache::with_options(
        &temp_cache,
        format!("http://{mock_addr}"),
        Duration::from_millis(0),
        Duration::from_millis(5),
    );
    let state = ServerState::with_image_cache(CardPool::new(), image_cache);

    // 1. XMage Token ("Construct Token") -> searches `!"Construct" t:token`
    let tok_resp = build_router(state.clone())
        .oneshot(
            Request::builder()
                .uri("/api/cards/image?name=Construct%20Token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(tok_resp.status(), StatusCode::OK);
    let tok_body = tok_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(tok_body.as_ref(), token_jpg.as_slice());

    // 2. Unaccented name ("Lothlorien Blade") -> falls through exact to `/cards/named?fuzzy=...`
    let fuz_resp = build_router(state)
        .oneshot(
            Request::builder()
                .uri("/api/cards/image?name=Lothlorien%20Blade")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(fuz_resp.status(), StatusCode::OK);
    let fuz_body = fuz_resp.into_body().collect().await.unwrap().to_bytes();
    assert_eq!(fuz_body.as_ref(), fuzzy_jpg.as_slice());

    let _ = std::fs::remove_dir_all(&temp_cache);
}

#[tokio::test]
async fn websocket_stop_spectating_unsubscribes_and_ignores_missing_game() {
    let pool = load_vertical_slice_pool();
    let state = ServerState::new(pool);
    let app = build_router(state.clone());

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });

    let ws_url = format!("ws://{addr}/ws");
    let (mut player_ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();
    let (mut spec_ws, _) = tokio_tungstenite::connect_async(&ws_url).await.unwrap();

    send_ws(
        &mut player_ws,
        &ClientMessage::Authenticate {
            username: "Host".to_string(),
        },
    )
    .await;
    let _ = recv_until(&mut player_ws, |m| {
        matches!(m, ServerMessage::Authenticated { .. })
    })
    .await;

    send_ws(
        &mut spec_ws,
        &ClientMessage::Authenticate {
            username: "Watcher".to_string(),
        },
    )
    .await;
    let _ = recv_until(&mut spec_ws, |m| {
        matches!(m, ServerMessage::Authenticated { .. })
    })
    .await;

    // Create and start a vs-AI game
    send_ws(
        &mut player_ws,
        &ClientMessage::CreateTable {
            name: "Spec Test".to_string(),
            format: DeckFormat::Modern,
            max_players: 2,
            vs_ai: true,
            ai_difficulty: Some(AiDifficulty::Easy),
            deck: None,
        },
    )
    .await;
    let table_id = match recv_until(&mut player_ws, |m| {
        matches!(m, ServerMessage::TableUpdated { .. })
    })
    .await
    {
        ServerMessage::TableUpdated { table } => table.table_id,
        _ => unreachable!(),
    };

    send_ws(&mut player_ws, &ClientMessage::StartTable { table_id }).await;
    let game_id = match recv_until(&mut player_ws, |m| {
        matches!(m, ServerMessage::GameStarted { .. })
    })
    .await
    {
        ServerMessage::GameStarted { game_id, .. } => game_id,
        _ => unreachable!(),
    };

    // Spectator starts watching
    send_ws(
        &mut spec_ws,
        &ClientMessage::SpectateGame {
            game_id: game_id.clone(),
        },
    )
    .await;
    let spec_started = recv_until(&mut spec_ws, |m| {
        matches!(m, ServerMessage::GameStarted { .. })
    })
    .await;
    assert!(matches!(
        spec_started,
        ServerMessage::GameStarted {
            viewer_player_id: None,
            ..
        }
    ));

    // Spectator stops watching
    send_ws(
        &mut spec_ws,
        &ClientMessage::StopSpectating {
            game_id: game_id.clone(),
        },
    )
    .await;
    // Also stopping a non-existent/already-ended game must NOT emit an error.
    send_ws(
        &mut spec_ws,
        &ClientMessage::StopSpectating {
            game_id: "nonexistent-game".to_string(),
        },
    )
    .await;
    send_ws(&mut spec_ws, &ClientMessage::Ping { seq: 77 }).await;
    let pong = recv_until(&mut spec_ws, |m| {
        matches!(m, ServerMessage::Pong { seq: 77 } | ServerMessage::Error { .. })
    })
    .await;
    assert!(
        matches!(pong, ServerMessage::Pong { seq: 77 }),
        "expected Pong without error, got {pong:?}"
    );

    // Host concedes; spectator should NOT receive GameOver (verify via ping fence).
    send_ws(
        &mut player_ws,
        &ClientMessage::GameAction {
            game_id,
            action: PlayerAction::Concede,
        },
    )
    .await;
    let _ = recv_until(&mut player_ws, |m| {
        matches!(m, ServerMessage::GameOver { .. })
    })
    .await;

    send_ws(&mut spec_ws, &ClientMessage::Ping { seq: 88 }).await;
    loop {
        let frame = tokio::time::timeout(tokio::time::Duration::from_secs(3), spec_ws.next())
            .await
            .expect("timed out waiting for spectator pong")
            .unwrap()
            .unwrap();
        if let WsMessage::Text(text) = frame {
            let msg: ServerMessage = serde_json::from_str(&text).unwrap();
            assert!(
                !matches!(
                    msg,
                    ServerMessage::GameState { .. }
                        | ServerMessage::GameOver { .. }
                        | ServerMessage::GameEvent { .. }
                ),
                "unsubscribed spectator should not receive game updates: {msg:?}"
            );
            if matches!(msg, ServerMessage::Pong { seq: 88 }) {
                break;
            }
        }
    }
}
