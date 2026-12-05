use crate::continuous::{ContinuousEffectKind, ContinuousTarget};
use crate::filter::{ControllerFilter, ObjectFilter, TargetSpec};
use crate::types::{CardType, Color, CounterType, Duration, Keyword, ManaCost, ManaPool, SubType};
use serde::{Deserialize, Serialize};

/// Cost to activate an ability or cast a spell with additional costs.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Cost {
    None,
    Mana(ManaCost),
    Tap,
    SacrificeSelf,
    Sacrifice(ObjectFilter),
    Discard(usize),
    PayLife(i32),
    RemoveCounters(CounterType, u32),
    LoyaltyDelta(i32),
    Composite(Vec<Cost>),
}

/// Activation timing restriction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Timing {
    #[default]
    Instant,
    Sorcery,
    ManaAbility,
}

/// Dynamic numeric value specification for effects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ValueSpec {
    Fixed(i32),
    X,
    SourcePower,
    CountMatching(ObjectFilter),
}

/// Target reference within an [`EffectSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectTarget {
    FirstTarget,
    TargetIndex(usize),
    Source,
    Controller,
    EachOpponent,
    EachPlayer,
    AllMatching(ObjectFilter),
}

/// Player selector within an [`EffectSpec`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlayerTarget {
    Controller,
    TargetPlayer(usize),
    EachOpponent,
    EachPlayer,
    ActivePlayer,
}

/// Blueprint for creating a token permanent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TokenSpec {
    pub name: String,
    pub colors: Color,
    pub card_types: CardType,
    pub subtypes: Vec<SubType>,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub keywords: Vec<Keyword>,
}

/// Declarative effect executed when a spell or ability resolves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EffectSpec {
    DealDamage {
        amount: ValueSpec,
        target: EffectTarget,
    },
    GainLife {
        amount: ValueSpec,
        player: PlayerTarget,
    },
    LoseLife {
        amount: ValueSpec,
        player: PlayerTarget,
    },
    DrawCards {
        count: ValueSpec,
        player: PlayerTarget,
    },
    DiscardCards {
        count: u32,
        player: PlayerTarget,
    },
    Destroy {
        target: EffectTarget,
        can_regenerate: bool,
    },
    Exile {
        target: EffectTarget,
    },
    ReturnToHand {
        target: EffectTarget,
    },
    ReturnToBattlefield {
        target: EffectTarget,
        tapped: bool,
    },
    CounterSpell {
        target: EffectTarget,
    },
    Pump {
        target: EffectTarget,
        power: i32,
        toughness: i32,
        duration: Duration,
    },
    GrantKeyword {
        target: EffectTarget,
        keyword: Keyword,
        duration: Duration,
    },
    AddMana {
        mana: ManaPool,
    },
    AddCounters {
        target: EffectTarget,
        counter: CounterType,
        count: u32,
    },
    RemoveCounters {
        target: EffectTarget,
        counter: CounterType,
        count: u32,
    },
    CreateToken {
        token: TokenSpec,
        count: u32,
        tapped_and_attacking: bool,
    },
    Tap {
        target: EffectTarget,
    },
    Untap {
        target: EffectTarget,
    },
    Mill {
        count: u32,
        player: PlayerTarget,
    },
    Scry {
        count: u32,
    },
    DestroyAll {
        filter: ObjectFilter,
        can_regenerate: bool,
    },
    DamageAll {
        filter: ObjectFilter,
        amount: ValueSpec,
        include_players: bool,
    },
    PumpAll {
        filter: ObjectFilter,
        power: i32,
        toughness: i32,
        duration: Duration,
    },
    ApplyContinuous {
        kind: ContinuousEffectKind,
        target: ContinuousTarget,
        duration: Duration,
    },
    SearchLibraryToHand {
        filter: ObjectFilter,
    },
    SearchLibraryToBattlefield {
        filter: ObjectFilter,
        tapped: bool,
    },
    /// Extension hook for embedded scripting (e.g. Rhai in `mage-dsl`).
    CustomScript {
        hook: String,
        args: Vec<String>,
    },
}

/// Declarative activated ability attached to a card or permanent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivatedAbilityDef {
    pub cost: Cost,
    pub timing: Timing,
    pub targets: Vec<TargetSpec>,
    pub effects: Vec<EffectSpec>,
    pub description: String,
    pub is_mana_ability: bool,
}

/// Event pattern that fires a [`TriggeredAbilityDef`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TriggerCondition {
    EntersBattlefield {
        filter: ObjectFilter,
        self_only: bool,
    },
    Dies {
        filter: ObjectFilter,
        self_only: bool,
    },
    LeavesBattlefield {
        filter: ObjectFilter,
        self_only: bool,
    },
    Attacks {
        self_only: bool,
    },
    DealsCombatDamageToPlayer {
        self_only: bool,
    },
    CastSpell {
        filter: ObjectFilter,
        controller: ControllerFilter,
    },
    BeginningOfUpkeep {
        controller: ControllerFilter,
    },
    BeginningOfEndStep {
        controller: ControllerFilter,
    },
    Landfall,
    GainLife {
        controller: ControllerFilter,
    },
    DrawCard {
        controller: ControllerFilter,
    },
}

/// Declarative triggered ability on a card or permanent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TriggeredAbilityDef {
    pub condition: TriggerCondition,
    pub targets: Vec<TargetSpec>,
    pub effects: Vec<EffectSpec>,
    pub description: String,
    pub optional: bool,
}

/// Declarative static ability producing a continuous effect while on the battlefield.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StaticAbilityDef {
    pub kind: ContinuousEffectKind,
    pub target: ContinuousTarget,
    pub description: String,
    pub dependency_group: Option<String>,
    pub depends_on: Option<String>,
}

/// Replacement effect behavior kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReplacementEffectKind {
    /// Permanent enters the battlefield tapped.
    EntersTapped,
    /// Permanent enters the battlefield with counters.
    EntersWithCounters { counter: CounterType, count: u32 },
    /// Multiply incoming damage (e.g. Furnace of Rath = 2x).
    MultiplyDamage {
        factor: u32,
        target_filter: Option<ObjectFilter>,
    },
    /// Prevent up to `amount` damage (0 = prevent all).
    PreventDamage {
        amount: u32,
        target_filter: Option<ObjectFilter>,
    },
    /// If a card would be put into a graveyard, exile it instead.
    ExileInsteadOfGraveyard { filter: ObjectFilter },
    /// Add bonus life whenever a player gains life.
    BonusLifeGain { bonus: i32, controller: ControllerFilter },
}

/// Blueprint for a replacement effect attached to a card definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplacementEffectDef {
    pub kind: ReplacementEffectKind,
    pub description: String,
}
