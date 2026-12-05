//! Automated parallel migrator converting XMage's 33k+ Java card files in `Mage.Sets`
//! into structured `mage-dsl` TOML/JSON card definitions + coverage report.

pub mod card_parser;
pub mod sets_parser;

use crate::card_parser::parse_java_card;
use crate::sets_parser::parse_sets_directory;
use mage_dsl::{CardBundle, CardDefinition, EffectSpec, MigrationReport, MigrationTier};
use rayon::prelude::*;
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;
use thiserror::Error;
use walkdir::WalkDir;

#[derive(Debug, Error)]
pub enum MigratorError {
    #[error("I/O error at {path}: {source}")]
    Io {
        path: PathBuf,
        #[source]
        source: std::io::Error,
    },
    #[error("serialization error: {0}")]
    Serialize(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// 27 sharded JSON bundle files (`cards_a.json`..`cards_z.json` + `cards_basiclands.json`).
    ShardedJson,
    /// 27 sharded TOML bundle files (`cards_a.toml`..`cards_z.toml` + `cards_basiclands.toml`).
    ShardedToml,
}

#[derive(Debug, Clone)]
pub struct MigrationConfig {
    pub xmage_root: PathBuf,
    pub output_dir: PathBuf,
    pub format: OutputFormat,
    /// Optional cap on number of card files to process (for fast smoke tests).
    pub limit: Option<usize>,
}

/// Run the full parallel migration pipeline across `Mage.Sets` + `Mage` basic lands,
/// writing sharded card bundles, `sets_index.json`, and `migration_report.json`.
pub fn run_migration(config: &MigrationConfig) -> Result<MigrationReport, MigratorError> {
    let start = Instant::now();

    let sets_dir = config.xmage_root.join("Mage.Sets/src/mage/sets");
    let cards_dir = config.xmage_root.join("Mage.Sets/src/mage/cards");
    let basiclands_dir = config
        .xmage_root
        .join("Mage/src/main/java/mage/cards/basiclands");

    // 1. Parse all 600 set definitions in parallel to collect canonical names & printings.
    let sets_index = parse_sets_directory(&sets_dir);

    // 2. Collect all Java card files from Mage.Sets/src/mage/cards/{a..z}/*.java
    let mut card_files: Vec<PathBuf> = if cards_dir.exists() {
        WalkDir::new(&cards_dir)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_file()
                    && e.path()
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.eq_ignore_ascii_case("java"))
                        .unwrap_or(false)
            })
            .map(|e| e.into_path())
            .collect()
    } else {
        Vec::new()
    };
    card_files.sort();
    if let Some(limit) = config.limit {
        card_files.truncate(limit);
    }

    // Also include the 5 concrete basic land classes (skip abstract BasicLand.java)
    let mut basic_land_files: Vec<PathBuf> = if basiclands_dir.exists() {
        WalkDir::new(&basiclands_dir)
            .into_iter()
            .filter_map(Result::ok)
            .filter(|e| {
                e.file_type().is_file()
                    && e.path()
                        .extension()
                        .and_then(|s| s.to_str())
                        .map(|s| s.eq_ignore_ascii_case("java"))
                        .unwrap_or(false)
                    && e.path()
                        .file_name()
                        .and_then(|s| s.to_str())
                        .map(|s| s != "BasicLand.java")
                        .unwrap_or(false)
            })
            .map(|e| e.into_path())
            .collect()
    } else {
        Vec::new()
    };
    basic_land_files.sort();

    let total_java_files_scanned = card_files.len() + basic_land_files.len();

    // 3. Parse all card files in parallel using rayon.
    let parse_batch = |files: &[PathBuf]| -> (Vec<CardDefinition>, Vec<String>) {
        let results: Vec<Result<CardDefinition, String>> = files
            .par_iter()
            .map(|path| {
                let src = fs::read_to_string(path)
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                parse_java_card(path, &src, &sets_index)
                    .map_err(|e| format!("{}: {e}", path.display()))
            })
            .collect();
        let mut ok = Vec::with_capacity(results.len());
        let mut errs = Vec::new();
        for r in results {
            match r {
                Ok(c) => ok.push(c),
                Err(e) => errs.push(e),
            }
        }
        (ok, errs)
    };

    let (mut cards, mut failures) = parse_batch(&card_files);
    let (basic_lands, bl_failures) = parse_batch(&basic_land_files);
    let basic_lands_migrated = basic_lands.len();
    failures.extend(bl_failures);
    cards.extend(basic_lands);

    // 4. Compute coverage metrics
    let mut tier1 = 0usize;
    let mut tier2 = 0usize;
    let mut tier3 = 0usize;
    let mut layout_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut kw_counts: HashMap<String, usize> = HashMap::new();
    let mut effect_counts: HashMap<String, usize> = HashMap::new();

    for card in &cards {
        match card.tier {
            MigrationTier::Tier1 => tier1 += 1,
            MigrationTier::Tier2 => tier2 += 1,
            MigrationTier::Tier3 => tier3 += 1,
        }
        let layout_key = format!("{:?}", card.layout).to_ascii_lowercase();
        *layout_counts.entry(layout_key).or_insert(0) += 1;

        for kw in &card.keywords {
            *kw_counts.entry(kw.clone()).or_insert(0) += 1;
        }
        for ab in &card.abilities {
            let effs: &[EffectSpec] = match ab {
                mage_dsl::AbilitySpec::Spell { effects, .. }
                | mage_dsl::AbilitySpec::Activated { effects, .. }
                | mage_dsl::AbilitySpec::Triggered { effects, .. }
                | mage_dsl::AbilitySpec::Static { effects, .. }
                | mage_dsl::AbilitySpec::Loyalty { effects, .. } => effects,
                mage_dsl::AbilitySpec::Mana { .. } => {
                    *effect_counts.entry("add_mana".into()).or_insert(0) += 1;
                    &[]
                }
                mage_dsl::AbilitySpec::Replacement { .. } => &[],
            };
            for eff in effs {
                let kind = effect_kind_name(eff);
                *effect_counts.entry(kind.to_string()).or_insert(0) += 1;
            }
        }
    }

    let mut top_keywords: Vec<(String, usize)> = kw_counts.into_iter().collect();
    top_keywords.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_keywords.truncate(20);

    let mut top_effects: Vec<(String, usize)> = effect_counts.into_iter().collect();
    top_effects.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    top_effects.truncate(20);

    // 5. Group cards into alphabetical shards + basiclands shard and write out in parallel
    let catalog_dir = config.output_dir.join("catalog");
    fs::create_dir_all(&catalog_dir).map_err(|source| MigratorError::Io {
        path: catalog_dir.clone(),
        source,
    })?;

    let mut shards: BTreeMap<String, Vec<CardDefinition>> = BTreeMap::new();
    for card in &cards {
        let shard_key = if card
            .java_class
            .as_deref()
            .unwrap_or("")
            .contains(".basiclands.")
        {
            "basiclands".to_string()
        } else {
            let first = card
                .id
                .chars()
                .next()
                .filter(|c| c.is_ascii_alphabetic())
                .map(|c| c.to_ascii_lowercase())
                .unwrap_or('x');
            first.to_string()
        };
        shards.entry(shard_key).or_default().push(card.clone());
    }

    let shard_vec: Vec<(String, Vec<CardDefinition>)> = shards.into_iter().collect();
    let format = config.format;
    shard_vec
        .into_par_iter()
        .try_for_each(|(key, mut shard_cards)| -> Result<(), MigratorError> {
            shard_cards.sort_by(|a, b| a.id.cmp(&b.id));
            let bundle = CardBundle {
                set_code: None,
                set_name: Some(format!("XMage Migrated Catalog ({key})")),
                curated: false,
                cards: shard_cards,
            };
            let (ext, content) = match format {
                OutputFormat::ShardedJson => (
                    "json",
                    serde_json::to_string(&bundle)
                        .map_err(|e| MigratorError::Serialize(e.to_string()))?,
                ),
                OutputFormat::ShardedToml => (
                    "toml",
                    toml::to_string_pretty(&bundle)
                        .map_err(|e| MigratorError::Serialize(e.to_string()))?,
                ),
            };
            let out_path = catalog_dir.join(format!("cards_{key}.{ext}"));
            fs::write(&out_path, content).map_err(|source| MigratorError::Io {
                path: out_path,
                source,
            })?;
            Ok(())
        })?;

    // 6. Write sets_index.json
    let sets_index_path = config.output_dir.join("sets_index.json");
    let sets_json = serde_json::to_string_pretty(&sets_index.sets)
        .map_err(|e| MigratorError::Serialize(e.to_string()))?;
    fs::write(&sets_index_path, sets_json).map_err(|source| MigratorError::Io {
        path: sets_index_path,
        source,
    })?;

    let total_cards = cards.len();
    let pct = |n: usize| -> f64 {
        if total_cards == 0 {
            0.0
        } else {
            ((n as f64) * 10000.0 / (total_cards as f64)).round() / 100.0
        }
    };

    let report = MigrationReport {
        total_java_files_scanned,
        total_cards_migrated: total_cards,
        basic_lands_migrated,
        total_sets_indexed: sets_index.sets.len(),
        total_printings_indexed: sets_index.total_printings,
        parse_failures: failures.len(),
        tier1_count: tier1,
        tier2_count: tier2,
        tier3_count: tier3,
        tier1_pct: pct(tier1),
        tier2_pct: pct(tier2),
        tier3_pct: pct(tier3),
        layout_counts,
        top_keywords,
        top_effects,
        duration_ms: start.elapsed().as_millis() as u64,
        sample_failures: failures.into_iter().take(25).collect(),
    };

    // 7. Write migration_report.json
    let report_path = config.output_dir.join("migration_report.json");
    let report_json = serde_json::to_string_pretty(&report)
        .map_err(|e| MigratorError::Serialize(e.to_string()))?;
    fs::write(&report_path, report_json).map_err(|source| MigratorError::Io {
        path: report_path,
        source,
    })?;

    Ok(report)
}

