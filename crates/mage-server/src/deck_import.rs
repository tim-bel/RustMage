//! Deck text importer supporting MTGO/Arena plaintext and XMage `.dck` format.

use mage_protocol::{DeckCardEntry, DeckFormat, DeckList, ImportDeckResponse};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Section {
    Mainboard,
    Sideboard,
    Commander,
}

/// Parses a plaintext or XMage `.dck` decklist into a structured `DeckList`.
///
/// Supported line formats:
/// - `4 Lightning Bolt`
/// - `4x Lightning Bolt`
/// - `4 [M11:149] Lightning Bolt` (XMage `.dck`)
/// - `4 Lightning Bolt (M11) 149` (Arena)
/// - `SB: 2 Negate` or `SB: 2 [M11:67] Negate`
/// - `NAME:Burn`
/// - Section headers: `Deck`, `Mainboard`, `Sideboard`, `Commander`
pub fn import_deck_text(
    text: &str,
    default_name: Option<String>,
    default_format: Option<DeckFormat>,
) -> ImportDeckResponse {
    let mut name = default_name
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Imported Deck".to_string());
    let mut format = default_format.unwrap_or(DeckFormat::Standard);
    let mut section = Section::Mainboard;
    let mut warnings = Vec::new();

    let mut main_order: Vec<String> = Vec::new();
    let mut main_counts: HashMap<String, (u32, Option<String>)> = HashMap::new();
    let mut side_order: Vec<String> = Vec::new();
    let mut side_counts: HashMap<String, (u32, Option<String>)> = HashMap::new();
    let mut commander: Option<String> = None;

    for (idx, raw_line) in text.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("//")
            || trimmed.starts_with('#')
            || trimmed.starts_with("LAYOUT ")
        {
            continue;
        }

        if let Some(rest) = trimmed.strip_prefix("NAME:") {
            let parsed_name = rest.trim();
            if !parsed_name.is_empty() {
                name = parsed_name.to_string();
            }
            continue;
        }

        let lower = trimmed.to_ascii_lowercase();
        match lower.as_str() {
            "deck" | "main" | "mainboard" | "maindeck" | "main:" | "deck:" => {
                section = Section::Mainboard;
                continue;
            }
            "sideboard" | "sideboard:" | "sb" | "sb:" => {
                section = Section::Sideboard;
                continue;
            }
            "commander" | "commander:" | "cmd" | "cmd:" => {
                section = Section::Commander;
                format = DeckFormat::Commander;
                continue;
            }
            _ => {}
        }

        let (line_section, body) = if let Some(rest) = trimmed
            .strip_prefix("SB:")
            .or_else(|| trimmed.strip_prefix("sb:"))
        {
            (Section::Sideboard, rest.trim())
        } else if let Some(rest) = trimmed
            .strip_prefix("CMD:")
            .or_else(|| trimmed.strip_prefix("cmd:"))
        {
            format = DeckFormat::Commander;
            (Section::Commander, rest.trim())
        } else {
            (section, trimmed)
        };

        match parse_card_line(body) {
            Some((qty, card_name, set_code)) => {
                if qty == 0 {
                    warnings.push(format!("Line {line_no}: ignored zero quantity for '{card_name}'"));
                    continue;
                }
                match line_section {
                    Section::Mainboard => {
                        add_entry(&mut main_order, &mut main_counts, card_name, qty, set_code);
                    }
                    Section::Sideboard => {
                        add_entry(&mut side_order, &mut side_counts, card_name, qty, set_code);
                    }
                    Section::Commander => {
                        if commander.is_none() {
                            commander = Some(card_name.clone());
                        }
                        add_entry(&mut main_order, &mut main_counts, card_name, qty, set_code);
                    }
                }
            }
            None => {
                warnings.push(format!("Line {line_no}: could not parse '{trimmed}'"));
            }
        }
    }

    let mainboard = main_order
        .into_iter()
        .filter_map(|card_name| {
            main_counts
                .remove(&card_name)
                .map(|(quantity, set_code)| DeckCardEntry {
                    name: card_name,
                    quantity,
                    set_code,
                })
        })
        .collect();

    let sideboard = side_order
        .into_iter()
        .filter_map(|card_name| {
            side_counts
                .remove(&card_name)
                .map(|(quantity, set_code)| DeckCardEntry {
                    name: card_name,
                    quantity,
                    set_code,
                })
        })
        .collect();

    ImportDeckResponse {
        deck: DeckList {
            name,
            format,
            mainboard,
            sideboard,
            commander,
        },
        warnings,
    }
}

