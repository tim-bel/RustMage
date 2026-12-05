//! Game state view types with hidden-zone redaction.

use serde::{Deserialize, Serialize};

use crate::types::ManaColor;

/// Player's floating mana pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ManaPoolView {
    pub w: u32,
    pub u: u32,
    pub b: u32,
    pub r: u32,
    pub g: u32,
    pub c: u32,
}

/// Counter stack on a permanent or player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CounterView {
    pub kind: String,
    pub count: u32,
}

/// Card view in hand, graveyard, exile, or command zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardView {
    pub object_id: String,
    pub name: String,
    pub mana_cost: String,
    pub cmc: u32,
    pub colors: Vec<ManaColor>,
    pub card_types: Vec<String>,
    pub subtypes: Vec<String>,
    pub supertypes: Vec<String>,
    pub rules_text: String,
    pub keywords: Vec<String>,
    #[serde(default)]
    pub power: Option<i32>,
    #[serde(default)]
    pub toughness: Option<i32>,
    #[serde(default)]
    pub loyalty: Option<i32>,
    #[serde(default)]
    pub set_code: Option<String>,
    pub owner_id: String,
    pub controller_id: String,
}

/// Battlefield permanent view with live continuous-effect state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermanentView {
    pub object_id: String,
    pub name: String,
    pub mana_cost: String,
    pub cmc: u32,
    pub colors: Vec<ManaColor>,
    pub card_types: Vec<String>,
    pub subtypes: Vec<String>,
    pub supertypes: Vec<String>,
    pub rules_text: String,
    pub keywords: Vec<String>,
    #[serde(default)]
    pub power: Option<i32>,
    #[serde(default)]
    pub toughness: Option<i32>,
    #[serde(default)]
    pub base_power: Option<i32>,
    #[serde(default)]
    pub base_toughness: Option<i32>,
    pub damage: u32,
    #[serde(default)]
    pub loyalty: Option<i32>,
    pub tapped: bool,
    pub summoning_sick: bool,
    pub attacking: bool,
    pub blocking: bool,
    pub counters: Vec<CounterView>,
    #[serde(default)]
    pub attached_to: Option<String>,
    pub attachments: Vec<String>,
    pub owner_id: String,
    pub controller_id: String,
    pub is_token: bool,
}

/// Spell or ability currently on the stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackObjectView {
    pub object_id: String,
    #[serde(default)]
    pub source_object_id: Option<String>,
    pub name: String,
    pub controller_id: String,
    pub is_ability: bool,
    pub rules_text: String,
    pub mana_cost: String,
    pub targets: Vec<String>,
}

/// Active combat assignment pairing an attacker with its defender and blockers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CombatPairView {
    pub attacker_id: String,
    pub defender_id: String,
    pub blocker_ids: Vec<String>,
}

/// Single entry in the game event/replay log.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameLogEntry {
    pub seq: u64,
    pub turn: u32,
    pub phase: String,
    pub text: String,
}

/// UI hint describing a legal action available during priority.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalActionHint {
    pub kind: String,
    #[serde(default)]
    pub object_id: Option<String>,
    #[serde(default)]
    pub ability_index: Option<usize>,
    pub label: String,
    pub requires_target: bool,
}

/// Non-blocking prompt requesting input from a specific player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum PendingChoiceView {
    Priority {
        choice_id: String,
        player_id: String,
        legal_actions: Vec<LegalActionHint>,
    },
    Mulligan {
        choice_id: String,
        player_id: String,
        mulligan_count: u8,
        cards_to_bottom: u8,
    },
    DeclareAttackers {
        choice_id: String,
        player_id: String,
        eligible_attacker_ids: Vec<String>,
        valid_defender_ids: Vec<String>,
    },
    DeclareBlockers {
        choice_id: String,
        player_id: String,
        eligible_blocker_ids: Vec<String>,
        attacker_ids: Vec<String>,
    },
    ChooseTargets {
        choice_id: String,
        player_id: String,
        prompt: String,
        min: usize,
        max: usize,
        valid_target_ids: Vec<String>,
    },
    ChooseObjects {
        choice_id: String,
        player_id: String,
        prompt: String,
        min: usize,
        max: usize,
        candidate_ids: Vec<String>,
    },
    ChooseYesNo {
        choice_id: String,
        player_id: String,
        prompt: String,
    },
    ChooseOption {
        choice_id: String,
        player_id: String,
        prompt: String,
        options: Vec<String>,
    },
    ChooseColor {
        choice_id: String,
        player_id: String,
        prompt: String,
    },
    ChooseNumber {
        choice_id: String,
        player_id: String,
        prompt: String,
        min: u32,
        max: u32,
    },
}

