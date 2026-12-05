//! WebSocket client/server message enums and player action payloads.

use serde::{Deserialize, Serialize};

use crate::lobby::{LobbyState, TableView};
use crate::types::{AiDifficulty, DeckFormat, DeckList, ManaColor};
use crate::views::{GameLogEntry, GameView};

/// Single attacker-to-defender combat assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackerDeclaration {
    pub attacker_id: String,
    pub defender_id: String,
}

/// Single blocker-to-attacker combat assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockerDeclaration {
    pub blocker_id: String,
    pub attacker_id: String,
}

/// Player's response to a `PendingChoiceView`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ChoiceResponse {
    YesNo {
        accepted: bool,
    },
    SelectObjects {
        #[serde(default)]
        object_ids: Vec<String>,
    },
    SelectTargets {
        #[serde(default)]
        target_ids: Vec<String>,
    },
    SelectOption {
        index: usize,
    },
    ChooseColor {
        color: ManaColor,
    },
    ChooseNumber {
        value: u32,
    },
    Mulligan {
        keep: bool,
        #[serde(default)]
        bottom_card_ids: Vec<String>,
    },
}

/// Action submitted by a player during an active game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PlayerAction {
    PassPriority,
    PlayLand {
        object_id: String,
    },
    CastSpell {
        object_id: String,
        #[serde(default)]
        targets: Vec<String>,
        #[serde(default)]
        x_value: Option<u32>,
        #[serde(default)]
        mode: Option<usize>,
    },
    ActivateAbility {
        object_id: String,
        ability_index: usize,
        #[serde(default)]
        targets: Vec<String>,
    },
    TapForMana {
        object_id: String,
        #[serde(default)]
        color: Option<ManaColor>,
    },
    DeclareAttackers {
        #[serde(default)]
        attackers: Vec<AttackerDeclaration>,
    },
    DeclareBlockers {
        #[serde(default)]
        blockers: Vec<BlockerDeclaration>,
    },
    SubmitChoice {
        choice_id: String,
        response: ChoiceResponse,
    },
    Concede,
}

/// Messages sent from the client to the server over WebSocket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientMessage {
    Authenticate {
        username: String,
    },
    GetLobby,
    CreateTable {
        name: String,
        format: DeckFormat,
        max_players: u8,
        vs_ai: bool,
        #[serde(default)]
        ai_difficulty: Option<AiDifficulty>,
        #[serde(default)]
        deck: Option<DeckList>,
    },
    JoinTable {
        table_id: String,
        #[serde(default)]
        deck: Option<DeckList>,
    },
    LeaveTable {
        table_id: String,
    },
    SubmitDeck {
        table_id: String,
        deck: DeckList,
    },
    StartTable {
        table_id: String,
    },
    SpectateGame {
        game_id: String,
    },
    StopSpectating {
        game_id: String,
    },
    GameAction {
        game_id: String,
        action: PlayerAction,
    },
    Chat {
        channel: String,
        text: String,
    },
    Ping {
        seq: u64,
    },
}

/// Messages pushed from the server to the client over WebSocket.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerMessage {
    Authenticated {
        session_id: String,
        username: String,
    },
    LobbyState {
        lobby: LobbyState,
    },
    TableUpdated {
        table: TableView,
    },
    GameStarted {
        game_id: String,
        table_id: String,
        #[serde(default)]
        viewer_player_id: Option<String>,
        view: GameView,
    },
    GameState {
        game_id: String,
        view: GameView,
    },
    GameEvent {
        game_id: String,
        entry: GameLogEntry,
    },
    GameOver {
        game_id: String,
        #[serde(default)]
        winner_id: Option<String>,
        #[serde(default)]
        winner_name: Option<String>,
        reason: String,
        view: GameView,
    },
    ChatMessage {
        channel: String,
        sender: String,
        text: String,
        timestamp: u64,
    },
    Error {
        code: String,
        message: String,
    },
    Pong {
        seq: u64,
    },
}
