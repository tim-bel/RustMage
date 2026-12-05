use crate::event::GameEvent;
use crate::ids::{ObjectId, PlayerId, TargetId};
use crate::types::Zone;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

/// Tracks game history across a turn or entire match (mirrors `mage.watchers.Watcher`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watcher {
    pub name: String,
    pub reset_each_turn: bool,
    pub kind: WatcherKind,
}

/// Built-in and custom watcher state payloads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum WatcherKind {
    SpellsCast {
        total: u32,
        per_player: BTreeMap<PlayerId, u32>,
    },
    CreaturesDied {
        objects: Vec<ObjectId>,
    },
    DamageDealt {
        to_players: BTreeMap<PlayerId, u32>,
        by_source: BTreeMap<ObjectId, u32>,
    },
    LifeGained {
        per_player: BTreeMap<PlayerId, i32>,
    },
    LifeLost {
        per_player: BTreeMap<PlayerId, i32>,
    },
    AttackedThisTurn {
        attackers: BTreeSet<ObjectId>,
    },
    CardsDrawn {
        per_player: BTreeMap<PlayerId, u32>,
    },
    CustomCounter {
        value: i64,
    },
}

impl Watcher {
    pub fn spells_cast_this_turn() -> Self {
        Self {
            name: "SpellsCastThisTurn".into(),
            reset_each_turn: true,
            kind: WatcherKind::SpellsCast {
                total: 0,
                per_player: BTreeMap::new(),
            },
        }
    }

    pub fn creatures_died_this_turn() -> Self {
        Self {
            name: "CreaturesDiedThisTurn".into(),
            reset_each_turn: true,
            kind: WatcherKind::CreaturesDied {
                objects: Vec::new(),
            },
        }
    }

    pub fn damage_dealt_this_turn() -> Self {
        Self {
            name: "DamageDealtThisTurn".into(),
            reset_each_turn: true,
            kind: WatcherKind::DamageDealt {
                to_players: BTreeMap::new(),
                by_source: BTreeMap::new(),
            },
        }
    }

    pub fn life_gained_this_turn() -> Self {
        Self {
            name: "LifeGainedThisTurn".into(),
            reset_each_turn: true,
            kind: WatcherKind::LifeGained {
                per_player: BTreeMap::new(),
            },
        }
    }

    pub fn life_lost_this_turn() -> Self {
        Self {
            name: "LifeLostThisTurn".into(),
            reset_each_turn: true,
            kind: WatcherKind::LifeLost {
                per_player: BTreeMap::new(),
            },
        }
    }

    pub fn attacked_this_turn() -> Self {
        Self {
            name: "AttackedThisTurn".into(),
            reset_each_turn: true,
            kind: WatcherKind::AttackedThisTurn {
                attackers: BTreeSet::new(),
            },
        }
    }

    pub fn cards_drawn_this_turn() -> Self {
        Self {
            name: "CardsDrawnThisTurn".into(),
            reset_each_turn: true,
            kind: WatcherKind::CardsDrawn {
                per_player: BTreeMap::new(),
            },
        }
    }

    pub fn observe(&mut self, event: &GameEvent, is_creature: bool) {
        match (&mut self.kind, event) {
            (
                WatcherKind::SpellsCast { total, per_player },
                GameEvent::SpellCast { player_id, .. },
            ) => {
                *total += 1;
                *per_player.entry(*player_id).or_insert(0) += 1;
            }
            (
                WatcherKind::CreaturesDied { objects },
                GameEvent::ZoneChange {
                    object_id,
                    from: Zone::Battlefield,
                    to: Zone::Graveyard,
                    ..
                },
            ) if is_creature => {
                objects.push(*object_id);
            }
            (
                WatcherKind::DamageDealt {
                    to_players,
                    by_source,
                },
                GameEvent::DamageDealt {
                    source_id,
                    target,
                    amount,
                    ..
                },
            ) => {
                if let TargetId::Player(pid) = target {
                    *to_players.entry(*pid).or_insert(0) += *amount;
                }
                if let Some(sid) = source_id {
                    *by_source.entry(*sid).or_insert(0) += *amount;
                }
            }
            (
                WatcherKind::LifeGained { per_player },
                GameEvent::LifeChanged {
                    player_id, delta, ..
                },
            ) if *delta > 0 => {
                *per_player.entry(*player_id).or_insert(0) += *delta;
            }
            (
                WatcherKind::LifeLost { per_player },
                GameEvent::LifeChanged {
                    player_id, delta, ..
                },
            ) if *delta < 0 => {
                *per_player.entry(*player_id).or_insert(0) += -*delta;
            }
            (
                WatcherKind::AttackedThisTurn { attackers },
                GameEvent::AttackerDeclared { attacker_id, .. },
            ) => {
                attackers.insert(*attacker_id);
            }
            (WatcherKind::CardsDrawn { per_player }, GameEvent::CardDrawn { player_id, .. }) => {
                *per_player.entry(*player_id).or_insert(0) += 1;
            }
            _ => {}
        }
    }

    pub fn reset(&mut self) {
        match &mut self.kind {
            WatcherKind::SpellsCast { total, per_player } => {
                *total = 0;
                per_player.clear();
            }
            WatcherKind::CreaturesDied { objects } => objects.clear(),
            WatcherKind::DamageDealt {
                to_players,
                by_source,
            } => {
                to_players.clear();
                by_source.clear();
            }
            WatcherKind::LifeGained { per_player } => per_player.clear(),
            WatcherKind::LifeLost { per_player } => per_player.clear(),
            WatcherKind::AttackedThisTurn { attackers } => attackers.clear(),
            WatcherKind::CardsDrawn { per_player } => per_player.clear(),
            WatcherKind::CustomCounter { value } => *value = 0,
        }
    }
}
