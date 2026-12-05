use crate::ability::{
    ActivatedAbilityDef, EffectSpec, ReplacementEffectDef, StaticAbilityDef, TriggeredAbilityDef,
};
use crate::card::CardDef;
use crate::continuous::Characteristics;
use crate::filter::TargetSpec;
use crate::ids::{CardDefId, ObjectId, ObjectRef, PlayerId};
use crate::types::{CardType, Color, CounterType, Keyword, ManaCost, SubType, SuperType, Zone};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// A concrete game object (card, permanent, token, or transient stack ability) stored in `GameState.objects`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GameObject {
    pub card_def_id: Option<CardDefId>,
    pub name: String,
    pub mana_cost: ManaCost,
    pub base_colors: Color,
    pub base_card_types: CardType,
    pub base_supertypes: SuperType,
    pub base_subtypes: Vec<SubType>,
    pub base_power: Option<i32>,
    pub base_toughness: Option<i32>,
    pub base_loyalty: Option<i32>,
    pub base_keywords: Vec<Keyword>,
    pub rules_text: String,
    pub set_code: Option<String>,
    pub spell_targets: Vec<TargetSpec>,
    pub spell_effects: Vec<EffectSpec>,
    pub base_activated_abilities: Vec<ActivatedAbilityDef>,
    pub base_triggered_abilities: Vec<TriggeredAbilityDef>,
    pub base_static_abilities: Vec<StaticAbilityDef>,
    pub base_replacement_effects: Vec<ReplacementEffectDef>,
    pub is_token: bool,
    pub is_commander: bool,

    // Instance / zone state
    pub owner_id: PlayerId,
    pub base_controller_id: PlayerId,
    pub zone: Zone,
    /// Zone change counter (Rule 400.7): incremented each time the object moves zones.
    pub zcc: u32,
    pub timestamp: u64,
    pub tapped: bool,
    pub summoning_sick: bool,
    pub damage_marked: u32,
    pub deathtouch_damaged: bool,
    pub counters: BTreeMap<CounterType, u32>,
    pub attached_to: Option<ObjectId>,
    pub attachments: Vec<ObjectId>,
    pub regeneration_shields: u32,
    pub entered_turn: u32,

    /// Computed effective characteristics after applying all Rule 613 layers.
    pub effective: Characteristics,
}

impl GameObject {
    pub fn from_card_def(
        card_def_id: CardDefId,
        def: &CardDef,
        owner_id: PlayerId,
        zone: Zone,
        timestamp: u64,
    ) -> Self {
        let base_colors = def.colors();
        let effective = Characteristics {
            name: def.name.clone(),
            controller_id: owner_id,
            colors: base_colors,
            card_types: def.card_types,
            supertypes: def.supertypes,
            subtypes: def.subtypes.clone(),
            keywords: def.keywords.clone(),
            power: def.power,
            toughness: def.toughness,
            activated_abilities: def.activated_abilities.clone(),
            triggered_abilities: def.triggered_abilities.clone(),
            abilities_removed: false,
        };
        Self {
            card_def_id: Some(card_def_id),
            name: def.name.clone(),
            mana_cost: def.mana_cost.clone(),
            base_colors,
            base_card_types: def.card_types,
            base_supertypes: def.supertypes,
            base_subtypes: def.subtypes.clone(),
            base_power: def.power,
            base_toughness: def.toughness,
            base_loyalty: def.loyalty,
            base_keywords: def.keywords.clone(),
            rules_text: def.rules_text.clone(),
            set_code: def.set_code.clone(),
            spell_targets: def.spell_targets.clone(),
            spell_effects: def.spell_effects.clone(),
            base_activated_abilities: def.activated_abilities.clone(),
            base_triggered_abilities: def.triggered_abilities.clone(),
            base_static_abilities: def.static_abilities.clone(),
            base_replacement_effects: def.replacement_effects.clone(),
            is_token: false,
            is_commander: false,
            owner_id,
            base_controller_id: owner_id,
            zone,
            zcc: 1,
            timestamp,
            tapped: false,
            summoning_sick: false,
            damage_marked: 0,
            deathtouch_damaged: false,
            counters: BTreeMap::new(),
            attached_to: None,
            attachments: Vec::new(),
            regeneration_shields: 0,
            entered_turn: 0,
            effective,
        }
    }

