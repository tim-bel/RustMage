//! Data-driven card definition schema (TOML/JSON serializable).

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use std::fmt;

/// MTG WUBRG colors. Serialized as `"W"`, `"U"`, `"B"`, `"R"`, `"G"`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Color {
    W,
    U,
    B,
    R,
    G,
}

impl Color {
    pub fn wubrg_index(self) -> usize {
        match self {
            Color::W => 0,
            Color::U => 1,
            Color::B => 2,
            Color::R => 3,
            Color::G => 4,
        }
    }

    pub fn from_wubrg_index(idx: usize) -> Self {
        match idx {
            0 => Color::W,
            1 => Color::U,
            2 => Color::B,
            3 => Color::R,
            _ => Color::G,
        }
    }

    pub fn from_str_loose(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "W" | "WHITE" => Some(Color::W),
            "U" | "BLUE" => Some(Color::U),
            "B" | "BLACK" => Some(Color::B),
            "R" | "RED" => Some(Color::R),
            "G" | "GREEN" => Some(Color::G),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Color::W => "W",
            Color::U => "U",
            Color::B => "B",
            Color::R => "R",
            Color::G => "G",
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// MTG Card Types matching `mage.constants.CardType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CardType {
    Artifact,
    Battle,
    Conspiracy,
    Creature,
    Dungeon,
    Enchantment,
    Instant,
    Kindred,
    Land,
    Phenomenon,
    Plane,
    Planeswalker,
    Scheme,
    Sorcery,
    Vanguard,
}

impl CardType {
    pub fn from_java_enum(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "ARTIFACT" => Some(Self::Artifact),
            "BATTLE" => Some(Self::Battle),
            "CONSPIRACY" => Some(Self::Conspiracy),
            "CREATURE" => Some(Self::Creature),
            "DUNGEON" => Some(Self::Dungeon),
            "ENCHANTMENT" => Some(Self::Enchantment),
            "INSTANT" => Some(Self::Instant),
            "KINDRED" | "TRIBAL" => Some(Self::Kindred),
            "LAND" => Some(Self::Land),
            "PHENOMENON" => Some(Self::Phenomenon),
            "PLANE" => Some(Self::Plane),
            "PLANESWALKER" => Some(Self::Planeswalker),
            "SCHEME" => Some(Self::Scheme),
            "SORCERY" => Some(Self::Sorcery),
            "VANGUARD" => Some(Self::Vanguard),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Artifact => "Artifact",
            Self::Battle => "Battle",
            Self::Conspiracy => "Conspiracy",
            Self::Creature => "Creature",
            Self::Dungeon => "Dungeon",
            Self::Enchantment => "Enchantment",
            Self::Instant => "Instant",
            Self::Kindred => "Kindred",
            Self::Land => "Land",
            Self::Phenomenon => "Phenomenon",
            Self::Plane => "Plane",
            Self::Planeswalker => "Planeswalker",
            Self::Scheme => "Scheme",
            Self::Sorcery => "Sorcery",
            Self::Vanguard => "Vanguard",
        }
    }

    pub fn is_permanent(self) -> bool {
        matches!(
            self,
            Self::Artifact
                | Self::Battle
                | Self::Creature
                | Self::Enchantment
                | Self::Land
                | Self::Planeswalker
        )
    }
}

impl fmt::Display for CardType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// MTG SuperTypes matching `mage.constants.SuperType`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum SuperType {
    Basic,
    Elite,
    Legendary,
    Ongoing,
    Snow,
    World,
}

impl SuperType {
    pub fn from_java_enum(s: &str) -> Option<Self> {
        match s.trim().to_ascii_uppercase().as_str() {
            "BASIC" => Some(Self::Basic),
            "ELITE" => Some(Self::Elite),
            "LEGENDARY" => Some(Self::Legendary),
            "ONGOING" => Some(Self::Ongoing),
            "SNOW" => Some(Self::Snow),
            "WORLD" => Some(Self::World),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Basic => "Basic",
            Self::Elite => "Elite",
            Self::Legendary => "Legendary",
            Self::Ongoing => "Ongoing",
            Self::Snow => "Snow",
            Self::World => "World",
        }
    }
}

impl fmt::Display for SuperType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// MTG Rarities matching `mage.constants.Rarity`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rarity {
    Land,
    #[default]
    Common,
    Uncommon,
    Rare,
    Mythic,
    Special,
    Bonus,
}

impl Rarity {
    pub fn from_java_enum(s: &str) -> Self {
        match s.trim().to_ascii_uppercase().as_str() {
            "LAND" => Self::Land,
            "COMMON" => Self::Common,
            "UNCOMMON" => Self::Uncommon,
            "RARE" => Self::Rare,
            "MYTHIC" => Self::Mythic,
            "SPECIAL" => Self::Special,
            "BONUS" => Self::Bonus,
            _ => Self::Common,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Land => "land",
            Self::Common => "common",
            Self::Uncommon => "uncommon",
            Self::Rare => "rare",
            Self::Mythic => "mythic",
            Self::Special => "special",
            Self::Bonus => "bonus",
        }
    }
}

