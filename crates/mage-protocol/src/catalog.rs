//! Conversions between `mage-dsl` card definitions and `mage-protocol` catalog DTOs.

use crate::types::{CardCatalogEntry, ManaColor};

impl From<mage_dsl::Color> for ManaColor {
    fn from(c: mage_dsl::Color) -> Self {
        match c {
            mage_dsl::Color::W => ManaColor::W,
            mage_dsl::Color::U => ManaColor::U,
            mage_dsl::Color::B => ManaColor::B,
            mage_dsl::Color::R => ManaColor::R,
            mage_dsl::Color::G => ManaColor::G,
        }
    }
}

impl CardCatalogEntry {
    /// Builds a protocol `CardCatalogEntry` from a `mage_dsl::CardDefinition`.
    pub fn from_card_def(def: &mage_dsl::CardDefinition) -> Self {
        Self {
            id: def.id.clone(),
            name: def.name.clone(),
            set_code: def.set_code.clone(),
            collector_number: def.collector_number.clone(),
            mana_cost: def.mana_cost.clone(),
            cmc: def.cmc,
            colors: def.colors.iter().copied().map(ManaColor::from).collect(),
            card_types: def
                .card_types
                .iter()
                .map(|t| t.as_str().to_string())
                .collect(),
            subtypes: def.subtypes.clone(),
            supertypes: def
                .supertypes
                .iter()
                .map(|s| s.as_str().to_string())
                .collect(),
            rules_text: def.rules_text.clone(),
            keywords: def.keywords.clone(),
            power: def.power.clone(),
            toughness: def.toughness.clone(),
            loyalty: def.loyalty.clone(),
            rarity: def.rarity.as_str().to_string(),
            tier: def.tier.as_u8(),
        }
    }
}
