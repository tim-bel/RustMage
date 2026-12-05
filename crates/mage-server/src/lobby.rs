//! Lobby, user sessions, and multiplayer/vs-AI table management.

use mage_protocol::{
    AiDifficulty, DeckFormat, DeckList, LobbyState, TableSeatView, TableStatus, TableView,
};
use std::collections::HashMap;
use std::time::{SystemTime, UNIX_EPOCH};
use uuid::Uuid;

/// Internal seat state for a table.
#[derive(Debug, Clone)]
pub struct TableSeat {
    pub seat_index: u8,
    pub session_id: Option<String>,
    pub player_name: Option<String>,
    pub is_ai: bool,
    pub ai_difficulty: Option<AiDifficulty>,
    pub deck: Option<DeckList>,
}

impl TableSeat {
    pub fn to_view(&self) -> TableSeatView {
        TableSeatView {
            seat_index: self.seat_index,
            player_name: self.player_name.clone(),
            is_ai: self.is_ai,
            ai_difficulty: self.ai_difficulty,
            deck_ready: self.deck.is_some(),
        }
    }
}

/// Internal lobby table record.
#[derive(Debug, Clone)]
pub struct TableRecord {
    pub table_id: String,
    pub name: String,
    pub host_session_id: String,
    pub host_name: String,
    pub format: DeckFormat,
    pub status: TableStatus,
    pub max_players: u8,
    pub seats: Vec<TableSeat>,
    pub game_id: Option<String>,
    pub created_at: u64,
}

impl TableRecord {
    pub fn to_view(&self) -> TableView {
        TableView {
            table_id: self.table_id.clone(),
            name: self.name.clone(),
            host: self.host_name.clone(),
            format: self.format,
            status: self.status,
            max_players: self.max_players,
            seats: self.seats.iter().map(TableSeat::to_view).collect(),
            game_id: self.game_id.clone(),
            created_at: self.created_at,
        }
    }

    pub fn recompute_status(&mut self) {
        if self.status == TableStatus::InProgress || self.status == TableStatus::Finished {
            return;
        }
        let all_filled = self
            .seats
            .iter()
            .all(|s| s.is_ai || s.session_id.is_some());
        let all_decks_ready = self.seats.iter().all(|s| s.deck.is_some());
        self.status = if all_filled && all_decks_ready {
            TableStatus::Ready
        } else {
            TableStatus::Waiting
        };
    }
}

/// Manages online user sessions and lobby tables.
#[derive(Debug, Default)]
pub struct LobbyManager {
    /// session_id -> username
    users: HashMap<String, String>,
    /// table_id -> TableRecord
    tables: HashMap<String, TableRecord>,
    table_order: Vec<String>,
}