/// Card structural layout matching XMage card superclasses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CardLayout {
    #[default]
    Normal,
    Transform,
    ModalDfc,
    Split,
    Adventure,
    Omen,
    Prepare,
    Room,
    Leveler,
    Meld,
    Vengeance,
}

/// Migration fidelity tier (1 = full declarative metadata/keywords/basics,
/// 2 = common spells/ETBs/activated/triggered effects,
/// 3 = metadata + raw Java/rules snippet flagged for custom Rhai script).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum MigrationTier {
    #[default]
    Tier1 = 1,
    Tier2 = 2,
    Tier3 = 3,
}

impl MigrationTier {
    pub fn as_u8(self) -> u8 {
        match self {
            Self::Tier1 => 1,
            Self::Tier2 => 2,
            Self::Tier3 => 3,
        }
    }

    pub fn from_u8(v: u8) -> Option<Self> {
        match v {
            1 => Some(Self::Tier1),
            2 => Some(Self::Tier2),
            3 => Some(Self::Tier3),
            _ => None,
        }
    }
}

impl Serialize for MigrationTier {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_u8(self.as_u8())
    }
}

impl<'de> Deserialize<'de> for MigrationTier {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum TierRepr {
            Num(u8),
            Str(String),
        }
        match TierRepr::deserialize(deserializer)? {
            TierRepr::Num(n) => MigrationTier::from_u8(n)
                .ok_or_else(|| serde::de::Error::custom(format!("invalid migration tier: {n}"))),
            TierRepr::Str(s) => match s.to_ascii_lowercase().as_str() {
                "1" | "tier1" | "tier_1" => Ok(MigrationTier::Tier1),
                "2" | "tier2" | "tier_2" => Ok(MigrationTier::Tier2),
                "3" | "tier3" | "tier_3" => Ok(MigrationTier::Tier3),
                _ => Err(serde::de::Error::custom(format!(
                    "invalid migration tier: {s}"
                ))),
            },
        }
    }
}

/// Duration for continuous effects.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DurationSpec {
    #[default]
    OneShot,
    EndOfTurn,
    WhileOnBattlefield,
    UntilYourNextTurn,
    EndOfCombat,
    UntilSourceLeaves,
    EndOfGame,
    Custom(String),
}

/// Value expression for numeric effect magnitudes (fixed integer, X, or dynamic).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ValueExpr {
    Fixed(i32),
    Symbolic(String), // e.g. "X", "controller_creatures", etc.
}

impl Default for ValueExpr {
    fn default() -> Self {
        ValueExpr::Fixed(1)
    }
}

/// Target specification for spells and abilities.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetSpec {
    #[default]
    None,
    SelfSource,
    Controller,
    Opponent,
    EachOpponent,
    EachPlayer,
    AnyTarget,
    Creature,
    Player,
    Permanent,
    NonlandPermanent,
    Spell,
    Artifact,
    Enchantment,
    ArtifactOrEnchantment,
    Land,
    Planeswalker,
    CreatureOrPlaneswalker,
    PlayerOrPlaneswalker,
    ControlledCreature,
    OpponentsCreature,
    CardInYourGraveyard,
    CardInGraveyard,
    CardInHand,
    CardInLibrary,
    AttachedPermanent,
    Custom(String),
}

/// Activation cost components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CostSpec {
    Tap,
    Untap,
    Mana { cost: String },
    SacrificeSelf,
    Sacrifice { filter: String },
    PayLife { amount: u32 },
    Discard { count: u32 },
    RemoveCounter { counter: String, count: u32 },
    ExileSelf,
    Loyalty { delta: i32 },
    Custom { description: String },
}