fn add_entry(
    order: &mut Vec<String>,
    map: &mut HashMap<String, (u32, Option<String>)>,
    name: String,
    qty: u32,
    set_code: Option<String>,
) {
    if let Some((existing_qty, existing_set)) = map.get_mut(&name) {
        *existing_qty = existing_qty.saturating_add(qty);
        if existing_set.is_none() {
            *existing_set = set_code;
        }
    } else {
        order.push(name.clone());
        map.insert(name, (qty, set_code));
    }
}

fn parse_card_line(line: &str) -> Option<(u32, String, Option<String>)> {
    let mut parts = line.splitn(2, char::is_whitespace);
    let qty_token = parts.next()?.trim_end_matches(['x', 'X']);
    let qty: u32 = qty_token.parse().ok()?;
    let mut rest = parts.next()?.trim();
    if rest.is_empty() {
        return None;
    }

    let mut set_code: Option<String> = None;

    // XMage .dck format: `[SET:123] Card Name`
    if let Some(after_open) = rest.strip_prefix('[') {
        if let Some(close_idx) = after_open.find(']') {
            let tag = &after_open[..close_idx];
            let code = tag.split(':').next().unwrap_or(tag).trim();
            if !code.is_empty() {
                set_code = Some(code.to_ascii_uppercase());
            }
            rest = after_open[close_idx + 1..].trim();
        }
    }

    // Arena format: `Card Name (SET) 123` or `Card Name (SET)`
    if let Some(paren_idx) = rest.rfind(" (") {
        let after_paren = &rest[paren_idx + 2..];
        if let Some(close_idx) = after_paren.find(')') {
            let code = after_paren[..close_idx].trim();
            if !code.is_empty() && code.len() <= 6 && code.chars().all(|c| c.is_ascii_alphanumeric()) {
                if set_code.is_none() {
                    set_code = Some(code.to_ascii_uppercase());
                }
                rest = rest[..paren_idx].trim();
            }
        }
    }

    if rest.is_empty() {
        return None;
    }

    Some((qty, rest.to_string(), set_code))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_mtgo_arena_and_xmage_dck_formats() {
        let text = "\
NAME:Izzet Burn
// Mainboard
4 [M11:149] Lightning Bolt
4x Goblin Guide (ZEN) 126
12 Mountain
8 Island
SB: 2 [M11:67] Negate
Sideboard
2 Counterspell
";
        let res = import_deck_text(text, None, Some(DeckFormat::Modern));
        assert!(res.warnings.is_empty(), "warnings: {:?}", res.warnings);
        assert_eq!(res.deck.name, "Izzet Burn");
        assert_eq!(res.deck.mainboard_count(), 28);
        assert_eq!(res.deck.sideboard_count(), 4);
        assert_eq!(res.deck.mainboard[0].name, "Lightning Bolt");
        assert_eq!(res.deck.mainboard[0].set_code.as_deref(), Some("M11"));
        assert_eq!(res.deck.mainboard[1].name, "Goblin Guide");
        assert_eq!(res.deck.mainboard[1].set_code.as_deref(), Some("ZEN"));
    }

    #[test]
    fn parses_commander_section() {
        let text = "Commander\n1 Sol Ring\nDeck\n1 Mountain\n";
        let res = import_deck_text(text, Some("EDH".into()), None);
        assert_eq!(res.deck.format, DeckFormat::Commander);
        assert_eq!(res.deck.commander.as_deref(), Some("Sol Ring"));
        assert_eq!(res.deck.mainboard_count(), 2);
    }
}
