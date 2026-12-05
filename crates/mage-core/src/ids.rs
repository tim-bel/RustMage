use serde::{Deserialize, Serialize};
use slotmap::{new_key_type, Key, KeyData};
use std::fmt;

new_key_type! {
    /// Unique identifier for a player in a [`GameState`](crate::GameState).
    pub struct PlayerId;
    /// Unique identifier for a game object (card, permanent, token, stack ability).
    pub struct ObjectId;
    /// Unique identifier for a registered card definition blueprint.
    pub struct CardDefId;
    /// Unique identifier for an ability instance.
    pub struct AbilityId;
    /// Unique identifier for an active continuous effect.
    pub struct EffectId;
    /// Unique identifier for a game state watcher.
    pub struct WatcherId;
}

impl fmt::Display for PlayerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "p_{:x}", self.data().as_ffi())
    }
}

impl fmt::Display for ObjectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "o_{:x}", self.data().as_ffi())
    }
}

impl fmt::Display for CardDefId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "c_{:x}", self.data().as_ffi())
    }
}

impl fmt::Display for AbilityId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a_{:x}", self.data().as_ffi())
    }
}

impl fmt::Display for EffectId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "e_{:x}", self.data().as_ffi())
    }
}

impl fmt::Display for WatcherId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "w_{:x}", self.data().as_ffi())
    }
}

/// Convert a [`PlayerId`] to a stable wire-friendly string.
pub fn player_id_to_string(id: PlayerId) -> String {
    id.to_string()
}

/// Parse a [`PlayerId`] from a wire-friendly string produced by [`player_id_to_string`].
pub fn parse_player_id(s: &str) -> Option<PlayerId> {
    let hex = s.strip_prefix("p_")?;
    let raw = u64::from_str_radix(hex, 16).ok()?;
    Some(PlayerId::from(KeyData::from_ffi(raw)))
}

/// Convert an [`ObjectId`] to a stable wire-friendly string.
pub fn object_id_to_string(id: ObjectId) -> String {
    id.to_string()
}

/// Parse an [`ObjectId`] from a wire-friendly string produced by [`object_id_to_string`].
pub fn parse_object_id(s: &str) -> Option<ObjectId> {
    let hex = s.strip_prefix("o_")?;
    let raw = u64::from_str_radix(hex, 16).ok()?;
    Some(ObjectId::from(KeyData::from_ffi(raw)))
}

/// A target of a spell, ability, or combat attack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum TargetId {
    Object(ObjectId),
    Player(PlayerId),
}

impl fmt::Display for TargetId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TargetId::Object(id) => write!(f, "{id}"),
            TargetId::Player(id) => write!(f, "{id}"),
        }
    }
}

impl TargetId {
    /// Parse a [`TargetId`] formatted by `Display` (`"o_..."` or `"p_..."`).
    pub fn parse_str(s: &str) -> Option<Self> {
        if let Some(o) = parse_object_id(s) {
            Some(TargetId::Object(o))
        } else {
            parse_player_id(s).map(TargetId::Player)
        }
    }
}

/// A zone-aware object reference (mirrors XMage's `MageObjectReference`).
/// If the object changes zones, its `zcc` (zone change counter) increments and
/// old references no longer refer to the same game object (Rule 400.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ObjectRef {
    pub id: ObjectId,
    pub zcc: u32,
}

impl ObjectRef {
    pub fn new(id: ObjectId, zcc: u32) -> Self {
        Self { id, zcc }
    }
}