fn effect_kind_name(eff: &EffectSpec) -> &'static str {
    match eff {
        EffectSpec::Damage { .. } => "damage",
        EffectSpec::Destroy { .. } => "destroy",
        EffectSpec::DestroyAll { .. } => "destroy_all",
        EffectSpec::Exile { .. } => "exile",
        EffectSpec::CounterSpell { .. } => "counter_spell",
        EffectSpec::DrawCards { .. } => "draw_cards",
        EffectSpec::DiscardCards { .. } => "discard_cards",
        EffectSpec::GainLife { .. } => "gain_life",
        EffectSpec::LoseLife { .. } => "lose_life",
        EffectSpec::Boost { .. } => "boost",
        EffectSpec::GrantKeyword { .. } => "grant_keyword",
        EffectSpec::AddMana { .. } => "add_mana",
        EffectSpec::CreateToken { .. } => "create_token",
        EffectSpec::AddCounters { .. } => "add_counters",
        EffectSpec::ReturnToHand { .. } => "return_to_hand",
        EffectSpec::ReturnFromGraveyard { .. } => "return_from_graveyard",
        EffectSpec::Tap { .. } => "tap",
        EffectSpec::Untap { .. } => "untap",
        EffectSpec::Scry { .. } => "scry",
        EffectSpec::Mill { .. } => "mill",
        EffectSpec::SearchLibrary { .. } => "search_library",
        EffectSpec::Attach { .. } => "attach",
        EffectSpec::CantAttackOrBlock { .. } => "cant_attack_or_block",
        EffectSpec::PreventCombatDamage { .. } => "prevent_combat_damage",
        EffectSpec::GainControl { .. } => "gain_control",
        EffectSpec::Script { .. } => "script",
        EffectSpec::RawJava { .. } => "raw_java",
    }
}

