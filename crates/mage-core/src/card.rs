use crate::ability::{
    ActivatedAbilityDef, Cost, EffectSpec, ReplacementEffectDef, StaticAbilityDef, Timing,
    TriggeredAbilityDef,
};
use crate::filter::TargetSpec;
use crate::types::{CardType, Color, Keyword, ManaColor, ManaCost, ManaPool, SubType, SuperType};
use serde::{Deserialize, Serialize};

/// Immutable card blueprint registered in [`GameState`](crate::GameState).
/// `mage-dsl` converts TOML/JSON card definitions into `CardDef`s.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CardDef {
    pub name: String,
    pub mana_cost: ManaCost,
    /// Optional explicit color override (for color indicators or Devoid). If `None`, derived from `mana_cost`.
    pub color_override: Option<Color>,
    pub card_types: CardType,
    pub supertypes: SuperType,
    pub subtypes: Vec<SubType>,
    pub power: Option<i32>,
    pub toughness: Option<i32>,
    pub loyalty: Option<i32>,
    pub keywords: Vec<Keyword>,
    pub rules_text: String,
    pub set_code: Option<String>,
    pub spell_targets: Vec<TargetSpec>,
    pub spell_effects: Vec<EffectSpec>,
    pub activated_abilities: Vec<ActivatedAbilityDef>,
    pub triggered_abilities: Vec<TriggeredAbilityDef>,
    pub static_abilities: Vec<StaticAbilityDef>,
    pub replacement_effects: Vec<ReplacementEffectDef>,
}

impl CardDef {
    pub fn colors(&self) -> Color {
        self.color_override.unwrap_or_else(|| self.mana_cost.colors())
    }

    pub fn is_land(&self) -> bool {
        self.card_types.contains(CardType::LAND)
    }

    pub fn is_creature(&self) -> bool {
        self.card_types.contains(CardType::CREATURE)
    }

    pub fn is_permanent(&self) -> bool {
        self.card_types.is_permanent_type()
    }

    /// Convenience constructor for a basic land with intrinsic tap-for-mana ability.
    pub fn basic_land(name: impl Into<String>, subtype: SubType, mana_color: ManaColor) -> Self {
        let name = name.into();
        let mana_str = mana_color.as_str();
        Self {
            name,
            mana_cost: ManaCost::zero(),
            color_override: Some(Color::COLORLESS),
            card_types: CardType::LAND,
            supertypes: SuperType::BASIC,
            subtypes: vec![subtype],
            power: None,
            toughness: None,
            loyalty: None,
            keywords: Vec::new(),
            rules_text: format!("{{T}}: Add {{{mana_str}}}."),
            set_code: None,
            spell_targets: Vec::new(),
            spell_effects: Vec::new(),
            activated_abilities: vec![ActivatedAbilityDef {
                cost: Cost::Tap,
                timing: Timing::ManaAbility,
                targets: Vec::new(),
                effects: vec![EffectSpec::AddMana {
                    mana: ManaPool::single(mana_color, 1),
                }],
                description: format!("{{T}}: Add {{{mana_str}}}."),
                is_mana_ability: true,
            }],
            triggered_abilities: Vec::new(),
            static_abilities: Vec::new(),
            replacement_effects: Vec::new(),
        }
    }

    /// Convenience constructor for a creature card.
    pub fn creature(
        name: impl Into<String>,
        mana_cost: &str,
        power: i32,
        toughness: i32,
        subtypes: Vec<SubType>,
        keywords: Vec<Keyword>,
    ) -> Self {
        Self {
            name: name.into(),
            mana_cost: ManaCost::parse(mana_cost).unwrap_or_default(),
            color_override: None,
            card_types: CardType::CREATURE,
            supertypes: SuperType::empty(),
            subtypes,
            power: Some(power),
            toughness: Some(toughness),
            loyalty: None,
            keywords,
            rules_text: String::new(),
            set_code: None,
            spell_targets: Vec::new(),
            spell_effects: Vec::new(),
            activated_abilities: Vec::new(),
            triggered_abilities: Vec::new(),
            static_abilities: Vec::new(),
            replacement_effects: Vec::new(),
        }
    }

    /// Convenience constructor for an instant spell.
    pub fn instant(
        name: impl Into<String>,
        mana_cost: &str,
        rules_text: impl Into<String>,
        targets: Vec<TargetSpec>,
        effects: Vec<EffectSpec>,
    ) -> Self {
        Self {
            name: name.into(),
            mana_cost: ManaCost::parse(mana_cost).unwrap_or_default(),
            color_override: None,
            card_types: CardType::INSTANT,
            supertypes: SuperType::empty(),
            subtypes: Vec::new(),
            power: None,
            toughness: None,
            loyalty: None,
            keywords: Vec::new(),
            rules_text: rules_text.into(),
            set_code: None,
            spell_targets: targets,
            spell_effects: effects,
            activated_abilities: Vec::new(),
            triggered_abilities: Vec::new(),
            static_abilities: Vec::new(),
            replacement_effects: Vec::new(),
        }
    }

    /// Convenience constructor for a sorcery spell.
    pub fn sorcery(
        name: impl Into<String>,
        mana_cost: &str,
        rules_text: impl Into<String>,
        targets: Vec<TargetSpec>,
        effects: Vec<EffectSpec>,
    ) -> Self {
        Self {
            name: name.into(),
            mana_cost: ManaCost::parse(mana_cost).unwrap_or_default(),
            color_override: None,
            card_types: CardType::SORCERY,
            supertypes: SuperType::empty(),
            subtypes: Vec::new(),
            power: None,
            toughness: None,
            loyalty: None,
            keywords: Vec::new(),
            rules_text: rules_text.into(),
            set_code: None,
            spell_targets: targets,
            spell_effects: effects,
            activated_abilities: Vec::new(),
            triggered_abilities: Vec::new(),
            static_abilities: Vec::new(),
            replacement_effects: Vec::new(),
        }
    }
}
