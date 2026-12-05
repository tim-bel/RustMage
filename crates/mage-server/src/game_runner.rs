//! Live match controller bridging `mage-core`, `mage-dsl`, `mage-ai`, and `mage-protocol`.

use crate::lobby::TableRecord;
use crate::presets::default_deck_for_seat;
use mage_ai::{AiDifficulty as CoreAiDifficulty, AiPlayer};
use mage_core::{GameAction, GameConfig, GameState, PlayerId};
use mage_dsl::{register_deck_cards_in_game, CardPool};
use mage_protocol::{AiDifficulty, GameLogEntry, GameView, PlayerAction};
use std::collections::{HashMap, HashSet};
use thiserror::Error;
use uuid::Uuid;

#[derive(Debug, Error)]
pub enum GameRunnerError {
    #[error("Game error: {0}")]
    Engine(String),
    #[error("Not a seated player in this game")]
    NotAPlayer,
    #[error("Invalid action: {0}")]
    InvalidAction(String),
}

fn map_ai_difficulty(diff: AiDifficulty) -> CoreAiDifficulty {
    match diff {
        AiDifficulty::Easy => CoreAiDifficulty::Easy,
        AiDifficulty::Medium => CoreAiDifficulty::Medium,
        AiDifficulty::Hard => CoreAiDifficulty::Hard,
    }
}

/// A live running game instance managed by `mage-server`.
pub struct ActiveGame {
    pub game_id: String,
    pub table_id: String,
    pub state: GameState,
    /// session_id -> PlayerId
    pub session_to_player: HashMap<String, PlayerId>,
    /// PlayerId -> session_id
    pub player_to_session: HashMap<PlayerId, String>,
    /// Spectating session_ids
    pub spectators: HashSet<String>,
    /// AI controllers keyed by PlayerId
    pub ai_players: HashMap<PlayerId, AiPlayer>,
    /// Highest `LogEntry.seq` already broadcast via `GameEvent`
    pub last_broadcast_log_seq: u64,
    /// Whether `GameOver` has already been broadcast
    pub game_over_notified: bool,
}

impl ActiveGame {
    /// Initializes and starts a live `mage_core::GameState` from a lobby table.
    pub fn start_from_table(
        table: &TableRecord,
        pool: &CardPool,
        seed: u64,
    ) -> Result<Self, GameRunnerError> {
        let format_info = table.format.info();
        let config = GameConfig {
            starting_life: format_info.starting_life,
            starting_hand_size: 7,
            skip_mulligans: false,
            first_player_skips_draw: true,
        };

        let mut state = GameState::new(seed, config);
        state.register_basic_lands();

        // Resolve decks for every seat (falling back to curated presets if a seat has none).
        let mut seat_decks = Vec::with_capacity(table.seats.len());
        let mut all_names: HashSet<String> = HashSet::new();
        for seat in &table.seats {
            let deck = seat
                .deck
                .clone()
                .unwrap_or_else(|| default_deck_for_seat(seat.seat_index));
            for entry in &deck.mainboard {
                all_names.insert(entry.name.clone());
            }
            seat_decks.push(deck);
        }

        // Register all referenced cards from the `mage-dsl` pool into `mage-core`.
        let name_refs: Vec<&str> = all_names.iter().map(String::as_str).collect();
        let _missing = register_deck_cards_in_game(pool, name_refs, &mut state);

        let mut session_to_player = HashMap::new();
        let mut player_to_session = HashMap::new();
        let mut ai_players = HashMap::new();

        for (idx, (seat, deck)) in table.seats.iter().zip(seat_decks.iter()).enumerate() {
            let name = seat
                .player_name
                .clone()
                .unwrap_or_else(|| format!("Player {}", idx + 1));
            let pid = state.add_player(name, seat.is_ai);

            if let Some(sid) = &seat.session_id {
                session_to_player.insert(sid.clone(), pid);
                player_to_session.insert(pid, sid.clone());
            }
            if seat.is_ai {
                let diff = map_ai_difficulty(seat.ai_difficulty.unwrap_or_default());
                ai_players.insert(
                    pid,
                    AiPlayer::with_difficulty(diff, seed.wrapping_add(idx as u64 * 1337 + 17)),
                );
            }

            // Add cards that exist in `state` (filtering out any uncatalogued custom names safely).
            let expanded = deck.expand_mainboard();
            let valid_names: Vec<&str> = expanded
                .iter()
                .map(String::as_str)
                .filter(|n| state.card_def_by_name(n).is_some())
                .collect();

            if valid_names.is_empty() {
                let fallback = vec!["Mountain"; 20];
                state
                    .add_deck_by_names(pid, &fallback)
                    .map_err(|e| GameRunnerError::Engine(e.to_string()))?;
            } else {
                state
                    .add_deck_by_names(pid, &valid_names)
                    .map_err(|e| GameRunnerError::Engine(e.to_string()))?;
            }
        }

        state
            .start_game()
            .map_err(|e| GameRunnerError::Engine(e.to_string()))?;

        let mut active = Self {
            game_id: Uuid::new_v4().to_string(),
            table_id: table.table_id.clone(),
            state,
            session_to_player,
            player_to_session,
            spectators: HashSet::new(),
            ai_players,
            last_broadcast_log_seq: 0,
            game_over_notified: false,
        };

        // Advance any initial AI decisions (e.g. if AI goes first for mulligan/priority).
        active.drive_ai_turns();
        Ok(active)
    }