impl PendingChoiceView {
    pub fn player_id(&self) -> &str {
        match self {
            PendingChoiceView::Priority { player_id, .. }
            | PendingChoiceView::Mulligan { player_id, .. }
            | PendingChoiceView::DeclareAttackers { player_id, .. }
            | PendingChoiceView::DeclareBlockers { player_id, .. }
            | PendingChoiceView::ChooseTargets { player_id, .. }
            | PendingChoiceView::ChooseObjects { player_id, .. }
            | PendingChoiceView::ChooseYesNo { player_id, .. }
            | PendingChoiceView::ChooseOption { player_id, .. }
            | PendingChoiceView::ChooseColor { player_id, .. }
            | PendingChoiceView::ChooseNumber { player_id, .. } => player_id,
        }
    }

    pub fn choice_id(&self) -> &str {
        match self {
            PendingChoiceView::Priority { choice_id, .. }
            | PendingChoiceView::Mulligan { choice_id, .. }
            | PendingChoiceView::DeclareAttackers { choice_id, .. }
            | PendingChoiceView::DeclareBlockers { choice_id, .. }
            | PendingChoiceView::ChooseTargets { choice_id, .. }
            | PendingChoiceView::ChooseObjects { choice_id, .. }
            | PendingChoiceView::ChooseYesNo { choice_id, .. }
            | PendingChoiceView::ChooseOption { choice_id, .. }
            | PendingChoiceView::ChooseColor { choice_id, .. }
            | PendingChoiceView::ChooseNumber { choice_id, .. } => choice_id,
        }
    }
}

/// View of a single player's zones and status.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlayerView {
    pub player_id: String,
    pub name: String,
    pub is_ai: bool,
    pub life: i32,
    pub poison: u32,
    pub has_lost: bool,
    pub library_count: usize,
    pub hand_count: usize,
    /// Populated ONLY when `player_id == viewer_player_id`; empty otherwise.
    pub hand: Vec<CardView>,
    pub battlefield: Vec<PermanentView>,
    pub graveyard: Vec<CardView>,
    pub exile: Vec<CardView>,
    pub command: Vec<CardView>,
    pub mana_pool: ManaPoolView,
    pub lands_played_this_turn: u32,
    pub max_lands_per_turn: u32,
}

/// Complete viewer-scoped snapshot of a running game.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameView {
    pub game_id: String,
    pub turn_number: u32,
    pub phase: String,
    pub step: String,
    pub active_player_id: String,
    #[serde(default)]
    pub priority_player_id: Option<String>,
    #[serde(default)]
    pub viewer_player_id: Option<String>,
    pub players: Vec<PlayerView>,
    pub stack: Vec<StackObjectView>,
    pub combat: Vec<CombatPairView>,
    #[serde(default)]
    pub pending_choice: Option<PendingChoiceView>,
    pub game_over: bool,
    #[serde(default)]
    pub winner_id: Option<String>,
    pub log: Vec<GameLogEntry>,
}

impl GameView {
    /// Returns a strictly redacted copy of this `GameView` scoped to `viewer_id`.
    ///
    /// Hidden-zone invariants enforced:
    /// - Only the viewer's own `hand` contains `CardView` items; all other players'
    ///   `hand` vectors are cleared while preserving `hand_count`.
    /// - Libraries are never represented beyond `library_count`.
    /// - `pending_choice` is cleared unless its `player_id` matches `viewer_id`.
    pub fn redacted_for(&self, viewer_id: Option<&str>) -> Self {
        let mut view = self.clone();
        view.viewer_player_id = viewer_id.map(str::to_owned);

        for player in &mut view.players {
            let is_viewer = viewer_id.is_some_and(|v| v == player.player_id);
            if !is_viewer {
                player.hand.clear();
            }
        }

        if let Some(choice) = &view.pending_choice {
            let is_viewer = viewer_id.is_some_and(|v| v == choice.player_id());
            if !is_viewer {
                view.pending_choice = None;
            }
        }

        view
    }
}
