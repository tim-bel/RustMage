//! Format legality and deck validation replacing XMage's `Mage.Deck.*` plugins.

use mage_dsl::{CardDefinition, CardPool, CardType, Color, SuperType};
use mage_protocol::{DeckFormat, DeckList, DeckValidationError, DeckValidationResult};
use std::collections::{HashMap, HashSet};

/// Cards banned in Standard (from XMage `Standard.java`).
const STANDARD_BANNED: &[&str] = &[
    "Abuelo's Awakening",
    "Badgermole Cub",
    "Cori-Steel Cutter",
    "Gran-Gran",
    "Heartfire Hero",
    "Hopeless Nightmare",
    "Monstrous Rage",
    "Proft's Eidetic Memory",
    "Screaming Nemesis",
    "Stormchaser's Talent",
    "This Town Ain't Big Enough",
    "Up the Beanstalk",
    "Vivi Ornitier",
];

/// Cards banned in Modern (from XMage `Modern.java`).
const MODERN_BANNED: &[&str] = &[
    "Amped Raptor",
    "Ancient Den",
    "Arcum's Astrolabe",
    "Basking Broodscale",
    "Birthing Pod",
    "Blazing Shoal",
    "Bridge from Below",
    "Chrome Mox",
    "Cloudpost",
    "Dark Depths",
    "Deathrite Shaman",
    "Dig Through Time",
    "Dread Return",
    "Eye of Ugin",
    "Field of the Dead",
    "Fury",
    "Gitaxian Probe",
    "Glimpse of Nature",
    "Golgari Grave-Troll",
    "Great Furnace",
    "Grief",
    "Hogaak, Arisen Necropolis",
    "Hypergenesis",
    "Jegantha, the Wellspring",
    "Krark-Clan Ironworks",
    "Lotus Field",
    "Lurrus of the Dream-Den",
    "Malevolent Rumble",
    "Mental Misstep",
    "Mycosynth Lattice",
    "Mystic Sanctuary",
    "Nadu, Winged Wisdom",
    "Oko, Thief of Crowns",
    "Once Upon a Time",
    "Phlage, Titan of Fire's Fury",
    "Ponder",
    "Punishing Fire",
    "Rite of Flame",
    "Seat of the Synod",
    "Second Sunrise",
    "Seething Song",
    "Sensei's Divining Top",
    "Simian Spirit Guide",
    "Skullclamp",
    "Summer Bloom",
    "The One Ring",
    "Tibalt's Trickery",
    "Treasure Cruise",
    "Tree of Tales",
    "Underworld Breach",
    "Up the Beanstalk",
    "Uro, Titan of Nature's Wrath",
    "Vault of Whispers",
    "Yorion, Sky Nomad",
];

/// Cards banned in Commander (from XMage `Commander.java`).
const COMMANDER_BANNED: &[&str] = &[
    "Ancestral Recall",
    "Balance",
    "Black Lotus",
    "Channel",
    "Dockside Extortionist",
    "Emrakul, the Aeons Torn",
    "Erayo, Soratami Ascendant",
    "Fastbond",
    "Flash",
    "Golos, Tireless Pilgrim",
    "Griselbrand",
    "Hullbreacher",
    "Iona, Shield of Emeria",
    "Jeweled Lotus",
    "Jihad",
    "Karakas",
    "Leovold, Emissary of Trest",
    "Library of Alexandria",
    "Limited Resources",
    "Mana Crypt",
    "Mox Emerald",
    "Mox Jet",
    "Mox Pearl",
    "Mox Ruby",
    "Mox Sapphire",
    "Nadu, Winged Wisdom",
    "Paradox Engine",
    "Primeval Titan",
    "Prophet of Kruphix",
    "Recurring Nightmare",
    "Rofellos, Llanowar Emissary",
    "Sundering Titan",
    "Sylvan Primordial",
    "Time Vault",
    "Time Walk",
    "Tinker",
    "Tolarian Academy",
    "Trade Secrets",
    "Upheaval",
    "Yawgmoth's Bargain",
];

