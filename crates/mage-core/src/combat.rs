use crate::ids::{ObjectId, TargetId};
use serde::{Deserialize, Serialize};

/// One attacking creature's combat assignment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttackAssignment {
    pub attacker_id: ObjectId,
    /// Player or planeswalker being attacked.
    pub defender: TargetId,
    /// Ordered list of blockers (damage assignment order).
    pub blockers: Vec<ObjectId>,
}

/// Active combat state for the current Combat phase.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CombatState {
    pub attackers: Vec<AttackAssignment>,
    pub attackers_declared: bool,
    pub blockers_declared: bool,
    pub first_strike_dealt: bool,
}

impl CombatState {
    pub fn clear(&mut self) {
        self.attackers.clear();
        self.attackers_declared = false;
        self.blockers_declared = false;
        self.first_strike_dealt = false;
    }

    pub fn is_empty(&self) -> bool {
        self.attackers.is_empty()
    }

    pub fn is_attacking(&self, oid: ObjectId) -> bool {
        self.attackers.iter().any(|a| a.attacker_id == oid)
    }

    pub fn is_blocking(&self, oid: ObjectId) -> bool {
        self.attackers.iter().any(|a| a.blockers.contains(&oid))
    }

    pub fn remove_creature(&mut self, oid: ObjectId) {
        self.attackers.retain(|a| a.attacker_id != oid);
        for a in &mut self.attackers {
            a.blockers.retain(|&b| b != oid);
        }
    }
}