    pub fn new_stack_ability(
        name: String,
        rules_text: String,
        controller_id: PlayerId,
        timestamp: u64,
    ) -> Self {
        let effective = Characteristics {
            name: name.clone(),
            controller_id,
            colors: Color::COLORLESS,
            card_types: CardType::empty(),
            supertypes: SuperType::empty(),
            subtypes: Vec::new(),
            keywords: Vec::new(),
            power: None,
            toughness: None,
            activated_abilities: Vec::new(),
            triggered_abilities: Vec::new(),
            abilities_removed: false,
        };
        Self {
            card_def_id: None,
            name,
            mana_cost: ManaCost::zero(),
            base_colors: Color::COLORLESS,
            base_card_types: CardType::empty(),
            base_supertypes: SuperType::empty(),
            base_subtypes: Vec::new(),
            base_power: None,
            base_toughness: None,
            base_loyalty: None,
            base_keywords: Vec::new(),
            rules_text,
            set_code: None,
            spell_targets: Vec::new(),
            spell_effects: Vec::new(),
            base_activated_abilities: Vec::new(),
            base_triggered_abilities: Vec::new(),
            base_static_abilities: Vec::new(),
            base_replacement_effects: Vec::new(),
            is_token: true,
            is_commander: false,
            owner_id: controller_id,
            base_controller_id: controller_id,
            zone: Zone::Stack,
            zcc: 1,
            timestamp,
            tapped: false,
            summoning_sick: false,
            damage_marked: 0,
            deathtouch_damaged: false,
            counters: BTreeMap::new(),
            attached_to: None,
            attachments: Vec::new(),
            regeneration_shields: 0,
            entered_turn: 0,
            effective,
        }
    }

    pub fn reset_effective(&mut self) {
        self.effective.name = self.name.clone();
        self.effective.controller_id = self.base_controller_id;
        self.effective.colors = self.base_colors;
        self.effective.card_types = self.base_card_types;
        self.effective.supertypes = self.base_supertypes;
        self.effective.subtypes = self.base_subtypes.clone();
        self.effective.keywords = self.base_keywords.clone();
        self.effective.power = self.base_power;
        self.effective.toughness = self.base_toughness;
        self.effective.activated_abilities = self.base_activated_abilities.clone();
        self.effective.triggered_abilities = self.base_triggered_abilities.clone();
        self.effective.abilities_removed = false;
    }

    pub fn object_ref(&self, id: ObjectId) -> ObjectRef {
        ObjectRef::new(id, self.zcc)
    }

    pub fn has_keyword(&self, kw: &Keyword) -> bool {
        self.effective.keywords.contains(kw)
    }

    pub fn is_creature(&self) -> bool {
        self.effective.card_types.contains(CardType::CREATURE)
    }

    pub fn is_land(&self) -> bool {
        self.effective.card_types.contains(CardType::LAND)
    }

    pub fn is_planeswalker(&self) -> bool {
        self.effective.card_types.contains(CardType::PLANESWALKER)
    }

    pub fn is_instant_speed(&self) -> bool {
        self.effective.card_types.contains(CardType::INSTANT)
            || self.effective.keywords.contains(&Keyword::Flash)
    }

    pub fn loyalty_counters(&self) -> Option<i32> {
        if self.is_planeswalker() {
            Some(
                self.counters
                    .get(&CounterType::Loyalty)
                    .copied()
                    .unwrap_or(0) as i32,
            )
        } else {
            None
        }
    }

    pub fn add_counters(&mut self, counter: CounterType, count: u32) {
        if count == 0 {
            return;
        }
        *self.counters.entry(counter).or_insert(0) += count;
    }

    pub fn remove_counters(&mut self, counter: &CounterType, count: u32) -> u32 {
        let Some(cur) = self.counters.get_mut(counter) else {
            return 0;
        };
        let removed = (*cur).min(count);
        *cur -= removed;
        if *cur == 0 {
            self.counters.remove(counter);
        }
        removed
    }

    pub fn counter_count(&self, counter: &CounterType) -> u32 {
        self.counters.get(counter).copied().unwrap_or(0)
    }
}