/// Basic land names exempt from copy limits even if not yet in a minimal test pool.
const BASIC_LAND_NAMES: &[&str] = &[
    "plains",
    "island",
    "swamp",
    "mountain",
    "forest",
    "wastes",
    "snow-covered plains",
    "snow-covered island",
    "snow-covered swamp",
    "snow-covered mountain",
    "snow-covered forest",
    "snow-covered wastes",
];

fn is_unlimited_copies(name: &str, def: Option<&CardDefinition>) -> bool {
    if let Some(d) = def {
        if d.is_basic_land() {
            return true;
        }
        let lower_rules = d.rules_text.to_ascii_lowercase();
        if lower_rules.contains("a deck can have any number of cards named") {
            return true;
        }
    }
    BASIC_LAND_NAMES.contains(&name.to_ascii_lowercase().as_str())
}

fn banned_list_for(format: DeckFormat) -> &'static [&'static str] {
    match format {
        DeckFormat::Standard => STANDARD_BANNED,
        DeckFormat::Modern => MODERN_BANNED,
        DeckFormat::Commander => COMMANDER_BANNED,
        DeckFormat::Limited | DeckFormat::Freeform => &[],
    }
}

/// Validates a `DeckList` against `format` rules using `pool` for card metadata.
pub fn validate_deck(format: DeckFormat, deck: &DeckList, pool: &CardPool) -> DeckValidationResult {
    let mut errors = Vec::new();
    let mainboard_count = deck.mainboard_count();
    let sideboard_count = deck.sideboard_count();

    // 1. Deck & sideboard size checks
    match format {
        DeckFormat::Standard | DeckFormat::Modern => {
            if mainboard_count < 60 {
                errors.push(DeckValidationError {
                    kind: "deck_size".to_string(),
                    card_name: None,
                    message: format!(
                        "{} decks must contain at least 60 cards in mainboard (found {mainboard_count}).",
                        format.info().name
                    ),
                });
            }
            if sideboard_count > 15 {
                errors.push(DeckValidationError {
                    kind: "sideboard_size".to_string(),
                    card_name: None,
                    message: format!(
                        "Sideboard may contain at most 15 cards (found {sideboard_count})."
                    ),
                });
            }
        }
        DeckFormat::Commander => {
            if mainboard_count != 100 {
                errors.push(DeckValidationError {
                    kind: "deck_size".to_string(),
                    card_name: None,
                    message: format!(
                        "Commander decks must contain exactly 100 cards including the commander (found {mainboard_count})."
                    ),
                });
            }
            if sideboard_count > 0 {
                errors.push(DeckValidationError {
                    kind: "sideboard_size".to_string(),
                    card_name: None,
                    message: format!(
                        "Commander decks cannot have a sideboard (found {sideboard_count})."
                    ),
                });
            }
        }
        DeckFormat::Limited => {
            if mainboard_count < 40 {
                errors.push(DeckValidationError {
                    kind: "deck_size".to_string(),
                    card_name: None,
                    message: format!(
                        "Limited decks must contain at least 40 cards (found {mainboard_count})."
                    ),
                });
            }
        }
        DeckFormat::Freeform => {
            if mainboard_count == 0 {
                errors.push(DeckValidationError {
                    kind: "deck_size".to_string(),
                    card_name: None,
                    message: "Deck must contain at least 1 card.".to_string(),
                });
            }
        }
    }

    // 2. Count combined copies across mainboard + sideboard
    let mut counts: HashMap<String, (String, u32)> = HashMap::new();
    for entry in deck.mainboard.iter().chain(deck.sideboard.iter()) {
        let key = mage_dsl::normalize_name(&entry.name);
        counts
            .entry(key)
            .and_modify(|(_, q)| *q = q.saturating_add(entry.quantity))
            .or_insert_with(|| (entry.name.clone(), entry.quantity));
    }

    // 3. Card existence, copy limits, and banned list
    let banned_set: HashSet<String> = banned_list_for(format)
        .iter()
        .map(|s| mage_dsl::normalize_name(s))
        .collect();

    let max_copies: Option<u32> = match format {
        DeckFormat::Standard | DeckFormat::Modern => Some(4),
        DeckFormat::Commander => Some(1),
        DeckFormat::Limited | DeckFormat::Freeform => None,
    };

    for (norm_name, (display_name, qty)) in &counts {
        let def = pool.get_by_name(display_name);
        if !pool.is_empty() && def.is_none() {
            errors.push(DeckValidationError {
                kind: "unknown_card".to_string(),
                card_name: Some(display_name.clone()),
                message: format!("Card '{display_name}' was not found in the card catalog."),
            });
        }

        if banned_set.contains(norm_name) {
            errors.push(DeckValidationError {
                kind: "banned".to_string(),
                card_name: Some(display_name.clone()),
                message: format!("'{display_name}' is banned in {}.", format.info().name),
            });
        }

        if let Some(limit) = max_copies {
            if *qty > limit && !is_unlimited_copies(display_name, def) {
                errors.push(DeckValidationError {
                    kind: "copy_limit".to_string(),
                    card_name: Some(display_name.clone()),
                    message: format!(
                        "Too many copies of '{display_name}': found {qty}, maximum allowed is {limit}."
                    ),
                });
            }
        }
    }

    // 4. Commander-specific checks: commander presence, legendary creature, color identity
    if format == DeckFormat::Commander {
        match &deck.commander {
            None => {
                errors.push(DeckValidationError {
                    kind: "missing_commander".to_string(),
                    card_name: None,
                    message: "Commander format requires a designated commander.".to_string(),
                });
            }
            Some(cmd_name) => {
                let cmd_norm = mage_dsl::normalize_name(cmd_name);
                if !counts.contains_key(&cmd_norm) {
                    errors.push(DeckValidationError {
                        kind: "commander_not_in_deck".to_string(),
                        card_name: Some(cmd_name.clone()),
                        message: format!(
                            "Commander '{cmd_name}' must be included in the 100-card decklist."
                        ),
                    });
                }
                if let Some(cmd_def) = pool.get_by_name(cmd_name) {
                    let is_legendary_creature = cmd_def.supertypes.contains(&SuperType::Legendary)
                        && cmd_def.card_types.contains(&CardType::Creature);
                    let can_be_commander = cmd_def
                        .rules_text
                        .to_ascii_lowercase()
                        .contains("can be your commander");
                    if !is_legendary_creature && !can_be_commander {
                        errors.push(DeckValidationError {
                            kind: "invalid_commander".to_string(),
                            card_name: Some(cmd_name.clone()),
                            message: format!(
                                "'{cmd_name}' is not a legendary creature and cannot be your commander."
                            ),
                        });
                    }

                    let cmd_identity: HashSet<Color> = effective_color_identity(cmd_def);
                    for (display_name, _) in counts.values() {
                        if let Some(card_def) = pool.get_by_name(display_name) {
                            let card_id = effective_color_identity(card_def);
                            if !card_id.is_subset(&cmd_identity) {
                                errors.push(DeckValidationError {
                                    kind: "color_identity".to_string(),
                                    card_name: Some(display_name.clone()),
                                    message: format!(
                                        "'{display_name}' falls outside commander '{cmd_name}' color identity."
                                    ),
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    DeckValidationResult {
        valid: errors.is_empty(),
        format,
        mainboard_count,
        sideboard_count,
        errors,
    }
}

fn effective_color_identity(def: &CardDefinition) -> HashSet<Color> {
    if !def.color_identity.is_empty() {
        def.color_identity.iter().copied().collect()
    } else {
        def.colors.iter().copied().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mage_protocol::DeckCardEntry;

    fn sample_pool() -> CardPool {
        let toml = r#"
[[cards]]
id = "mountain"
name = "Mountain"
set_code = "CORE"
collector_number = "1"
rarity = "land"
mana_cost = ""
cmc = 0
colors = []
color_identity = ["R"]
supertypes = ["Basic"]
card_types = ["Land"]
subtypes = ["Mountain"]
rules_text = "{T}: Add {R}."
tier = 1

[[cards]]
id = "island"
name = "Island"
set_code = "CORE"
collector_number = "2"
rarity = "land"
mana_cost = ""
cmc = 0
colors = []
color_identity = ["U"]
supertypes = ["Basic"]
card_types = ["Land"]
subtypes = ["Island"]
rules_text = "{T}: Add {U}."
tier = 1

[[cards]]
id = "lightning_bolt"
name = "Lightning Bolt"
set_code = "CORE"
collector_number = "3"
rarity = "common"
mana_cost = "{R}"
cmc = 1
colors = ["R"]
color_identity = ["R"]
card_types = ["Instant"]
rules_text = "Lightning Bolt deals 3 damage to any target."
tier = 2

[[cards]]
id = "black_lotus"
name = "Black Lotus"
set_code = "LEA"
collector_number = "4"
rarity = "rare"
mana_cost = "{0}"
cmc = 0
colors = []
card_types = ["Artifact"]
rules_text = "{T}, Sacrifice Black Lotus: Add three mana of any one color."
tier = 2

[[cards]]
id = "krenko"
name = "Krenko, Mob Boss"
set_code = "M13"
collector_number = "138"
rarity = "rare"
mana_cost = "{2}{R}{R}"
cmc = 4
colors = ["R"]
color_identity = ["R"]
supertypes = ["Legendary"]
card_types = ["Creature"]
subtypes = ["Goblin", "Warrior"]
power = "3"
toughness = "3"
rules_text = "{T}: Create X 1/1 red Goblin creature tokens."
tier = 2
"#;
        CardPool::from_cards(CardPool::parse_toml_str(toml).unwrap())
    }

    #[test]
    fn validates_standard_copy_and_size_rules() {
        let pool = sample_pool();
        let valid_deck = DeckList {
            name: "Mono Red".into(),
            format: DeckFormat::Standard,
            mainboard: vec![
                DeckCardEntry {
                    name: "Mountain".into(),
                    quantity: 56,
                    set_code: None,
                },
                DeckCardEntry {
                    name: "Lightning Bolt".into(),
                    quantity: 4,
                    set_code: None,
                },
            ],
            sideboard: vec![],
            commander: None,
        };
        let res = validate_deck(DeckFormat::Standard, &valid_deck, &pool);
        assert!(res.valid, "errors: {:?}", res.errors);

        let too_many_bolts = DeckList {
            mainboard: vec![
                DeckCardEntry {
                    name: "Mountain".into(),
                    quantity: 55,
                    set_code: None,
                },
                DeckCardEntry {
                    name: "Lightning Bolt".into(),
                    quantity: 5,
                    set_code: None,
                },
            ],
            ..valid_deck
        };
        let res2 = validate_deck(DeckFormat::Standard, &too_many_bolts, &pool);
        assert!(!res2.valid);
        assert!(res2.errors.iter().any(|e| e.kind == "copy_limit"));
    }

    #[test]
    fn validates_commander_banned_and_color_identity() {
        let pool = sample_pool();
        let bad_edh = DeckList {
            name: "Bad EDH".into(),
            format: DeckFormat::Commander,
            mainboard: vec![
                DeckCardEntry {
                    name: "Krenko, Mob Boss".into(),
                    quantity: 1,
                    set_code: None,
                },
                DeckCardEntry {
                    name: "Black Lotus".into(),
                    quantity: 1,
                    set_code: None,
                },
                DeckCardEntry {
                    name: "Island".into(),
                    quantity: 1,
                    set_code: None,
                },
                DeckCardEntry {
                    name: "Mountain".into(),
                    quantity: 97,
                    set_code: None,
                },
            ],
            sideboard: vec![],
            commander: Some("Krenko, Mob Boss".into()),
        };
        let res = validate_deck(DeckFormat::Commander, &bad_edh, &pool);
        assert!(!res.valid);
        assert!(res.errors.iter().any(|e| e.kind == "banned"));
        assert!(res.errors.iter().any(|e| e.kind == "color_identity"));
    }
}