/// Declarative effect specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectSpec {
    Damage {
        amount: ValueExpr,
        #[serde(default)]
        target: TargetSpec,
    },
    Destroy {
        #[serde(default)]
        target: TargetSpec,
        #[serde(default)]
        no_regenerate: bool,
    },
    DestroyAll {
        filter: String,
    },
    Exile {
        #[serde(default)]
        target: TargetSpec,
    },
    CounterSpell {
        #[serde(default)]
        target: TargetSpec,
    },
    DrawCards {
        #[serde(default)]
        count: ValueExpr,
        #[serde(default)]
        target: TargetSpec,
    },
    DiscardCards {
        #[serde(default)]
        count: ValueExpr,
        #[serde(default)]
        target: TargetSpec,
    },
    GainLife {
        #[serde(default)]
        amount: ValueExpr,
        #[serde(default)]
        target: TargetSpec,
    },
    LoseLife {
        #[serde(default)]
        amount: ValueExpr,
        #[serde(default)]
        target: TargetSpec,
    },
    Boost {
        power: i32,
        toughness: i32,
        #[serde(default)]
        duration: DurationSpec,
        #[serde(default)]
        target: TargetSpec,
    },
    GrantKeyword {
        keyword: String,
        #[serde(default)]
        duration: DurationSpec,
        #[serde(default)]
        target: TargetSpec,
    },
    AddMana {
        mana: String,
    },
    CreateToken {
        name: String,
        power: i32,
        toughness: i32,
        #[serde(default)]
        colors: Vec<Color>,
        #[serde(default)]
        card_types: Vec<CardType>,
        #[serde(default)]
        subtypes: Vec<String>,
        #[serde(default)]
        keywords: Vec<String>,
        #[serde(default = "default_one")]
        count: u32,
    },
    AddCounters {
        counter: String,
        #[serde(default = "default_one")]
        count: u32,
        #[serde(default)]
        target: TargetSpec,
    },
    ReturnToHand {
        #[serde(default)]
        target: TargetSpec,
    },
    ReturnFromGraveyard {
        #[serde(default)]
        target: TargetSpec,
        destination: String,
    },
    Tap {
        #[serde(default)]
        target: TargetSpec,
    },
    Untap {
        #[serde(default)]
        target: TargetSpec,
    },
    Scry {
        #[serde(default = "default_one")]
        count: u32,
    },
    Mill {
        #[serde(default = "default_one")]
        count: u32,
        #[serde(default)]
        target: TargetSpec,
    },
    SearchLibrary {
        filter: String,
        destination: String,
        #[serde(default)]
        tapped: bool,
    },
    Attach {
        #[serde(default)]
        target: TargetSpec,
    },
    CantAttackOrBlock {
        #[serde(default)]
        target: TargetSpec,
    },
    PreventCombatDamage {
        #[serde(default)]
        duration: DurationSpec,
    },
    GainControl {
        #[serde(default)]
        target: TargetSpec,
        #[serde(default)]
        duration: DurationSpec,
    },
    Script {
        hook: String,
    },
    RawJava {
        summary: String,
    },
}

fn default_one() -> u32 {
    1
}

/// Trigger conditions for triggered abilities.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerCondition {
    EntersBattlefield,
    LeavesBattlefield,
    Dies,
    Attacks,
    Blocks,
    DealsCombatDamageToPlayer,
    BeginningOfUpkeep,
    BeginningOfEndStep,
    BeginningOfCombat,
    SpellCast,
    Landfall,
    BecomesTarget,
    LifeGain,
    Custom(String),
}

/// Modal spell option.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ModeSpec {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub targets: Vec<TargetSpec>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub effects: Vec<EffectSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

/// Declarative ability specification.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum AbilitySpec {
    Spell {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        effects: Vec<EffectSpec>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        modes: Vec<ModeSpec>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        min_modes: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        max_modes: Option<u32>,
    },
    Mana {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        costs: Vec<CostSpec>,
        produces: String,
    },
    Activated {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        costs: Vec<CostSpec>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        effects: Vec<EffectSpec>,
        #[serde(default)]
        sorcery_only: bool,
    },
    Triggered {
        trigger: TriggerCondition,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        effects: Vec<EffectSpec>,
        #[serde(default)]
        optional: bool,
    },
    Static {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        effects: Vec<EffectSpec>,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        description: String,
    },
    Loyalty {
        cost: i32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        targets: Vec<TargetSpec>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        effects: Vec<EffectSpec>,
    },
    Replacement {
        description: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        script_hook: Option<String>,
    },
}

/// Optional Rhai script hooks for custom card logic.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct ScriptHooks {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_cast: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_resolve: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_etb: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_activate: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_trigger: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub custom: BTreeMap<String, String>,
}

impl ScriptHooks {
    pub fn is_empty(&self) -> bool {
        self.on_cast.is_none()
            && self.on_resolve.is_none()
            && self.on_etb.is_none()
            && self.on_activate.is_none()
            && self.on_trigger.is_none()
            && self.custom.is_empty()
    }

    pub fn iter_scripts(&self) -> Vec<(&str, &str)> {
        let mut out = Vec::new();
        if let Some(s) = &self.on_cast {
            out.push(("on_cast", s.as_str()));
        }
        if let Some(s) = &self.on_resolve {
            out.push(("on_resolve", s.as_str()));
        }
        if let Some(s) = &self.on_etb {
            out.push(("on_etb", s.as_str()));
        }
        if let Some(s) = &self.on_activate {
            out.push(("on_activate", s.as_str()));
        }
        if let Some(s) = &self.on_trigger {
            out.push(("on_trigger", s.as_str()));
        }
        for (k, v) in &self.custom {
            out.push((k.as_str(), v.as_str()));
        }
        out
    }
}

