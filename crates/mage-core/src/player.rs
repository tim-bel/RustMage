use crate::ids::ObjectId;
use crate::types::ManaPool;
use serde::{Deserialize, Serialize};

/// A player participating in a match, owning private & public card zones.
///
/// Note on library ordering: the **top** of `library` is the **last** element (`library.last()`),
/// so drawing from the top is `library.pop()` in O(1) time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Player {
    pub name: String,
    pub is_ai: bool,
    pub life: i32,
    pub poison: u32,
    pub has_lost: bool,
    pub lost_reason: Option<String>,
    pub drew_from_empty_library: bool,
    pub mana_pool: ManaPool,
    pub lands_played_this_turn: u32,
    pub max_lands_per_turn: u32,
    pub max_hand_size: usize,
    pub mulligan_count: u32,
    pub mulligan_done: bool,
    /// Top of library is the last element (`pop()` draws from top).
    pub library: Vec<ObjectId>,
    pub hand: Vec<ObjectId>,
    pub graveyard: Vec<ObjectId>,
    pub exile: Vec<ObjectId>,
    pub command: Vec<ObjectId>,
}

impl Player {
    pub fn new(name: impl Into<String>, is_ai: bool, starting_life: i32) -> Self {
        Self {
            name: name.into(),
            is_ai,
            life: starting_life,
            poison: 0,
            has_lost: false,
            lost_reason: None,
            drew_from_empty_library: false,
            mana_pool: ManaPool::empty(),
            lands_played_this_turn: 0,
            max_lands_per_turn: 1,
            max_hand_size: 7,
            mulligan_count: 0,
            mulligan_done: false,
            library: Vec::new(),
            hand: Vec::new(),
            graveyard: Vec::new(),
            exile: Vec::new(),
            command: Vec::new(),
        }
    }

    pub fn library_top(&self) -> Option<ObjectId> {
        self.library.last().copied()
    }

    pub fn push_library_top(&mut self, id: ObjectId) {
        self.library.push(id);
    }

    pub fn push_library_bottom(&mut self, id: ObjectId) {
        self.library.insert(0, id);
    }

    pub fn can_play_land(&self) -> bool {
        self.lands_played_this_turn < self.max_lands_per_turn
    }
}
