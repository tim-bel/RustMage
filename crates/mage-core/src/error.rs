use crate::ids::{ObjectId, PlayerId};
use thiserror::Error;

/// Errors returned by rules engine operations and action validation.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum CoreError {
    #[error("invalid mana cost syntax: {0}")]
    InvalidManaCost(String),

    #[error("insufficient mana to pay cost")]
    InsufficientMana,

    #[error("player {0} does not currently have priority")]
    NotPriorityPlayer(PlayerId),

    #[error("action is not legal in the current phase/step or with a non-empty stack")]
    WrongTiming,

    #[error("player has already played their maximum number of lands this turn")]
    LandLimitReached,

    #[error("object {0} was not found")]
    ObjectNotFound(ObjectId),

    #[error("player {0} was not found")]
    PlayerNotFound(PlayerId),

    #[error("card definition '{0}' was not found")]
    CardDefNotFound(String),

    #[error("object {0} is not in the required zone")]
    InvalidZone(ObjectId),

    #[error("invalid target selection: {0}")]
    InvalidTarget(String),

    #[error("invalid choice submission: {0}")]
    InvalidChoice(String),

    #[error("illegal attacker {0}: {1}")]
    IllegalAttacker(ObjectId, String),

    #[error("illegal blocker {0}: {1}")]
    IllegalBlocker(ObjectId, String),

    #[error("ability index {1} not found on object {0}")]
    AbilityNotFound(ObjectId, usize),

    #[error("cost cannot be paid: {0}")]
    CannotPayCost(String),

    #[error("game is already over")]
    GameOver,

    #[error("rules violation: {0}")]
    RuleViolation(String),
}

pub type CoreResult<T> = Result<T, CoreError>;
