use crate::ids::{ObjectId, PlayerId, TargetId};
use crate::types::{ManaColor, Phase, Step};
use serde::{Deserialize, Serialize};

/// Why a `ChooseObjects` prompt was issued (so engine knows how to resume).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ObjectChoiceReason {
    CleanupDiscard,
    LegendRuleKeep { legend_name: String },
    DiscardEffect,
    SacrificeEffect,
    ScryTop,
    SearchLibraryToHand,
    SearchLibraryToBattlefield { tapped: bool },
}

/// Non-blocking choice request emitted by [`GameState`](crate::GameState) whenever player input is required.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingChoice {
    pub id: u64,
    pub player_id: PlayerId,
    pub kind: ChoiceKind,
}

/// Specific prompt payload for a [`PendingChoice`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChoiceKind {
    Priority,
    Mulligan {
        mulligan_count: u32,
        cards_to_bottom: usize,
    },
    DeclareAttackers {
        eligible_attackers: Vec<ObjectId>,
        valid_defenders: Vec<TargetId>,
    },
    DeclareBlockers {
        eligible_blockers: Vec<ObjectId>,
        attackers: Vec<ObjectId>,
    },
    ChooseTargets {
        prompt: String,
        min: usize,
        max: usize,
        valid_targets: Vec<TargetId>,
    },
    ChooseObjects {
        prompt: String,
        min: usize,
        max: usize,
        candidates: Vec<ObjectId>,
        reason: ObjectChoiceReason,
    },
    ChooseYesNo {
        prompt: String,
    },
    ChooseOption {
        prompt: String,
        options: Vec<String>,
    },
    ChooseColor {
        prompt: String,
    },
    ChooseNumber {
        prompt: String,
        min: i32,
        max: i32,
    },
}

/// Response submitted to resolve a non-priority [`PendingChoice`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChoiceResponse {
    YesNo(bool),
    Objects(Vec<ObjectId>),
    Targets(Vec<TargetId>),
    OptionIndex(usize),
    Color(ManaColor),
    Number(i32),
    Mulligan {
        keep: bool,
        bottom_cards: Vec<ObjectId>,
    },
}

/// All player actions accepted by `GameState::apply_action`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameAction {
    PassPriority,
    PlayLand {
        object_id: ObjectId,
    },
    CastSpell {
        object_id: ObjectId,
        targets: Vec<TargetId>,
        x_value: u32,
        mode: Option<usize>,
    },
    ActivateAbility {
        object_id: ObjectId,
        ability_index: usize,
        targets: Vec<TargetId>,
    },
    TapForMana {
        object_id: ObjectId,
        color: Option<ManaColor>,
    },
    DeclareAttackers {
        attackers: Vec<(ObjectId, TargetId)>,
    },
    DeclareBlockers {
        blockers: Vec<(ObjectId, ObjectId)>,
    },
    SubmitChoice {
        choice_id: u64,
        response: ChoiceResponse,
    },
    Concede,
}

/// Lightweight legal action descriptor returned by `GameState::legal_actions` for UIs and AI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegalAction {
    pub kind: String,
    pub object_id: Option<ObjectId>,
    pub ability_index: Option<usize>,
    pub label: String,
    pub requires_target: bool,
}

/// Human-readable game log entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LogEntry {
    pub seq: u64,
    pub turn: u32,
    pub phase: Phase,
    pub step: Step,
    pub text: String,
}

/// Deterministic replay record of a player action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActionRecord {
    pub seq: u64,
    pub turn: u32,
    pub step: Step,
    pub player_id: PlayerId,
    pub action: GameAction,
}
