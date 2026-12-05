//! Shared thread-safe server state coordinating sessions, lobby tables, games, and broadcasts.

use crate::config::DEFAULT_IMAGE_CACHE_DIR;
use crate::game_runner::ActiveGame;
use crate::images::ImageCache;
use crate::lobby::{unix_timestamp_secs, LobbyManager};
use crate::presets::default_deck_for_seat;
use mage_dsl::CardPool;
use mage_protocol::{ClientMessage, GameLogEntry, ServerMessage};
use rand::Rng;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;

pub type OutboundTx = mpsc::UnboundedSender<ServerMessage>;

/// Shared state passed into Axum HTTP routes and WebSocket handlers.
pub struct ServerState {
    pub card_pool: Arc<CardPool>,
    pub image_cache: Arc<ImageCache>,
    pub inner: Mutex<ServerInner>,
}

#[derive(Default)]
pub struct ServerInner {
    pub sessions: HashMap<String, OutboundTx>,
    pub lobby: LobbyManager,
    pub games: HashMap<String, ActiveGame>,
    pub replays: HashMap<String, Vec<GameLogEntry>>,
}

impl ServerState {
    pub fn new(card_pool: CardPool) -> Arc<Self> {
        Self::with_image_cache(card_pool, ImageCache::new(DEFAULT_IMAGE_CACHE_DIR))
    }

    pub fn with_image_cache(card_pool: CardPool, image_cache: ImageCache) -> Arc<Self> {
        Arc::new(Self {
            card_pool: Arc::new(card_pool),
            image_cache: Arc::new(image_cache),
            inner: Mutex::new(ServerInner::default()),
        })
    }

    /// Registers a newly opened WebSocket connection channel.
    pub fn register_connection(&self, session_id: String, tx: OutboundTx) {
        let mut inner = self.inner.lock().unwrap();
        inner.sessions.insert(session_id, tx);
    }

