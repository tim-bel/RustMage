use crate::card::CardDef;
use crate::choice::{ActionRecord, LogEntry, PendingChoice};
use crate::combat::CombatState;
use crate::continuous::ContinuousEffect;
use crate::event::{GameEvent, ReplacementEffect};
use crate::ids::{CardDefId, EffectId, ObjectId, PlayerId, WatcherId};
use crate::object::GameObject;
use crate::player::Player;
use crate::stack::{PendingTrigger, StackEntry};
use crate::types::{Phase, Step};
use crate::watcher::Watcher;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};
use slotmap::SlotMap;
use std::collections::BTreeMap;

/// Match configuration parameters.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameConfig {
    pub starting_life: i32,
    pub starting_hand_size: usize,
    pub skip_mulligans: bool,
    pub first_player_skips_draw: bool,
}

impl Default for GameConfig {
    fn default() -> Self {
        Self {
            starting_life: 20,
            starting_hand_size: 7,
            skip_mulligans: false,
            first_player_skips_draw: true,
        }
    }
}

/// Complete, self-contained, arena-indexed MTG game state.
///
/// Designed with zero shared mutable singletons so `GameState::clone()` produces a
/// completely isolated snapshot suitable for AI lookahead/MCTS rollouts and undo/replay.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameState {
    pub config: GameConfig,
    pub seed: u64,
    pub rng: ChaCha8Rng,

    // Arena storage indexed by typed SlotMap keys
    pub card_defs: SlotMap<CardDefId, CardDef>,
    pub card_defs_by_name: BTreeMap<String, CardDefId>,
    pub players: SlotMap<PlayerId, Player>,
    pub turn_order: Vec<PlayerId>,
    pub objects: SlotMap<ObjectId, GameObject>,

    // Shared zones & combat
    pub battlefield: Vec<ObjectId>,
    pub stack: Vec<StackEntry>,
    pub combat: CombatState,

    // Rules subsystems
    pub continuous_effects: SlotMap<EffectId, ContinuousEffect>,
    pub replacement_effects: Vec<ReplacementEffect>,
    pub watchers: SlotMap<WatcherId, Watcher>,
    pub pending_triggers: Vec<PendingTrigger>,

    // Turn / phase / step / priority state machine
    pub started: bool,
    pub turn_number: u32,
    pub phase: Phase,
    pub step: Step,
    pub active_player_index: usize,
    pub priority_player_index: Option<usize>,
    pub passed_priority_count: usize,
    pub cleanup_needs_repeat: bool,

    // Non-blocking choice loop & monotonic counters
    pub pending_choice: Option<PendingChoice>,
    pub next_choice_id: u64,
    pub next_timestamp: u64,
    pub next_replacement_id: u64,
    pub next_log_seq: u64,

    // Game outcome & audit/replay logs
    pub game_over: bool,
    pub winner: Option<PlayerId>,
    pub game_over_reason: Option<String>,
    pub log: Vec<LogEntry>,
    pub action_log: Vec<ActionRecord>,
    pub event_history: Vec<GameEvent>,

    // Per-call event buffer (drained and returned by `apply_action`)
    #[serde(skip)]
    pub(crate) recent_events: Vec<GameEvent>,
}

impl GameState {
    /// Create a fresh, deterministic [`GameState`] seeded with `seed`.
    pub fn new(seed: u64, config: GameConfig) -> Self {
        let mut watchers = SlotMap::with_key();
        watchers.insert(Watcher::spells_cast_this_turn());
        watchers.insert(Watcher::creatures_died_this_turn());
        watchers.insert(Watcher::damage_dealt_this_turn());
        watchers.insert(Watcher::life_gained_this_turn());
        watchers.insert(Watcher::life_lost_this_turn());
        watchers.insert(Watcher::attacked_this_turn());
        watchers.insert(Watcher::cards_drawn_this_turn());

        Self {
            config,
            seed,
            rng: ChaCha8Rng::seed_from_u64(seed),
            card_defs: SlotMap::with_key(),
            card_defs_by_name: BTreeMap::new(),
            players: SlotMap::with_key(),
            turn_order: Vec::new(),
            objects: SlotMap::with_key(),
            battlefield: Vec::new(),
            stack: Vec::new(),
            combat: CombatState::default(),
            continuous_effects: SlotMap::with_key(),
            replacement_effects: Vec::new(),
            watchers,
            pending_triggers: Vec::new(),
            started: false,
            turn_number: 0,
            phase: Phase::Beginning,
            step: Step::Untap,
            active_player_index: 0,
            priority_player_index: None,
            passed_priority_count: 0,
            cleanup_needs_repeat: false,
            pending_choice: None,
            next_choice_id: 1,
            next_timestamp: 1,
            next_replacement_id: 1,
            next_log_seq: 1,
            game_over: false,
            winner: None,
            game_over_reason: None,
            log: Vec::new(),
            action_log: Vec::new(),
            event_history: Vec::new(),
            recent_events: Vec::new(),
        }
    }

    pub fn active_player(&self) -> Option<PlayerId> {
        self.turn_order.get(self.active_player_index).copied()
    }

    pub fn priority_player(&self) -> Option<PlayerId> {
        self.priority_player_index
            .and_then(|idx| self.turn_order.get(idx).copied())
    }

    pub fn living_players(&self) -> Vec<PlayerId> {
        self.turn_order
            .iter()
            .copied()
            .filter(|pid| self.players.get(*pid).map(|p| !p.has_lost).unwrap_or(false))
            .collect()
    }

    pub fn battlefield_for_player(&self, player_id: PlayerId) -> Vec<ObjectId> {
        self.battlefield
            .iter()
            .copied()
            .filter(|&oid| {
                self.objects
                    .get(oid)
                    .map(|o| o.effective.controller_id == player_id)
                    .unwrap_or(false)
            })
            .collect()
    }

    pub fn next_timestamp(&mut self) -> u64 {
        let ts = self.next_timestamp;
        self.next_timestamp += 1;
        ts
    }

    pub fn next_choice_id(&mut self) -> u64 {
        let id = self.next_choice_id;
        self.next_choice_id += 1;
        id
    }

    /// Serialize this game state to JSON for snapshots, debugging, or persistence.
    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string(self)
    }

    /// Deserialize a game state snapshot from JSON.
    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }
}
