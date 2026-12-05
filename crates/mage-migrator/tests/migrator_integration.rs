use mage_dsl::{CardLayout, CardType, Color, MigrationTier};
use mage_migrator::card_parser::parse_java_card;
use mage_migrator::sets_parser::SetsIndex;
use std::fs;
use std::path::PathBuf;

fn xmage_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn parses_diverse_real_xmage_java_archetypes() {
    let root = xmage_root();
    let sets = SetsIndex::default();

    let parse_rel = |rel: &str| {
        let p = root.join(rel);
        let src = fs::read_to_string(&p).unwrap_or_else(|e| panic!("read {}: {e}", p.display()));
        parse_java_card(&p, &src, &sets).unwrap_or_else(|e| panic!("parse {rel}: {e}"))
    };

    // Basic land
    let mountain = parse_rel("Mage/src/main/java/mage/cards/basiclands/Mountain.java");
    assert!(mountain.is_basic_land());
    assert_eq!(mountain.subtypes, vec!["Mountain"]);
    assert_eq!(mountain.tier, MigrationTier::Tier1);

    // Vanilla creature
    let bears = parse_rel("Mage.Sets/src/mage/cards/g/GrizzlyBears.java");
    assert_eq!(bears.mana_cost, "{1}{G}");
    assert_eq!(bears.power_i32(), Some(2));
    assert_eq!(bears.toughness_i32(), Some(2));
    assert_eq!(bears.tier, MigrationTier::Tier1);

    // French vanilla creature
    let serra = parse_rel("Mage.Sets/src/mage/cards/s/SerraAngel.java");
    assert!(serra.has_keyword("Flying"));
    assert!(serra.has_keyword("Vigilance"));
    assert_eq!(serra.tier, MigrationTier::Tier1);

    // Burn / Counter / Pump
    let bolt = parse_rel("Mage.Sets/src/mage/cards/l/LightningBolt.java");
    assert_eq!(bolt.tier, MigrationTier::Tier2);
    assert_eq!(bolt.colors, vec![Color::R]);

    let cs = parse_rel("Mage.Sets/src/mage/cards/c/Counterspell.java");
    assert_eq!(cs.mana_cost, "{U}{U}");
    assert_eq!(cs.tier, MigrationTier::Tier2);

    let gg = parse_rel("Mage.Sets/src/mage/cards/g/GiantGrowth.java");
    assert_eq!(gg.mana_cost, "{G}");
    assert_eq!(gg.tier, MigrationTier::Tier2);

    // Artifact mana rock & Enchantment aura
    let sol_ring = parse_rel("Mage.Sets/src/mage/cards/s/SolRing.java");
    assert_eq!(sol_ring.card_types, vec![CardType::Artifact]);
    assert_eq!(sol_ring.tier, MigrationTier::Tier1);

    let pacifism = parse_rel("Mage.Sets/src/mage/cards/p/Pacifism.java");
    assert_eq!(pacifism.card_types, vec![CardType::Enchantment]);
    assert!(pacifism.subtypes.contains(&"Aura".to_string()));

    // ETB triggered creature
    let visionary = parse_rel("Mage.Sets/src/mage/cards/e/ElvishVisionary.java");
    assert_eq!(visionary.tier, MigrationTier::Tier2);
    assert!(!visionary.abilities.is_empty());

    // Planeswalker, Split, DFC, Adventure, Modal, X-spell, Vehicle
    let jace = parse_rel("Mage.Sets/src/mage/cards/j/JaceTheMindSculptor.java");
    assert_eq!(jace.loyalty_i32(), Some(3));
    assert_eq!(jace.tier, MigrationTier::Tier3);
    assert!(jace.java_snippet.is_some());

    let fire_ice = parse_rel("Mage.Sets/src/mage/cards/f/FireIce.java");
    assert_eq!(fire_ice.layout, CardLayout::Split);

    let delver = parse_rel("Mage.Sets/src/mage/cards/d/DelverOfSecrets.java");
    assert_eq!(delver.layout, CardLayout::Transform);
    assert!(delver.secondary_face.is_some());

    let bonecrusher = parse_rel("Mage.Sets/src/mage/cards/b/BonecrusherGiant.java");
    assert_eq!(bonecrusher.layout, CardLayout::Adventure);

    let cryptic = parse_rel("Mage.Sets/src/mage/cards/c/CrypticCommand.java");
    assert_eq!(cryptic.cmc, 4);

    let hearse = parse_rel("Mage.Sets/src/mage/cards/u/UnlicensedHearse.java");
    assert_eq!(hearse.card_types, vec![CardType::Artifact]);
    assert!(hearse.subtypes.contains(&"Vehicle".to_string()));
}
