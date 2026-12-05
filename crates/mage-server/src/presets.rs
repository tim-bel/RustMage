//! Built-in playable starter decks composed from the curated vertical-slice card pool.

use mage_protocol::{DeckCardEntry, DeckFormat, DeckList};

fn entry(name: &str, quantity: u32) -> DeckCardEntry {
    DeckCardEntry {
        name: name.to_string(),
        quantity,
        set_code: Some("CORE".to_string()),
    }
}

/// Returns built-in 60-card starter decks legal in Standard, Modern, Limited, and Freeform.
pub fn preset_decks() -> Vec<DeckList> {
    vec![
        DeckList {
            name: "Mono-Red Burn".to_string(),
            format: DeckFormat::Modern,
            mainboard: vec![
                entry("Mountain", 24),
                entry("Goblin Guide", 4),
                entry("Prodigal Pyromancer", 4),
                entry("Shivan Dragon", 4),
                entry("Lightning Bolt", 4),
                entry("Shock", 4),
                entry("Fireball", 4),
                entry("Sol Ring", 4),
                entry("Mind Stone", 4),
                entry("Evolving Wilds", 4),
            ],
            sideboard: vec![entry("Disenchant", 2)],
            commander: None,
        },
        DeckList {
            name: "White Angels & Control".to_string(),
            format: DeckFormat::Modern,
            mainboard: vec![
                entry("Plains", 24),
                entry("Savannah Lions", 4),
                entry("Serra Angel", 4),
                entry("Baneslayer Angel", 4),
                entry("Swords to Plowshares", 4),
                entry("Pacifism", 4),
                entry("Glorious Anthem", 4),
                entry("Wrath of God", 4),
                entry("Disenchant", 4),
                entry("Mind Stone", 4),
            ],
            sideboard: vec![],
            commander: None,
        },
        DeckList {
            name: "Simic Midrange".to_string(),
            format: DeckFormat::Modern,
            mainboard: vec![
                entry("Forest", 12),
                entry("Island", 12),
                entry("Llanowar Elves", 4),
                entry("Grizzly Bears", 4),
                entry("Elvish Visionary", 4),
                entry("Giant Growth", 4),
                entry("Rampant Growth", 4),
                entry("Air Elemental", 4),
                entry("Mulldrifter", 4),
                entry("Counterspell", 4),
                entry("Unsummon", 4),
            ],
            sideboard: vec![entry("Opt", 4), entry("Fog", 4)],
            commander: None,
        },
    ]
}

/// Returns a default starter deck for AI seats or quick-start tables.
pub fn default_deck_for_seat(seat_index: u8) -> DeckList {
    let presets = preset_decks();
    presets[(seat_index as usize) % presets.len()].clone()
}
