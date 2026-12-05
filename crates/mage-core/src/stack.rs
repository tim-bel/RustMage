use crate::ability::EffectSpec;
use crate::filter::TargetSpec;
use crate::ids::{ObjectId, PlayerId, TargetId};
use crate::types::ManaCost;
use serde::{Deserialize, Serialize};

/// Distinguishes spells from activated/triggered abilities on the Stack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum StackEntryKind {
    Spell,
    ActivatedAbility { ability_index: usize },
    TriggeredAbility,
}

/// An item currently on the Stack waiting to resolve (LIFO).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StackEntry {
    /// Object ID on the stack (for spells, the card's ObjectId; for abilities, a transient stack ObjectId).
    pub id: ObjectId,
    /// Source permanent/card ObjectId.
    pub source_id: ObjectId,
    pub kind: StackEntryKind,
    pub controller_id: PlayerId,
    pub name: String,
    pub rules_text: String,
    pub mana_cost: ManaCost,
    pub targets: Vec<TargetId>,
    pub target_specs: Vec<TargetSpec>,
    pub x_value: u32,
    pub effects: Vec<EffectSpec>,
}

impl StackEntry {
    pub fn is_spell(&self) -> bool {
        matches!(self.kind, StackEntryKind::Spell)
    }

    pub fn is_ability(&self) -> bool {
        !self.is_spell()
    }
}

/// A triggered ability waiting to be placed on the stack during SBA/trigger checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PendingTrigger {
    pub source_id: ObjectId,
    pub controller_id: PlayerId,
    pub name: String,
    pub description: String,
    pub target_specs: Vec<TargetSpec>,
    pub effects: Vec<EffectSpec>,
    pub optional: bool,
}