    /// Applies an action submitted by a human session, auto-tapping mana sources if needed
    /// for `CastSpell`, then drives any subsequent AI turns.
    pub fn apply_human_action(
        &mut self,
        session_id: &str,
        action: &PlayerAction,
    ) -> Result<(), GameRunnerError> {
        let &pid = self
            .session_to_player
            .get(session_id)
            .ok_or(GameRunnerError::NotAPlayer)?;

        let core_action = action
            .to_core()
            .map_err(GameRunnerError::InvalidAction)?;

        // Convenience auto-tap for human UX: if casting a spell and mana pool is short
        // but untapped lands can pay the cost, tap them automatically before casting.
        if let GameAction::CastSpell {
            object_id, x_value, ..
        } = &core_action
        {
            self.auto_tap_for_spell(pid, *object_id, *x_value);
        }

        self.state
            .apply_action(pid, core_action)
            .map_err(|e| GameRunnerError::Engine(e.to_string()))?;

        self.drive_ai_turns();
        Ok(())
    }

    /// Automatically taps untapped mana sources controlled by `pid` when `mana_pool` is short
    /// for casting `spell_oid` (atomic: rolls back if the cost still cannot be paid).
    fn auto_tap_for_spell(&mut self, pid: PlayerId, spell_oid: mage_core::ObjectId, x_value: u32) {
        let Some(cost) = self.state.objects.get(spell_oid).map(|o| o.mana_cost.clone()) else {
            return;
        };
        if self.state.players[pid].mana_pool.can_pay(&cost, x_value) {
            return;
        }
        if !self
            .state
            .available_mana_including_sources(pid)
            .can_pay(&cost, x_value)
        {
            return;
        }

        let mut working = self.state.clone();
        for _ in 0..24 {
            if working.players[pid].mana_pool.can_pay(&cost, x_value) {
                self.state = working;
                return;
            }
            let next_source = working
                .legal_actions(pid)
                .into_iter()
                .find(|la| la.kind == "tap_for_mana")
                .and_then(|la| la.object_id);
            let Some(source_oid) = next_source else {
                break;
            };
            if working
                .apply_action(
                    pid,
                    GameAction::TapForMana {
                        object_id: source_oid,
                        color: None,
                    },
                )
                .is_err()
            {
                break;
            }
        }
        if working.players[pid].mana_pool.can_pay(&cost, x_value) {
            self.state = working;
        }
    }

    /// Drives AI players whenever `state.pending_choice` belongs to an AI seat.
    pub fn drive_ai_turns(&mut self) -> usize {
        const MAX_AI_STEPS_PER_TICK: usize = 250;
        let mut steps = 0;

        while !self.state.game_over && steps < MAX_AI_STEPS_PER_TICK {
            let Some(choice) = self.state.pending_choice.clone() else {
                break;
            };
            let pid = choice.player_id;
            let Some(ai) = self.ai_players.get_mut(&pid) else {
                // Waiting on a human player
                break;
            };

            let action = ai.choose_action(&self.state, pid);
            if self.state.apply_action(pid, action).is_err()
                && self
                    .state
                    .apply_action(pid, GameAction::PassPriority)
                    .is_err()
            {
                break;
            }
            steps += 1;
        }
        steps
    }

    /// Returns a strictly redacted `GameView` scoped to `session_id` (or spectator view).
    pub fn view_for_session(&self, session_id: &str) -> GameView {
        let viewer_pid = self.session_to_player.get(session_id).copied();
        GameView::from_state(&self.game_id, &self.state, viewer_pid)
    }

    /// Returns all subscribed session IDs (human players + spectators).
    pub fn subscriber_sessions(&self) -> Vec<String> {
        let mut out: Vec<String> = self.session_to_player.keys().cloned().collect();
        for spec in &self.spectators {
            if !self.session_to_player.contains_key(spec) {
                out.push(spec.clone());
            }
        }
        out
    }

    /// Drains newly recorded log entries since the last broadcast.
    pub fn drain_new_log_entries(&mut self) -> Vec<GameLogEntry> {
        let mut entries = Vec::new();
        for entry in &self.state.log {
            if entry.seq > self.last_broadcast_log_seq {
                entries.push(GameLogEntry::from_core(entry));
                self.last_broadcast_log_seq = entry.seq;
            }
        }
        entries
    }

    /// Returns the full replay log for this game.
    pub fn full_replay(&self) -> Vec<GameLogEntry> {
        self.state.log.iter().map(GameLogEntry::from_core).collect()
    }
}
