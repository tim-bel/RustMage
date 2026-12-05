//! Core MTG rules engine for XMage Rust (`mage-core`).
//!
//! Architecture highlights:
//! - Arena/ID-indexed [`GameState`] backed by [`slotmap::SlotMap`] (`PlayerId`, `ObjectId`,
//!   `CardDefId`, `AbilityId`, `EffectId`, `WatcherId`) with zero shared mutable singletons.
//! - Fast `GameState::clone()` isolation for AI lookahead/MCTS rollouts and deterministic replay.
//! - Deterministic seeded RNG (`rand_chacha::ChaCha8Rng`) + `ActionRecord` replay log.
//! - Full turn/phase/step state machine, priority loop, mana payment, stack resolution + fizzling,
//!   non-blocking [`PendingChoice`] prompt/response loop, 7-layer continuous effects pipeline
//!   (Rule 613 with timestamps & dependency ordering), State-Based Actions (Rule 704),
//!   [`GameEvent`] bus, replacement effects (Rule 614), and [`Watcher`] tracking.

pub mod ability;
pub mod card;
pub mod choice;
pub mod combat;
pub mod continuous;
pub mod engine;
pub mod error;
pub mod event;
pub mod filter;
pub mod ids;
pub mod object;
pub mod player;
pub mod stack;
pub mod state;
pub mod types;
pub mod watcher;

// Re-export primary public API surface at crate root for ergonomic consumption
// by `mage-dsl`, `mage-protocol`, `mage-server`, and `mage-ai`.
pub use ability::{
    ActivatedAbilityDef, Cost, EffectSpec, EffectTarget, PlayerTarget, ReplacementEffectDef,
    ReplacementEffectKind, StaticAbilityDef, Timing, TokenSpec, TriggerCondition,
    TriggeredAbilityDef, ValueSpec,
};
pub use card::CardDef;
pub use choice::{
    ActionRecord, ChoiceKind, ChoiceResponse, GameAction, LegalAction, LogEntry,
    ObjectChoiceReason, PendingChoice,
};
pub use combat::{AttackAssignment, CombatState};
pub use continuous::{
    apply_layers, Characteristics, ContinuousEffect, ContinuousEffectKind, ContinuousTarget,
};
pub use error::{CoreError, CoreResult};
pub use event::{GameEvent, ReplacementEffect};
pub use filter::{
    legal_targets, matches_object, matches_target, Comparison, ControllerFilter, ObjectFilter,
    TargetFilter, TargetSpec,
};
pub use ids::{
    object_id_to_string, parse_object_id, parse_player_id, player_id_to_string, AbilityId,
    CardDefId, EffectId, ObjectId, ObjectRef, PlayerId, TargetId, WatcherId,
};
pub use object::GameObject;
pub use player::Player;
pub use stack::{PendingTrigger, StackEntry, StackEntryKind};
pub use state::{GameConfig, GameState};
pub use types::{
    CardType, Color, CounterType, Duration, Keyword, Layer, ManaColor, ManaCost, ManaPool,
    ManaSymbol, Phase, Step, SubType, SuperType, Zone,
};
pub use watcher::{Watcher, WatcherKind};