/// Convenience helper to verify an output directory with `mage_dsl::verify_card_pool`.
pub fn verify_output_dir(output_dir: &Path) -> Result<mage_dsl::VerificationReport, mage_dsl::DslError> {
    let pool = mage_dsl::CardPool::load_from_dir(output_dir)?;
    Ok(mage_dsl::verify_card_pool(&pool))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sets_parser::SetsIndex;
    use mage_dsl::{CardType, Color, MigrationTier};

    #[test]
    fn parses_lightning_bolt_serra_angel_and_fireball_java() {
        let sets = SetsIndex::default();

        let bolt_java = r#"
package mage.cards.l;
public final class LightningBolt extends CardImpl {
    public LightningBolt(UUID ownerId, CardSetInfo setInfo) {
        super(ownerId, setInfo, new CardType[]{CardType.INSTANT}, "{R}");
        // Lightning Bolt deals 3 damage to any target.
        this.getSpellAbility().addTarget(new TargetAnyTarget());
        this.getSpellAbility().addEffect(new DamageTargetEffect(3));
    }
}
"#;
        let bolt = parse_java_card(Path::new("LightningBolt.java"), bolt_java, &sets).unwrap();
        assert_eq!(bolt.id, "lightning_bolt");
        assert_eq!(bolt.mana_cost, "{R}");
        assert_eq!(bolt.cmc, 1);
        assert_eq!(bolt.colors, vec![Color::R]);
        assert_eq!(bolt.card_types, vec![CardType::Instant]);
        assert_eq!(bolt.tier, MigrationTier::Tier2);
        assert!(bolt.rules_text.contains("3 damage"));

        let angel_java = r#"
package mage.cards.s;
public final class SerraAngel extends CardImpl {
    public SerraAngel(UUID ownerId, CardSetInfo setInfo) {
        super(ownerId,setInfo,new CardType[]{CardType.CREATURE},"{3}{W}{W}");
        this.subtype.add(SubType.ANGEL);
        this.power = new MageInt(4);
        this.toughness = new MageInt(4);
        this.addAbility(FlyingAbility.getInstance());
        this.addAbility(VigilanceAbility.getInstance());
    }
}
"#;
        let angel = parse_java_card(Path::new("SerraAngel.java"), angel_java, &sets).unwrap();
        assert_eq!(angel.cmc, 5);
        assert_eq!(angel.colors, vec![Color::W]);
        assert_eq!(angel.power.as_deref(), Some("4"));
        assert_eq!(angel.toughness.as_deref(), Some("4"));
        assert_eq!(angel.subtypes, vec!["Angel"]);
        assert!(angel.has_keyword("Flying"));
        assert!(angel.has_keyword("Vigilance"));
        assert_eq!(angel.tier, MigrationTier::Tier1);

        let fireball_java = r#"
package mage.cards.f;
public final class Fireball extends CardImpl {
    public Fireball(UUID ownerId, CardSetInfo setInfo) {
        super(ownerId, setInfo, new CardType[]{CardType.SORCERY}, "{X}{R}");
        this.getSpellAbility().addEffect(new FireballEffect());
    }
}
class FireballEffect extends OneShotEffect {}
"#;
        let fb = parse_java_card(Path::new("Fireball.java"), fireball_java, &sets).unwrap();
        assert_eq!(fb.mana_cost, "{X}{R}");
        assert_eq!(fb.cmc, 1);
        assert_eq!(fb.tier, MigrationTier::Tier3);
        assert!(fb.java_snippet.is_some());
    }
}
