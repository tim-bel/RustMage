//! `Mage.Verify`-style card pool validator (`verify_card_pool`).

use crate::catalog::CardPool;
use crate::mana::{compute_cmc, derive_colors_from_mana_cost, parse_mana_cost};
use crate::schema::{CardDefinition, CardLayout, CardType, MigrationTier, SuperType};
use crate::scripting::ScriptEngine;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum IssueSeverity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifyIssue {
    pub severity: IssueSeverity,
    pub card_id: String,
    pub card_name: String,
    pub check: String,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub total_cards: usize,
    pub total_sets: usize,
    pub tier_counts: [usize; 3],
    pub scripts_compiled: usize,
    pub errors: Vec<VerifyIssue>,
    pub warnings: Vec<VerifyIssue>,
}

impl VerificationReport {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// Validate an entire `CardPool` using `Mage.Verify`-inspired invariants:
/// - Unique non-empty card IDs and names
/// - Valid mana cost syntax and consistent CMC
/// - Color derivation consistency (respecting Devoid)
/// - Type invariants (non-empty card types, creature P/T format, basic land supertypes, planeswalker loyalty)
/// - Duplicate `(set_code, collector_number)` detection per set
/// - Tier completeness (Tier 3 preserves snippet or script)
/// - Rhai script compilation verification
pub fn verify_card_pool(pool: &CardPool) -> VerificationReport {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let mut tier_counts = [0usize; 3];
    let mut scripts_compiled = 0usize;
    let mut seen_ids: HashSet<&str> = HashSet::new();
    let mut seen_set_numbers: HashMap<(String, String), String> = HashMap::new();
    let engine = ScriptEngine::new();

    for card in pool.all() {
        tier_counts[(card.tier.as_u8() - 1) as usize] += 1;

        if card.id.trim().is_empty() {
            errors.push(issue(
                IssueSeverity::Error,
                card,
                "id_non_empty",
                "Card id must not be empty",
            ));
        } else if !seen_ids.insert(card.id.as_str()) {
            errors.push(issue(
                IssueSeverity::Error,
                card,
                "unique_id",
                format!("Duplicate card id '{}'", card.id),
            ));
        }

        if card.name.trim().is_empty() {
            errors.push(issue(
                IssueSeverity::Error,
                card,
                "name_non_empty",
                "Card name must not be empty",
            ));
        }

        // Types check
        if card.card_types.is_empty() {
            errors.push(issue(
                IssueSeverity::Error,
                card,
                "card_types",
                "Card must declare at least one card type",
            ));
        }

        // Mana cost & CMC check
        if !card.mana_cost.trim().is_empty() {
            match parse_mana_cost(&card.mana_cost) {
                Ok(_) => {
                    let expected_cmc = compute_cmc(&card.mana_cost);
                    if card.layout == CardLayout::Normal && card.cmc != expected_cmc {
                        errors.push(issue(
                            IssueSeverity::Error,
                            card,
                            "cmc_mismatch",
                            format!(
                                "CMC {} does not match mana_cost '{}' (expected {})",
                                card.cmc, card.mana_cost, expected_cmc
                            ),
                        ));
                    }
                    let derived = derive_colors_from_mana_cost(&card.mana_cost);
                    let has_devoid = card.has_keyword("Devoid");
                    if !has_devoid {
                        for col in derived {
                            if !card.colors.contains(&col) {
                                errors.push(issue(
                                    IssueSeverity::Error,
                                    card,
                                    "color_consistency",
                                    format!(
                                        "Mana cost '{}' contains {} but colors {:?} omits it",
                                        card.mana_cost, col, card.colors
                                    ),
                                ));
                            }
                        }
                    }
                }
                Err(e) => {
                    errors.push(issue(
                        IssueSeverity::Error,
                        card,
                        "mana_cost_syntax",
                        e.to_string(),
                    ));
                }
            }
        }

        // Creature P/T check
        if card.is_creature() {
            match (&card.power, &card.toughness) {
                (Some(p), Some(t)) => {
                    if !is_valid_stat_expr(p) {
                        errors.push(issue(
                            IssueSeverity::Error,
                            card,
                            "creature_pt",
                            format!("Invalid creature power '{p}'"),
                        ));
                    }
                    if !is_valid_stat_expr(t) {
                        errors.push(issue(
                            IssueSeverity::Error,
                            card,
                            "creature_pt",
                            format!("Invalid creature toughness '{t}'"),
                        ));
                    }
                }
                _ => {
                    warnings.push(issue(
                        IssueSeverity::Warning,
                        card,
                        "creature_pt",
                        "Creature is missing explicit power or toughness",
                    ));
                }
            }
        }

        // Planeswalker loyalty check
        if card.is_planeswalker() {
            if let Some(ref loy) = card.loyalty {
                if !is_valid_stat_expr(loy) {
                    errors.push(issue(
                        IssueSeverity::Error,
                        card,
                        "planeswalker_loyalty",
                        format!("Invalid loyalty value '{loy}'"),
                    ));
                }
            } else {
                warnings.push(issue(
                    IssueSeverity::Warning,
                    card,
                    "planeswalker_loyalty",
                    "Planeswalker is missing starting loyalty",
                ));
            }
        }

        // Basic land check
        if card.supertypes.contains(&SuperType::Basic) && !card.card_types.contains(&CardType::Land)
        {
            errors.push(issue(
                IssueSeverity::Error,
                card,
                "basic_supertype",
                "Card has Basic supertype without Land card type",
            ));
        }

        // Duplicate (set_code, collector_number) check within primary printing
        if !card.set_code.is_empty() && !card.collector_number.is_empty() {
            let key = (
                card.set_code.to_ascii_uppercase(),
                card.collector_number.clone(),
            );
            if let Some(prev_name) = seen_set_numbers.get(&key) {
                if prev_name != &card.name {
                    warnings.push(issue(
                        IssueSeverity::Warning,
                        card,
                        "duplicate_collector_number",
                        format!(
                            "Set {} collector number '{}' shared between '{}' and '{}'",
                            key.0, key.1, prev_name, card.name
                        ),
                    ));
                }
            } else {
                seen_set_numbers.insert(key, card.name.clone());
            }
        }

        // Tier 3 audit: must carry java_snippet or Rhai script hooks
        if card.tier == MigrationTier::Tier3
            && card.java_snippet.as_deref().unwrap_or("").trim().is_empty()
            && card.scripts.as_ref().is_none_or(|s| s.is_empty())
        {
            warnings.push(issue(
                IssueSeverity::Warning,
                card,
                "tier3_context",
                "Tier 3 card has neither java_snippet nor Rhai script hooks",
            ));
        }

        // Rhai script compilation check
        if let Some(ref hooks) = card.scripts {
            for (hook_name, src) in hooks.iter_scripts() {
                match engine.compile(src) {
                    Ok(_) => scripts_compiled += 1,
                    Err(e) => errors.push(issue(
                        IssueSeverity::Error,
                        card,
                        "rhai_script_compile",
                        format!("Hook '{hook_name}' failed to compile: {e}"),
                    )),
                }
            }
        }
    }

    VerificationReport {
        total_cards: pool.len(),
        total_sets: pool.sets().len(),
        tier_counts,
        scripts_compiled,
        errors,
        warnings,
    }
}

fn issue(
    severity: IssueSeverity,
    card: &CardDefinition,
    check: &str,
    message: impl Into<String>,
) -> VerifyIssue {
    VerifyIssue {
        severity,
        card_id: card.id.clone(),
        card_name: card.name.clone(),
        check: check.to_string(),
        message: message.into(),
    }
}

fn is_valid_stat_expr(s: &str) -> bool {
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.parse::<i32>().is_ok() {
        return true;
    }
    // Accept MTG variable stats like "*", "1+*", "*+1", "X", "2+*", "7-*"
    trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '*' | '+' | '-' | 'X' | 'x' | '?' | '.'))
}
