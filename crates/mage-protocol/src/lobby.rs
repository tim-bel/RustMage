//! Lobby, table, and seat view types.

use serde::{Deserialize, Serialize};

use crate::types::{AiDifficulty, DeckFormat, TableStatus};

/// A single seat at a lobby table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableSeatView {
    pub seat_index: u8,
    #[serde(default)]
    pub player_name: Option<String>,
    pub is_ai: bool,
    #[serde(default)]
    pub ai_difficulty: Option<AiDifficulty>,
    pub deck_ready: bool,
}

/// Summary view of a lobby table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TableView {
    pub table_id: String,
    pub name: String,
    pub host: String,
    pub format: DeckFormat,
    pub status: TableStatus,
    pub max_players: u8,
    pub seats: Vec<TableSeatView>,
    #[serde(default)]
    pub game_id: Option<String>,
    pub created_at: u64,
}

/// Snapshot of online users and active tables in the lobby.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct LobbyState {
    pub online_users: Vec<String>,
    pub tables: Vec<TableView>,
}