/// Secondary face for DFC, Split, Adventure, Room, Omen, or Prepare cards.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct CardFace {
    pub name: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub mana_cost: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub colors: Vec<Color>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supertypes: Vec<SuperType>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_types: Vec<CardType>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtypes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toughness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loyalty: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<AbilitySpec>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub rules_text: String,
}

/// Printing metadata linking a card definition to an expansion set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrintingInfo {
    pub set_code: String,
    pub collector_number: String,
    #[serde(default)]
    pub rarity: Rarity,
}

/// Complete data-driven card definition in TOML or JSON.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardDefinition {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub set_code: String,
    #[serde(default)]
    pub collector_number: String,
    #[serde(default)]
    pub rarity: Rarity,
    #[serde(default)]
    pub mana_cost: String,
    #[serde(default)]
    pub cmc: u32,
    #[serde(default)]
    pub colors: Vec<Color>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub color_identity: Vec<Color>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub supertypes: Vec<SuperType>,
    #[serde(default)]
    pub card_types: Vec<CardType>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub subtypes: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub power: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub toughness: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loyalty: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub defense: Option<String>,
    #[serde(default)]
    pub layout: CardLayout,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub keywords: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<AbilitySpec>,
    #[serde(default)]
    pub rules_text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub secondary_face: Option<Box<CardFace>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scripts: Option<ScriptHooks>,
    #[serde(default)]
    pub tier: MigrationTier,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub java_snippet: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub printings: Vec<PrintingInfo>,
}

impl CardDefinition {
    /// Parse integer power if fixed (returns `None` for `*`, `1+*`, or non-creatures).
    pub fn power_i32(&self) -> Option<i32> {
        self.power.as_deref().and_then(|s| s.trim().parse().ok())
    }

    /// Parse integer toughness if fixed.
    pub fn toughness_i32(&self) -> Option<i32> {
        self.toughness.as_deref().and_then(|s| s.trim().parse().ok())
    }

    /// Parse integer starting loyalty if fixed.
    pub fn loyalty_i32(&self) -> Option<i32> {
        self.loyalty.as_deref().and_then(|s| s.trim().parse().ok())
    }

    pub fn is_creature(&self) -> bool {
        self.card_types.contains(&CardType::Creature)
    }

    pub fn is_land(&self) -> bool {
        self.card_types.contains(&CardType::Land)
    }

    pub fn is_basic_land(&self) -> bool {
        self.is_land() && self.supertypes.contains(&SuperType::Basic)
    }

    pub fn is_instant_or_sorcery(&self) -> bool {
        self.card_types.contains(&CardType::Instant)
            || self.card_types.contains(&CardType::Sorcery)
    }

    pub fn is_planeswalker(&self) -> bool {
        self.card_types.contains(&CardType::Planeswalker)
    }

    pub fn has_keyword(&self, kw: &str) -> bool {
        self.keywords.iter().any(|k| k.eq_ignore_ascii_case(kw))
    }

    pub fn type_line(&self) -> String {
        let mut left = Vec::new();
        for st in &self.supertypes {
            left.push(st.as_str());
        }
        for ct in &self.card_types {
            left.push(ct.as_str());
        }
        let mut line = left.join(" ");
        if !self.subtypes.is_empty() {
            line.push_str(" — ");
            line.push_str(&self.subtypes.join(" "));
        }
        line
    }
}

/// Multi-card bundle file format (for both `.toml` and `.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CardBundle {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_name: Option<String>,
    #[serde(default)]
    pub curated: bool,
    pub cards: Vec<CardDefinition>,
}

/// Expansion set metadata extracted from `Mage.Sets/src/mage/sets/*.java`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SetMetadata {
    pub code: String,
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub release_date: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub set_type: Option<String>,
    pub card_count: usize,
}

/// Automated migration coverage report (`data/sets/migration_report.json`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MigrationReport {
    pub total_java_files_scanned: usize,
    pub total_cards_migrated: usize,
    pub basic_lands_migrated: usize,
    pub total_sets_indexed: usize,
    pub total_printings_indexed: usize,
    pub parse_failures: usize,
    pub tier1_count: usize,
    pub tier2_count: usize,
    pub tier3_count: usize,
    pub tier1_pct: f64,
    pub tier2_pct: f64,
    pub tier3_pct: f64,
    pub layout_counts: BTreeMap<String, usize>,
    pub top_keywords: Vec<(String, usize)>,
    pub top_effects: Vec<(String, usize)>,
    pub duration_ms: u64,
    pub sample_failures: Vec<String>,
}