impl LobbyManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_user(&mut self, session_id: String, username: String) {
        self.users.insert(session_id, username);
    }

    pub fn remove_user(&mut self, session_id: &str) -> Vec<TableView> {
        self.users.remove(session_id);
        let mut updated = Vec::new();
        for table in self.tables.values_mut() {
            if table.status == TableStatus::Waiting || table.status == TableStatus::Ready {
                let mut changed = false;
                for seat in &mut table.seats {
                    if seat.session_id.as_deref() == Some(session_id) {
                        seat.session_id = None;
                        seat.player_name = None;
                        seat.deck = None;
                        changed = true;
                    }
                }
                if changed {
                    table.recompute_status();
                    updated.push(table.to_view());
                }
            }
        }
        updated
    }

    pub fn username_for(&self, session_id: &str) -> Option<&str> {
        self.users.get(session_id).map(String::as_str)
    }

    pub fn snapshot(&self) -> LobbyState {
        let mut online_users: Vec<String> = self.users.values().cloned().collect();
        online_users.sort();
        online_users.dedup();

        let tables = self
            .table_order
            .iter()
            .filter_map(|id| self.tables.get(id).map(TableRecord::to_view))
            .collect();

        LobbyState {
            online_users,
            tables,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn create_table(
        &mut self,
        host_session_id: String,
        host_name: String,
        name: String,
        format: DeckFormat,
        max_players: u8,
        vs_ai: bool,
        ai_difficulty: Option<AiDifficulty>,
        host_deck: Option<DeckList>,
        default_ai_deck: Option<DeckList>,
    ) -> TableView {
        let max_players = max_players.clamp(2, 4);
        let table_id = Uuid::new_v4().to_string();
        let created_at = unix_timestamp_secs();

        let mut seats = Vec::with_capacity(max_players as usize);
        seats.push(TableSeat {
            seat_index: 0,
            session_id: Some(host_session_id.clone()),
            player_name: Some(host_name.clone()),
            is_ai: false,
            ai_difficulty: None,
            deck: host_deck,
        });

        let diff = ai_difficulty.unwrap_or_default();
        for idx in 1..max_players {
            if vs_ai {
                let bot_name = if max_players == 2 {
                    format!("XMage Bot ({diff:?})")
                } else {
                    format!("XMage Bot #{idx} ({diff:?})")
                };
                seats.push(TableSeat {
                    seat_index: idx,
                    session_id: None,
                    player_name: Some(bot_name),
                    is_ai: true,
                    ai_difficulty: Some(diff),
                    deck: default_ai_deck.clone(),
                });
            } else {
                seats.push(TableSeat {
                    seat_index: idx,
                    session_id: None,
                    player_name: None,
                    is_ai: false,
                    ai_difficulty: None,
                    deck: None,
                });
            }
        }

        let mut record = TableRecord {
            table_id: table_id.clone(),
            name: if name.trim().is_empty() {
                format!("{host_name}'s Table")
            } else {
                name
            },
            host_session_id,
            host_name,
            format,
            status: TableStatus::Waiting,
            max_players,
            seats,
            game_id: None,
            created_at,
        };
        record.recompute_status();
        let view = record.to_view();
        self.table_order.push(table_id.clone());
        self.tables.insert(table_id, record);
        view
    }

    pub fn join_table(
        &mut self,
        table_id: &str,
        session_id: String,
        username: String,
        deck: Option<DeckList>,
    ) -> Result<TableView, String> {
        let table = self
            .tables
            .get_mut(table_id)
            .ok_or_else(|| format!("Table '{table_id}' not found"))?;
        if table.status == TableStatus::InProgress || table.status == TableStatus::Finished {
            return Err("Cannot join a table that has already started".to_string());
        }
        if table
            .seats
            .iter()
            .any(|s| s.session_id.as_deref() == Some(session_id.as_str()))
        {
            return Ok(table.to_view());
        }
        let open_seat = table
            .seats
            .iter_mut()
            .find(|s| !s.is_ai && s.session_id.is_none())
            .ok_or_else(|| "Table is full".to_string())?;
        open_seat.session_id = Some(session_id);
        open_seat.player_name = Some(username);
        open_seat.deck = deck;
        table.recompute_status();
        Ok(table.to_view())
    }

    pub fn leave_table(&mut self, table_id: &str, session_id: &str) -> Result<TableView, String> {
        let table = self
            .tables
            .get_mut(table_id)
            .ok_or_else(|| format!("Table '{table_id}' not found"))?;
        for seat in &mut table.seats {
            if seat.session_id.as_deref() == Some(session_id) {
                seat.session_id = None;
                seat.player_name = None;
                seat.deck = None;
            }
        }
        table.recompute_status();
        Ok(table.to_view())
    }

    pub fn submit_deck(
        &mut self,
        table_id: &str,
        session_id: &str,
        deck: DeckList,
    ) -> Result<TableView, String> {
        let table = self
            .tables
            .get_mut(table_id)
            .ok_or_else(|| format!("Table '{table_id}' not found"))?;
        let seat = table
            .seats
            .iter_mut()
            .find(|s| s.session_id.as_deref() == Some(session_id))
            .ok_or_else(|| "You are not seated at this table".to_string())?;
        seat.deck = Some(deck);
        table.recompute_status();
        Ok(table.to_view())
    }

    pub fn get_table(&self, table_id: &str) -> Option<&TableRecord> {
        self.tables.get(table_id)
    }

    pub fn get_table_mut(&mut self, table_id: &str) -> Option<&mut TableRecord> {
        self.tables.get_mut(table_id)
    }

    pub fn mark_in_progress(&mut self, table_id: &str, game_id: String) -> Option<TableView> {
        let table = self.tables.get_mut(table_id)?;
        table.status = TableStatus::InProgress;
        table.game_id = Some(game_id);
        Some(table.to_view())
    }

    pub fn mark_finished(&mut self, table_id: &str) -> Option<TableView> {
        let table = self.tables.get_mut(table_id)?;
        table.status = TableStatus::Finished;
        Some(table.to_view())
    }
}

pub fn unix_timestamp_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
