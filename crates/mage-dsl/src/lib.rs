//! Data-driven card DSL, bulk loader, catalog search, Rhai scripting runtime,
//! and `Mage.Verify`-style card pool validator.

pub mod bridge;
pub mod catalog;
pub mod mana;
pub mod schema;
pub mod scripting;
pub mod verify;

pub use bridge::{
    register_card_in_game, register_deck_cards_in_game, register_pool_in_game, to_core_card_def,
};
pub use catalog::{normalize_name, CardPool, CardSearchQuery, CardSearchResult, DslError};
pub use mana::{
    compute_cmc, derive_colors_from_mana_cost, normalize_colors, parse_mana_cost, ManaParseError,
    ManaSymbol,
};
pub use schema::{
    AbilitySpec, CardBundle, CardDefinition, CardFace, CardLayout, CardType, Color, CostSpec,
    DurationSpec, EffectSpec, MigrationReport, MigrationTier, ModeSpec, PrintingInfo, Rarity,
    ScriptHooks, SetMetadata, SuperType, TargetSpec, TriggerCondition, ValueExpr,
};
pub use scripting::{ScriptAction, ScriptContext, ScriptEngine, ScriptError};
pub use verify::{verify_card_pool, IssueSeverity, VerificationReport, VerifyIssue};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toml_and_json_roundtrip_and_verify() {
        let toml_src = r#"
curated = true
set_code = "CORE"
set_name = "Vertical Slice"

[[cards]]
id = "lightning_bolt"
name = "Lightning Bolt"
set_code = "CORE"
collector_number = "1"
rarity = "common"
mana_cost = "{R}"
cmc = 1
colors = ["R"]
card_types = ["Instant"]
rules_text = "Lightning Bolt deals 3 damage to any target."
tier = 2

[[cards.abilities]]
kind = "spell"
targets = ["any_target"]

[[cards.abilities.effects]]
kind = "damage"
amount = 3
target = "any_target"

[[cards]]
id = "serra_angel"
name = "Serra Angel"
set_code = "CORE"
collector_number = "2"
rarity = "uncommon"
mana_cost = "{3}{W}{W}"
cmc = 5
colors = ["W"]
card_types = ["Creature"]
subtypes = ["Angel"]
power = "4"
toughness = "4"
keywords = ["Flying", "Vigilance"]
rules_text = "Flying, vigilance"
tier = 1
"#;

        let cards = CardPool::parse_toml_str(toml_src).expect("valid toml");
        assert_eq!(cards.len(), 2);

        let json = serde_json::to_string(&cards).expect("serialize json");
        let roundtripped = CardPool::parse_json_str(&json).expect("deserialize json");
        assert_eq!(cards, roundtripped);

        let pool = CardPool::from_cards(roundtripped);
        assert_eq!(pool.len(), 2);
        assert!(pool.get_by_name("lightning bolt").is_some());

        let search = pool.search(&CardSearchQuery {
            colors: vec![Color::W],
            card_type: Some(CardType::Creature),
            ..Default::default()
        });
        assert_eq!(search.total, 1);
        assert_eq!(search.cards[0].name, "Serra Angel");

        let report = verify_card_pool(&pool);
        assert!(report.is_ok(), "unexpected errors: {:?}", report.errors);
        assert_eq!(report.tier_counts, [1, 1, 0]);
    }

    #[test]
    fn verify_catches_bad_mana_cost_and_broken_script() {
        let bad = CardDefinition {
            id: "broken".into(),
            name: "Broken Card".into(),
            set_code: "TST".into(),
            collector_number: "1".into(),
            rarity: Rarity::Common,
            mana_cost: "{Q}{R".into(),
            cmc: 99,
            colors: vec![],
            color_identity: vec![],
            supertypes: vec![],
            card_types: vec![CardType::Instant],
            subtypes: vec![],
            power: None,
            toughness: None,
            loyalty: None,
            defense: None,
            layout: CardLayout::Normal,
            keywords: vec![],
            abilities: vec![],
            rules_text: String::new(),
            secondary_face: None,
            scripts: Some(ScriptHooks {
                on_resolve: Some("let broken = ;".into()),
                ..Default::default()
            }),
            tier: MigrationTier::Tier3,
            java_class: None,
            java_snippet: None,
            printings: vec![],
        };
        let pool = CardPool::from_cards(vec![bad]);
        let report = verify_card_pool(&pool);
        assert!(!report.is_ok());
        assert!(report.errors.iter().any(|e| e.check == "mana_cost_syntax"));
        assert!(report
            .errors
            .iter()
            .any(|e| e.check == "rhai_script_compile"));
    }
}
