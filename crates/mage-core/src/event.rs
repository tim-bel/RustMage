use crate::ability::ReplacementEffectKind;
use crate::ids::{ObjectId, PlayerId, TargetId};
use crate::types::{CounterType, Duration, Phase, Step, Zone};
use serde::{Deserialize, Serialize};

/// Event emitted on the [`GameState`](crate::GameState) event bus whenever game state changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum GameEvent {
    TurnStarted {
        turn: u32,
        active_player: PlayerId,
    },
    PhaseStarted {
        phase: Phase,
        active_player: PlayerId,
    },
    StepStarted {
        step: Step,
        active_player: PlayerId,
    },
    ZoneChange {
        object_id: ObjectId,
        from: Zone,
        to: Zone,
        controller_id: PlayerId,
    },
    DamageDealt {
        source_id: Option<ObjectId>,
        target: TargetId,
        amount: u32,
        is_combat: bool,
    },
    LifeChanged {
        player_id: PlayerId,
        delta: i32,
        new_life: i32,
    },
    CardDrawn {
        player_id: PlayerId,
        object_id: ObjectId,
    },
    CardDiscarded {
        player_id: PlayerId,
        object_id: ObjectId,
    },
    LandPlayed {
        player_id: PlayerId,
        object_id: ObjectId,
    },
    SpellCast {
        player_id: PlayerId,
        object_id: ObjectId,
    },
    AbilityActivated {
        player_id: PlayerId,
        source_id: ObjectId,
        ability_index: usize,
    },
    SpellCountered {
        object_id: ObjectId,
    },
    SpellFizzled {
        object_id: ObjectId,
    },
    PermanentTapped {
        object_id: ObjectId,
    },
    PermanentUntapped {
        object_id: ObjectId,
    },
    AttackerDeclared {
        attacker_id: ObjectId,
        defender: TargetId,
    },
    BlockerDeclared {
        blocker_id: ObjectId,
        attacker_id: ObjectId,
    },
    CounterAdded {
        object_id: ObjectId,
        counter: CounterType,
        count: u32,
    },
    CounterRemoved {
        object_id: ObjectId,
        counter: CounterType,
        count: u32,
    },
    TokenCreated {
        object_id: ObjectId,
        controller_id: PlayerId,
    },
    PlayerLost {
        player_id: PlayerId,
        reason: String,
    },
    GameEnded {
        winner: Option<PlayerId>,
        reason: String,
    },
}

/// An active replacement or prevention effect registered in [`GameState`](crate::GameState).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementEffect {
    pub id: u64,
    pub source_id: Option<ObjectId>,
    pub controller_id: PlayerId,
    pub duration: Duration,
    pub kind: ReplacementEffectKind,
    pub used: bool,
}