    /// Removes a disconnected session and notifies the lobby.
    pub fn disconnect_session(&self, session_id: &str) {
        let mut inner = self.inner.lock().unwrap();
        inner.sessions.remove(session_id);
        let updated_tables = inner.lobby.remove_user(session_id);
        for game in inner.games.values_mut() {
            game.spectators.remove(session_id);
        }
        for table in updated_tables {
            broadcast_all(&inner.sessions, ServerMessage::TableUpdated { table });
        }
        let lobby = inner.lobby.snapshot();
        broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });
    }

    /// Processes a single `ClientMessage` arriving from `session_id`.
    pub fn handle_client_message(&self, session_id: &str, msg: ClientMessage) {
        let mut inner = self.inner.lock().unwrap();

        match msg {
            ClientMessage::Ping { seq } => {
                send_to(&inner.sessions, session_id, ServerMessage::Pong { seq });
            }
            ClientMessage::Authenticate { username } => {
                let clean = username.trim();
                let final_name = if clean.is_empty() {
                    format!("Planeswalker-{}", &session_id[..6.min(session_id.len())])
                } else {
                    clean.to_string()
                };
                inner
                    .lobby
                    .register_user(session_id.to_string(), final_name.clone());
                send_to(
                    &inner.sessions,
                    session_id,
                    ServerMessage::Authenticated {
                        session_id: session_id.to_string(),
                        username: final_name,
                    },
                );
                let lobby = inner.lobby.snapshot();
                broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });
            }
            ClientMessage::GetLobby => {
                let lobby = inner.lobby.snapshot();
                send_to(
                    &inner.sessions,
                    session_id,
                    ServerMessage::LobbyState { lobby },
                );
            }
            ClientMessage::CreateTable {
                name,
                format,
                max_players,
                vs_ai,
                ai_difficulty,
                deck,
            } => {
                let host_name = inner
                    .lobby
                    .username_for(session_id)
                    .map(str::to_owned)
                    .unwrap_or_else(|| "Guest".to_string());
                let ai_deck = if vs_ai {
                    Some(default_deck_for_seat(1))
                } else {
                    None
                };
                let host_deck = deck.or_else(|| Some(default_deck_for_seat(0)));
                let table = inner.lobby.create_table(
                    session_id.to_string(),
                    host_name,
                    name,
                    format,
                    max_players,
                    vs_ai,
                    ai_difficulty,
                    host_deck,
                    ai_deck,
                );
                broadcast_all(&inner.sessions, ServerMessage::TableUpdated { table });
                let lobby = inner.lobby.snapshot();
                broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });
            }
            ClientMessage::JoinTable { table_id, deck } => {
                let username = inner
                    .lobby
                    .username_for(session_id)
                    .map(str::to_owned)
                    .unwrap_or_else(|| "Guest".to_string());
                let effective_deck = deck.or_else(|| Some(default_deck_for_seat(1)));
                match inner
                    .lobby
                    .join_table(&table_id, session_id.to_string(), username, effective_deck)
                {
                    Ok(table) => {
                        broadcast_all(&inner.sessions, ServerMessage::TableUpdated { table });
                        let lobby = inner.lobby.snapshot();
                        broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });
                    }
                    Err(message) => {
                        send_error(&inner.sessions, session_id, "join_table_failed", message);
                    }
                }
            }
            ClientMessage::LeaveTable { table_id } => {
                match inner.lobby.leave_table(&table_id, session_id) {
                    Ok(table) => {
                        broadcast_all(&inner.sessions, ServerMessage::TableUpdated { table });
                        let lobby = inner.lobby.snapshot();
                        broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });
                    }
                    Err(message) => {
                        send_error(&inner.sessions, session_id, "leave_table_failed", message);
                    }
                }
            }
            ClientMessage::SubmitDeck { table_id, deck } => {
                match inner.lobby.submit_deck(&table_id, session_id, deck) {
                    Ok(table) => {
                        broadcast_all(&inner.sessions, ServerMessage::TableUpdated { table });
                        let lobby = inner.lobby.snapshot();
                        broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });
                    }
                    Err(message) => {
                        send_error(&inner.sessions, session_id, "submit_deck_failed", message);
                    }
                }
            }
            ClientMessage::StartTable { table_id } => {
                let Some(table) = inner.lobby.get_table(&table_id).cloned() else {
                    send_error(
                        &inner.sessions,
                        session_id,
                        "table_not_found",
                        format!("Table '{table_id}' not found"),
                    );
                    return;
                };
                if table.host_session_id != session_id {
                    send_error(
                        &inner.sessions,
                        session_id,
                        "not_host",
                        "Only the table host can start the match".to_string(),
                    );
                    return;
                }
                let seed: u64 = rand::thread_rng().gen();
                match ActiveGame::start_from_table(&table, &self.card_pool, seed) {
                    Ok(mut game) => {
                        let game_id = game.game_id.clone();
                        let subscribers = game.subscriber_sessions();
                        let initial_events = game.drain_new_log_entries();
                        let replay = game.full_replay();

                        if let Some(updated_table) =
                            inner.lobby.mark_in_progress(&table_id, game_id.clone())
                        {
                            broadcast_all(
                                &inner.sessions,
                                ServerMessage::TableUpdated {
                                    table: updated_table,
                                },
                            );
                        }
                        let lobby = inner.lobby.snapshot();
                        broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });

                        // Send each player a strictly redacted `GameStarted` view.
                        for sub_sid in &subscribers {
                            let view = game.view_for_session(sub_sid);
                            let viewer_player_id = view.viewer_player_id.clone();
                            send_to(
                                &inner.sessions,
                                sub_sid,
                                ServerMessage::GameStarted {
                                    game_id: game_id.clone(),
                                    table_id: table_id.clone(),
                                    viewer_player_id,
                                    view,
                                },
                            );
                        }
                        for entry in initial_events {
                            for sub_sid in &subscribers {
                                send_to(
                                    &inner.sessions,
                                    sub_sid,
                                    ServerMessage::GameEvent {
                                        game_id: game_id.clone(),
                                        entry: entry.clone(),
                                    },
                                );
                            }
                        }

                        inner.replays.insert(game_id.clone(), replay);
                        inner.games.insert(game_id, game);
                    }
                    Err(err) => {
                        send_error(
                            &inner.sessions,
                            session_id,
                            "start_game_failed",
                            err.to_string(),
                        );
                    }
                }
            }
            ClientMessage::SpectateGame { game_id } => {
                // Remove caller from any previously watched game so stale updates never flip the UI.
                for (existing_id, existing_game) in inner.games.iter_mut() {
                    if existing_id != &game_id {
                        existing_game.spectators.remove(session_id);
                    }
                }
                if let Some(game) = inner.games.get_mut(&game_id) {
                    game.spectators.insert(session_id.to_string());
                    let view = game.view_for_session(session_id);
                    let table_id = game.table_id.clone();
                    send_to(
                        &inner.sessions,
                        session_id,
                        ServerMessage::GameStarted {
                            game_id,
                            table_id,
                            viewer_player_id: view.viewer_player_id.clone(),
                            view,
                        },
                    );
                } else {
                    send_error(
                        &inner.sessions,
                        session_id,
                        "game_not_found",
                        format!("Game '{game_id}' not found"),
                    );
                }
            }
            ClientMessage::StopSpectating { game_id } => {
                if let Some(game) = inner.games.get_mut(&game_id) {
                    game.spectators.remove(session_id);
                }
            }
            ClientMessage::GameAction { game_id, action } => {
                let Some(game) = inner.games.get_mut(&game_id) else {
                    send_error(
                        &inner.sessions,
                        session_id,
                        "game_not_found",
                        format!("Game '{game_id}' not found"),
                    );
                    return;
                };

                if let Err(err) = game.apply_human_action(session_id, &action) {
                    send_error(&inner.sessions, session_id, "invalid_action", err.to_string());
                    return;
                }

                let subscribers = game.subscriber_sessions();
                let new_events = game.drain_new_log_entries();
                let full_replay = game.full_replay();
                let is_over = game.state.game_over;
                let should_notify_over = is_over && !game.game_over_notified;
                let table_id = game.table_id.clone();
                let winner_id = game.state.winner.map(mage_core::player_id_to_string);
                let winner_name = game
                    .state
                    .winner
                    .and_then(|w| game.state.players.get(w))
                    .map(|p| p.name.clone());
                let reason = game
                    .state
                    .game_over_reason
                    .clone()
                    .unwrap_or_else(|| "Match concluded".to_string());

                if should_notify_over {
                    game.game_over_notified = true;
                }

                // Collect redacted views before borrowing `inner.sessions` / `inner.lobby`.
                let per_session_views: Vec<(String, mage_protocol::GameView)> = subscribers
                    .iter()
                    .map(|sid| (sid.clone(), game.view_for_session(sid)))
                    .collect();

                inner.replays.insert(game_id.clone(), full_replay);

                for entry in new_events {
                    for sub_sid in &subscribers {
                        send_to(
                            &inner.sessions,
                            sub_sid,
                            ServerMessage::GameEvent {
                                game_id: game_id.clone(),
                                entry: entry.clone(),
                            },
                        );
                    }
                }

                for (sub_sid, view) in per_session_views {
                    if should_notify_over {
                        send_to(
                            &inner.sessions,
                            &sub_sid,
                            ServerMessage::GameOver {
                                game_id: game_id.clone(),
                                winner_id: winner_id.clone(),
                                winner_name: winner_name.clone(),
                                reason: reason.clone(),
                                view,
                            },
                        );
                    } else {
                        send_to(
                            &inner.sessions,
                            &sub_sid,
                            ServerMessage::GameState {
                                game_id: game_id.clone(),
                                view,
                            },
                        );
                    }
                }

                if should_notify_over {
                    if let Some(updated_table) = inner.lobby.mark_finished(&table_id) {
                        broadcast_all(
                            &inner.sessions,
                            ServerMessage::TableUpdated {
                                table: updated_table,
                            },
                        );
                    }
                    let lobby = inner.lobby.snapshot();
                    broadcast_all(&inner.sessions, ServerMessage::LobbyState { lobby });
                }
            }
            ClientMessage::Chat { channel, text } => {
                let clean = text.trim();
                if clean.is_empty() {
                    return;
                }
                let sender = inner
                    .lobby
                    .username_for(session_id)
                    .map(str::to_owned)
                    .unwrap_or_else(|| "Guest".to_string());
                let msg = ServerMessage::ChatMessage {
                    channel: channel.clone(),
                    sender,
                    text: clean.to_string(),
                    timestamp: unix_timestamp_secs(),
                };
                if channel == "lobby" {
                    broadcast_all(&inner.sessions, msg);
                } else if let Some(game) = inner.games.get(&channel) {
                    for sub_sid in game.subscriber_sessions() {
                        send_to(&inner.sessions, &sub_sid, msg.clone());
                    }
                } else {
                    broadcast_all(&inner.sessions, msg);
                }
            }
        }
    }

    pub fn replay_for_game(&self, game_id: &str) -> Option<Vec<GameLogEntry>> {
        let inner = self.inner.lock().unwrap();
        if let Some(game) = inner.games.get(game_id) {
            return Some(game.full_replay());
        }
        inner.replays.get(game_id).cloned()
    }
}

fn send_to(sessions: &HashMap<String, OutboundTx>, session_id: &str, msg: ServerMessage) {
    if let Some(tx) = sessions.get(session_id) {
        let _ = tx.send(msg);
    }
}

fn send_error(
    sessions: &HashMap<String, OutboundTx>,
    session_id: &str,
    code: &str,
    message: String,
) {
    send_to(
        sessions,
        session_id,
        ServerMessage::Error {
            code: code.to_string(),
            message,
        },
    );
}

fn broadcast_all(sessions: &HashMap<String, OutboundTx>, msg: ServerMessage) {
    for tx in sessions.values() {
        let _ = tx.send(msg.clone());
    }
}
