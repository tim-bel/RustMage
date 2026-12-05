//! Parallel Java card parser converting XMage `Mage.Sets/src/mage/cards/{a..z}/*.java`
//! and `BasicLand` subclasses into structured `mage_dsl::CardDefinition`s.

use crate::sets_parser::SetsIndex;
use mage_dsl::{
    compute_cmc, derive_colors_from_mana_cost, normalize_colors, parse_mana_cost, AbilitySpec,
    CardDefinition, CardFace, CardLayout, CardType, Color, CostSpec, DurationSpec, EffectSpec,
    MigrationTier, ModeSpec, Rarity, SuperType, TargetSpec, TriggerCondition, ValueExpr,
};
use regex::Regex;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::OnceLock;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ParseError {
    #[error("no public class declaration found in {0}")]
    NoClassDecl(String),
    #[error("failed to extract any card types from {0}")]
    NoCardTypes(String),
}

// --- Precompiled regexes ---

fn re_package() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"package\s+([a-zA-Z0-9_.]+)\s*;").unwrap())
}

fn re_class_decl() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"public\s+(?:final\s+|abstract\s+)?class\s+(\w+)\s+extends\s+(\w+)").unwrap()
    })
}

fn re_card_types_arr() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"new\s+CardType\s*\[\s*\]\s*\{([^}]*)\}").unwrap())
}

fn re_card_type_enum() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"CardType\.([A-Z_]+)").unwrap())
}

fn re_supertype_enum() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"SuperType\.([A-Z_]+)").unwrap())
}

fn re_subtype_add() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"SubType\.([A-Z0-9_]+)").unwrap())
}

fn re_mana_literal() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r#""((?:\{[A-Za-z0-9/]+\})+)""#).unwrap())
}

fn re_power_toughness_mageint() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"this\.power\s*=\s*new\s+MageInt\s*\(\s*([^)]+)\s*\)\s*;[\s\S]{0,120}?this\.toughness\s*=\s*new\s+MageInt\s*\(\s*([^)]+)\s*\)",
        )
        .unwrap()
    })
}

fn re_set_pt() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"setPT\s*\(\s*([^,)]+)\s*,\s*([^)]+)\s*\)").unwrap())
}

fn re_loyalty() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"setStartingLoyalty\s*\(\s*([^)]+)\s*\)").unwrap())
}

fn re_defense() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"setStartingDefense\s*\(\s*([^)]+)\s*\)").unwrap())
}

fn re_color_set() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"this\.color\.set(White|Blue|Black|Red|Green)\s*\(\s*true\s*\)").unwrap()
    })
}

fn re_custom_class() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"extends\s+(?:OneShotEffect|ContinuousEffectImpl|ReplacementEffectImpl|PreventionEffectImpl|TriggeredAbilityImpl|DelayedTriggeredAbility|ActivatedAbilityImpl|StaticAbility|AsThoughEffectImpl|RestrictionEffect|CostImpl)\b|implements\s+(?:CostAdjuster|DynamicValue|Condition)\b",
        )
        .unwrap()
    })
}

fn re_damage_effect() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"new\s+DamageTargetEffect\s*\(\s*([^,)]+)").unwrap())
}

fn re_draw_effect() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"new\s+DrawCard(?:SourceController|Target)Effect\s*\(\s*([^,)]+)").unwrap()
    })
}

fn re_gain_life_effect() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"new\s+GainLifeEffect\s*\(\s*([^,)]+)").unwrap())
}

fn re_lose_life_effect() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r"new\s+LoseLife(?:SourceController|Target|Opponents)Effect\s*\(\s*([^,)]+)")
            .unwrap()
    })
}

fn re_boost_target() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(
            r"new\s+Boost(?:Target|Source|Controlled|Enchanted|Equipped|All)Effect\s*\(\s*(-?\d+)\s*,\s*(-?\d+)",
        )
        .unwrap()
    })
}

fn re_scry_effect() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"new\s+ScryEffect\s*\(\s*(\d+)").unwrap())
}

fn re_mill_effect() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"new\s+MillCards(?:Target|Controller|EachPlayer)Effect\s*\(\s*(\d+)").unwrap())
}

fn re_discard_effect() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"new\s+Discard(?:Target|Controller|EachPlayer)Effect\s*\(\s*(\d+)").unwrap())
}

fn re_loyalty_ability() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| Regex::new(r"new\s+LoyaltyAbility\s*\([^,]+,\s*(-?\d+)\s*\)").unwrap())
}

fn re_second_face_name() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#""([^"{}]{2,80})"\s*,\s*(?:new\s+(?:SuperType|CardType)|"\{)"#).unwrap()
    })
}

fn re_quoted_mana_cost_after_types() -> &'static Regex {
    static RE: OnceLock<Regex> = OnceLock::new();
    RE.get_or_init(|| {
        Regex::new(r#"new\s+CardType\s*\[\s*\]\s*\{[^}]*\}\s*(?:,\s*new\s+SubType\s*\[\s*\]\s*\{[^}]*\})?\s*(?:,\s*new\s+CardType\s*\[\s*\]\s*\{[^}]*\})?\s*,\s*(?:"([^"]*)"|null)"#).unwrap()
    })
}

/// Convert a Java `SubType` enum identifier (e.g., `PHYREXIAN`, `TIME_LORD`, `URZAS`)
/// into a clean MTG display string (`"Phyrexian"`, `"Time Lord"`, `"Urza's"`).
fn format_subtype(raw: &str) -> String {
    match raw {
        "URZAS" => "Urza's".into(),
        "POWER_PLANT" => "Power-Plant".into(),
        "ASSEMBLY_WORKER" => "Assembly-Worker".into(),
        "TIME_LORD" => "Time Lord".into(),
        _ => raw
            .split('_')
            .filter(|s| !s.is_empty())
            .map(|part| {
                let mut chars = part.chars();
                match chars.next() {
                    Some(first) => {
                        let mut out = first.to_uppercase().to_string();
                        out.push_str(&chars.as_str().to_ascii_lowercase());
                        out
                    }
                    None => String::new(),
                }
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

/// Split CamelCase Java class name into a fallback display name (`LightningBolt` -> `"Lightning Bolt"`).
fn camel_to_display_name(class_name: &str) -> String {
    let mut out = String::with_capacity(class_name.len() + 4);
    let chars: Vec<char> = class_name.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if i > 0 && c.is_uppercase() {
            let prev = chars[i - 1];
            if prev.is_lowercase() || prev.is_ascii_digit() {
                out.push(' ');
            }
        }
        out.push(c);
    }
    out
}

/// Canonical slug ID derived from Java class name (guaranteed unique across all 32,866 classes).
pub fn slug_from_class_name(class_name: &str) -> String {
    let mut out = String::with_capacity(class_name.len() + 4);
    for (i, c) in class_name.chars().enumerate() {
        if c.is_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else {
            out.push('_');
        }
    }
    out
}

fn clean_stat(raw: &str) -> String {
    let t = raw.trim();
    if let Ok(n) = t.parse::<i32>() {
        return n.to_string();
    }
    if t.contains("VARIABLE") || t.contains("STAR") || t == "0" {
        return "*".into();
    }
    if t.contains("Integer.MAX_VALUE") {
        return "*".into();
    }
    // Extract leading numeric if expression like `new MageInt(2)`
    let digits: String = t
        .chars()
        .filter(|c| c.is_ascii_digit() || *c == '-')
        .collect();
    if !digits.is_empty() && digits.parse::<i32>().is_ok() {
        digits
    } else {
        "*".into()
    }
}

fn parse_value_expr(raw: &str) -> ValueExpr {
    let t = raw.trim();
    if let Ok(n) = t.parse::<i32>() {
        ValueExpr::Fixed(n)
    } else if t.contains("GetXValue") || t == "X" {
        ValueExpr::Symbolic("X".into())
    } else {
        ValueExpr::Symbolic(t.chars().take(48).collect())
    }
}

/// Extract constructor body text (between `public <ClassName>(UUID` and the matching closing brace).
fn extract_constructor_body<'a>(src: &'a str, class_name: &str) -> &'a str {
    let needle = format!("public {class_name}");
    let mut search_from = 0;
    let mut start_pos = None;
    while let Some(rel) = src[search_from..].find(&needle) {
        let pos = search_from + rel;
        let after = &src[pos + needle.len()..];
        let trimmed = after.trim_start();
        if trimmed.starts_with('(') {
            start_pos = Some(pos);
            break;
        }
        search_from = pos + needle.len();
    }
    let Some(start_pos) = start_pos else {
        return src;
    };
    let rest = &src[start_pos..];
    let Some(brace_offset) = rest.find('{') else {
        return rest;
    };
    let body_start = start_pos + brace_offset + 1;
    let bytes = src.as_bytes();
    let mut depth = 1i32;
    let mut i = body_start;
    let mut in_str = false;
    let mut escape = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if escape {
                escape = false;
            } else if b == b'\\' {
                escape = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else {
            match b {
                b'"' => in_str = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        return &src[body_start..i];
                    }
                }
                _ => {}
            }
        }
        i += 1;
    }
    &src[body_start..]
}

/// Extract Oracle rules comments (`// ...`) from the constructor body.
fn extract_rules_text(ctor: &str) -> String {
    let mut lines = Vec::new();
    for line in ctor.lines() {
        let trimmed = line.trim();
        if let Some(comment) = trimmed.strip_prefix("//") {
            let text = comment.trim();
            // Skip implementation/author notes
            if text.is_empty()
                || text.starts_with("TODO")
                || text.starts_with("FIXME")
                || text.starts_with("NOTE:")
                || text.starts_with("http://")
                || text.starts_with("https://")
            {
                continue;
            }
            lines.push(text.to_string());
        }
    }
    lines.join("\n")
}

/// Extract all standard MTG keyword abilities referenced in the card constructor.
fn extract_keywords(ctor: &str, full_src: &str) -> Vec<String> {
    const KEYWORD_MAP: &[(&str, &str)] = &[
        ("FlyingAbility", "Flying"),
        ("FirstStrikeAbility", "First Strike"),
        ("DoubleStrikeAbility", "Double Strike"),
        ("DeathtouchAbility", "Deathtouch"),
        ("DefenderAbility", "Defender"),
        ("FlashAbility", "Flash"),
        ("HasteAbility", "Haste"),
        ("HexproofAbility", "Hexproof"),
        ("IndestructibleAbility", "Indestructible"),
        ("LifelinkAbility", "Lifelink"),
        ("MenaceAbility", "Menace"),
        ("ReachAbility", "Reach"),
        ("ShroudAbility", "Shroud"),
        ("TrampleAbility", "Trample"),
        ("VigilanceAbility", "Vigilance"),
        ("WardAbility", "Ward"),
        ("FearAbility", "Fear"),
        ("IntimidateAbility", "Intimidate"),
        ("ShadowAbility", "Shadow"),
        ("HorsemanshipAbility", "Horsemanship"),
        ("FlankingAbility", "Flanking"),
        ("BandingAbility", "Banding"),
        ("PhasingAbility", "Phasing"),
        ("WitherAbility", "Wither"),
        ("InfectAbility", "Infect"),
        ("ProwessAbility", "Prowess"),
        ("ConvokeAbility", "Convoke"),
        ("DelveAbility", "Delve"),
        ("CascadeAbility", "Cascade"),
        ("StormAbility", "Storm"),
        ("FlashbackAbility", "Flashback"),
        ("KickerAbility", "Kicker"),
        ("CyclingAbility", "Cycling"),
        ("EquipAbility", "Equip"),
        ("EnchantAbility", "Enchant"),
        ("ChangelingAbility", "Changeling"),
        ("DevoidAbility", "Devoid"),
        ("ExaltedAbility", "Exalted"),
        ("ExtortAbility", "Extort"),
        ("MorphAbility", "Morph"),
        ("MutateAbility", "Mutate"),
        ("NinjutsuAbility", "Ninjutsu"),
        ("PersistAbility", "Persist"),
        ("UndyingAbility", "Undying"),
        ("SkulkAbility", "Skulk"),
        ("ToxicAbility", "Toxic"),
        ("TrainingAbility", "Training"),
        ("WardAbility", "Ward"),
        ("ProtectionAbility", "Protection"),
        ("CantBeCounteredSourceAbility", "Can't be countered"),
        ("EntersBattlefieldTappedAbility", "Enters tapped"),
        ("AffinityForArtifactsAbility", "Affinity for artifacts"),
        ("LandwalkAbility", "Landwalk"),
        ("IslandwalkAbility", "Islandwalk"),
        ("SwampwalkAbility", "Swampwalk"),
        ("ForestwalkAbility", "Forestwalk"),
        ("MountainwalkAbility", "Mountainwalk"),
        ("PlainswalkAbility", "Plainswalk"),
        ("DredgeAbility", "Dredge"),
        ("MadnessAbility", "Madness"),
        ("SuspendAbility", "Suspend"),
        ("UnearthAbility", "Unearth"),
        ("CrewAbility", "Crew"),
        ("EscapeAbility", "Escape"),
        ("ForetellAbility", "Foretell"),
        ("BlitzAbility", "Blitz"),
        ("PlotAbility", "Plot"),
        ("OffspringAbility", "Offspring"),
    ];

    let mut found = BTreeSet::new();
    for &(java_ident, kw_name) in KEYWORD_MAP {
        if ctor.contains(java_ident) {
            found.insert(kw_name.to_string());
        }
    }
    if full_src.contains("new DevoidAbility") {
        found.insert("Devoid".to_string());
    }
    found.into_iter().collect()
}

fn extract_targets(ctor: &str) -> Vec<TargetSpec> {
    const TARGET_MAP: &[(&str, TargetSpec)] = &[
        ("TargetAnyTarget", TargetSpec::AnyTarget),
        ("TargetCreaturePermanent", TargetSpec::Creature),
        ("TargetControlledCreaturePermanent", TargetSpec::ControlledCreature),
        ("TargetOpponentsCreaturePermanent", TargetSpec::OpponentsCreature),
        ("TargetNonlandPermanent", TargetSpec::NonlandPermanent),
        ("TargetPermanent", TargetSpec::Permanent),
        ("TargetSpell", TargetSpec::Spell),
        ("TargetPlayerOrPlaneswalker", TargetSpec::PlayerOrPlaneswalker),
        ("TargetCreatureOrPlaneswalker", TargetSpec::CreatureOrPlaneswalker),
        ("TargetPlayer", TargetSpec::Player),
        ("TargetOpponent", TargetSpec::Opponent),
        ("TargetArtifactPermanent", TargetSpec::Artifact),
        ("TargetEnchantmentPermanent", TargetSpec::Enchantment),
        ("TargetLandPermanent", TargetSpec::Land),
        ("TargetPlaneswalkerPermanent", TargetSpec::Planeswalker),
        ("TargetCardInYourGraveyard", TargetSpec::CardInYourGraveyard),
        ("TargetCardInGraveyard", TargetSpec::CardInGraveyard),
        ("TargetCardInHand", TargetSpec::CardInHand),
        ("TargetCardInLibrary", TargetSpec::CardInLibrary),
    ];

    let mut targets = Vec::new();
    for (java_ident, spec) in TARGET_MAP {
        if ctor.contains(java_ident) && !targets.contains(spec) {
            targets.push(spec.clone());
        }
    }
    targets
}

fn extract_effects(ctor: &str, primary_target: &TargetSpec) -> Vec<EffectSpec> {
    let mut effects = Vec::new();

    for cap in re_damage_effect().captures_iter(ctor) {
        let amt = parse_value_expr(cap.get(1).map_or("1", |m| m.as_str()));
        effects.push(EffectSpec::Damage {
            amount: amt,
            target: primary_target.clone(),
        });
    }

    if ctor.contains("CounterTargetEffect") {
        effects.push(EffectSpec::CounterSpell {
            target: TargetSpec::Spell,
        });
    }

    if ctor.contains("DestroyTargetEffect") {
        let no_regen = ctor.contains("DestroyTargetEffect(true)");
        effects.push(EffectSpec::Destroy {
            target: primary_target.clone(),
            no_regenerate: no_regen,
        });
    }

    if ctor.contains("DestroyAllEffect") {
        effects.push(EffectSpec::DestroyAll {
            filter: "creatures".into(),
        });
    }

    if ctor.contains("ExileTargetEffect") {
        effects.push(EffectSpec::Exile {
            target: primary_target.clone(),
        });
    }

    for cap in re_draw_effect().captures_iter(ctor) {
        let count = parse_value_expr(cap.get(1).map_or("1", |m| m.as_str()));
        effects.push(EffectSpec::DrawCards {
            count,
            target: TargetSpec::Controller,
        });
    }

    for cap in re_discard_effect().captures_iter(ctor) {
        let count: i32 = cap.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
        effects.push(EffectSpec::DiscardCards {
            count: ValueExpr::Fixed(count),
            target: primary_target.clone(),
        });
    }

    for cap in re_gain_life_effect().captures_iter(ctor) {
        let amount = parse_value_expr(cap.get(1).map_or("1", |m| m.as_str()));
        effects.push(EffectSpec::GainLife {
            amount,
            target: TargetSpec::Controller,
        });
    }

    for cap in re_lose_life_effect().captures_iter(ctor) {
        let amount = parse_value_expr(cap.get(1).map_or("1", |m| m.as_str()));
        effects.push(EffectSpec::LoseLife {
            amount,
            target: primary_target.clone(),
        });
    }

    for cap in re_boost_target().captures_iter(ctor) {
        let p: i32 = cap.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
        let t: i32 = cap.get(2).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
        let duration = if ctor.contains("Duration.WhileOnBattlefield") {
            DurationSpec::WhileOnBattlefield
        } else {
            DurationSpec::EndOfTurn
        };
        effects.push(EffectSpec::Boost {
            power: p,
            toughness: t,
            duration,
            target: primary_target.clone(),
        });
    }

    if ctor.contains("ReturnToHandTargetEffect") {
        effects.push(EffectSpec::ReturnToHand {
            target: primary_target.clone(),
        });
    }

    if ctor.contains("ReturnFromGraveyardToHandTargetEffect") {
        effects.push(EffectSpec::ReturnFromGraveyard {
            target: TargetSpec::CardInYourGraveyard,
            destination: "hand".into(),
        });
    } else if ctor.contains("ReturnFromGraveyardToBattlefieldTargetEffect") {
        effects.push(EffectSpec::ReturnFromGraveyard {
            target: TargetSpec::CardInYourGraveyard,
            destination: "battlefield".into(),
        });
    }

    if ctor.contains("TapTargetEffect") {
        effects.push(EffectSpec::Tap {
            target: primary_target.clone(),
        });
    }

    if ctor.contains("UntapTargetEffect") {
        effects.push(EffectSpec::Untap {
            target: primary_target.clone(),
        });
    }

    for cap in re_scry_effect().captures_iter(ctor) {
        let count: u32 = cap.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
        effects.push(EffectSpec::Scry { count });
    }

    for cap in re_mill_effect().captures_iter(ctor) {
        let count: u32 = cap.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(1);
        effects.push(EffectSpec::Mill {
            count,
            target: primary_target.clone(),
        });
    }

    if ctor.contains("CreateTokenEffect") {
        effects.push(EffectSpec::CreateToken {
            name: "Token".into(),
            power: 1,
            toughness: 1,
            colors: vec![],
            card_types: vec![CardType::Creature],
            subtypes: vec![],
            keywords: vec![],
            count: 1,
        });
    }

    if ctor.contains("AddCountersSourceEffect") || ctor.contains("AddCountersTargetEffect") {
        let counter = if ctor.contains("P1P1") {
            "+1/+1"
        } else if ctor.contains("M1M1") {
            "-1/-1"
        } else {
            "counter"
        };
        let target = if ctor.contains("AddCountersSourceEffect") {
            TargetSpec::SelfSource
        } else {
            primary_target.clone()
        };
        effects.push(EffectSpec::AddCounters {
            counter: counter.into(),
            count: 1,
            target,
        });
    }

    if ctor.contains("AttachEffect") {
        effects.push(EffectSpec::Attach {
            target: primary_target.clone(),
        });
    }

    if ctor.contains("CantAttackBlockAttachedEffect") {
        effects.push(EffectSpec::CantAttackOrBlock {
            target: TargetSpec::AttachedPermanent,
        });
    }

    if ctor.contains("SearchLibraryPutInHandEffect") {
        effects.push(EffectSpec::SearchLibrary {
            filter: "card".into(),
            destination: "hand".into(),
            tapped: false,
        });
    } else if ctor.contains("SearchLibraryPutInPlayEffect") {
        effects.push(EffectSpec::SearchLibrary {
            filter: "land".into(),
            destination: "battlefield".into(),
            tapped: true,
        });
    }

    if ctor.contains("PreventAllDamageByAllPermanentsEffect") {
        effects.push(EffectSpec::PreventCombatDamage {
            duration: DurationSpec::EndOfTurn,
        });
    }

    effects
}

fn extract_mana_abilities(ctor: &str) -> Vec<AbilitySpec> {
    const MANA_ABILITIES: &[(&str, &str)] = &[
        ("WhiteManaAbility", "{W}"),
        ("BlueManaAbility", "{U}"),
        ("BlackManaAbility", "{B}"),
        ("RedManaAbility", "{R}"),
        ("GreenManaAbility", "{G}"),
        ("ColorlessManaAbility", "{C}"),
        ("AnyColorManaAbility", "{ANY}"),
    ];
    let mut out = Vec::new();
    for &(ident, produces) in MANA_ABILITIES {
        if ctor.contains(ident) {
            out.push(AbilitySpec::Mana {
                costs: vec![CostSpec::Tap],
                produces: produces.into(),
            });
        }
    }
    if ctor.contains("SimpleManaAbility") {
        let produces = if ctor.contains("ColorlessMana(2)") {
            "{C}{C}"
        } else if ctor.contains("BlackMana(3)") {
            "{B}{B}{B}"
        } else if ctor.contains("WhiteMana") {
            "{W}"
        } else if ctor.contains("BlueMana") {
            "{U}"
        } else if ctor.contains("BlackMana") {
            "{B}"
        } else if ctor.contains("RedMana") {
            "{R}"
        } else if ctor.contains("GreenMana") {
            "{G}"
        } else {
            "{C}"
        };
        out.push(AbilitySpec::Mana {
            costs: vec![CostSpec::Tap],
            produces: produces.into(),
        });
    }
    out
}

fn extract_abilities(ctor: &str, card_types: &[CardType]) -> (Vec<AbilitySpec>, bool) {
    let mut abilities = Vec::new();
    let targets = extract_targets(ctor);
    let primary_target = targets.first().cloned().unwrap_or(TargetSpec::None);
    let effects = extract_effects(ctor, &primary_target);

    // 1. Mana abilities
    let mana_abs = extract_mana_abilities(ctor);
    abilities.extend(mana_abs);

    // 2. Spell abilities (Instants / Sorceries)
    let is_spell = card_types.contains(&CardType::Instant)
        || card_types.contains(&CardType::Sorcery);
    if is_spell && (ctor.contains("getSpellAbility()") || !effects.is_empty()) {
        let has_modes = ctor.contains("addMode(");
        let modes = if has_modes {
            vec![ModeSpec {
                targets: targets.clone(),
                effects: effects.clone(),
                description: Some("Modal spell option".into()),
            }]
        } else {
            Vec::new()
        };
        abilities.push(AbilitySpec::Spell {
            targets: targets.clone(),
            effects: effects.clone(),
            modes,
            min_modes: if has_modes { Some(1) } else { None },
            max_modes: if has_modes { Some(1) } else { None },
        });
    }

    // 3. Triggered abilities
    let trigger_patterns: &[(&str, TriggerCondition)] = &[
        ("EntersBattlefieldTriggeredAbility", TriggerCondition::EntersBattlefield),
        ("LeavesBattlefieldTriggeredAbility", TriggerCondition::LeavesBattlefield),
        ("DiesSourceTriggeredAbility", TriggerCondition::Dies),
        ("AttacksTriggeredAbility", TriggerCondition::Attacks),
        ("DealsCombatDamageToAPlayerTriggeredAbility", TriggerCondition::DealsCombatDamageToPlayer),
        ("BeginningOfUpkeepTriggeredAbility", TriggerCondition::BeginningOfUpkeep),
        ("BeginningOfEndStepTriggeredAbility", TriggerCondition::BeginningOfEndStep),
        ("BeginningOfCombatTriggeredAbility", TriggerCondition::BeginningOfCombat),
        ("SpellCastControllerTriggeredAbility", TriggerCondition::SpellCast),
        ("BecomesTargetSourceTriggeredAbility", TriggerCondition::BecomesTarget),
        ("LandfallAbility", TriggerCondition::Landfall),
    ];
    for (ident, cond) in trigger_patterns {
        if ctor.contains(ident) {
            abilities.push(AbilitySpec::Triggered {
                trigger: cond.clone(),
                targets: targets.clone(),
                effects: effects.clone(),
                optional: ctor.contains("true)"),
            });
        }
    }

    // 4. Activated abilities
    if ctor.contains("SimpleActivatedAbility") || ctor.contains("ActivateAsSorceryActivatedAbility") {
        let mut costs = Vec::new();
        if ctor.contains("TapSourceCost") {
            costs.push(CostSpec::Tap);
        }
        if ctor.contains("SacrificeSourceCost") {
            costs.push(CostSpec::SacrificeSelf);
        }
        if ctor.contains("ManaCostsImpl") {
            if let Some(m) = re_mana_literal().captures(ctor) {
                costs.push(CostSpec::Mana {
                    cost: m[1].to_string(),
                });
            }
        }
        abilities.push(AbilitySpec::Activated {
            costs,
            targets: targets.clone(),
            effects: effects.clone(),
            sorcery_only: ctor.contains("ActivateAsSorceryActivatedAbility"),
        });
    }

    // 5. Static abilities
    if ctor.contains("SimpleStaticAbility") {
        abilities.push(AbilitySpec::Static {
            effects: effects.clone(),
            description: String::new(),
        });
    }

    // 6. Planeswalker loyalty abilities
    for cap in re_loyalty_ability().captures_iter(ctor) {
        let delta: i32 = cap.get(1).and_then(|m| m.as_str().parse().ok()).unwrap_or(0);
        abilities.push(AbilitySpec::Loyalty {
            cost: delta,
            targets: targets.clone(),
            effects: vec![],
        });
    }

    let recognized_any_effect = !effects.is_empty();
    (abilities, recognized_any_effect)
}

fn build_java_snippet(src: &str, ctor: &str) -> String {
    let mut snippet = String::new();
    for line in ctor.lines().take(28) {
        let trimmed = line.trim();
        if !trimmed.is_empty() {
            snippet.push_str(trimmed);
            snippet.push('\n');
        }
    }
    if snippet.len() > 900 {
        let mut end = 900;
        while end > 0 && !snippet.is_char_boundary(end) {
            end -= 1;
        }
        snippet.truncate(end);
        snippet.push_str("\n// ... truncated");
    } else if re_custom_class().is_match(src) {
        snippet.push_str("// [Custom Java effect/ability class present in source]");
    }
    snippet.trim().to_string()
}

/// Parse a single Java card file into a `CardDefinition`.
pub fn parse_java_card(
    path: &Path,
    src: &str,
    sets_index: &SetsIndex,
) -> Result<CardDefinition, ParseError> {
    let path_str = path.to_string_lossy().to_string();
    let class_caps = re_class_decl()
        .captures(src)
        .ok_or_else(|| ParseError::NoClassDecl(path_str.clone()))?;
    let class_name = class_caps.get(1).unwrap().as_str();
    let super_class = class_caps.get(2).unwrap().as_str();

    let package = re_package()
        .captures(src)
        .and_then(|c| c.get(1))
        .map(|m| m.as_str())
        .unwrap_or("mage.cards");
    let fqcn = format!("{package}.{class_name}");

    let ctor = extract_constructor_body(src, class_name);

    // Layout from superclass
    let layout = match super_class {
        "TransformingDoubleFacedCard" => CardLayout::Transform,
        "ModalDoubleFacedCard" => CardLayout::ModalDfc,
        "SplitCard" => CardLayout::Split,
        "AdventureCard" => CardLayout::Adventure,
        "OmenCard" => CardLayout::Omen,
        "PrepareCard" => CardLayout::Prepare,
        "RoomCard" => CardLayout::Room,
        "LevelerCard" => CardLayout::Leveler,
        "MeldCard" => CardLayout::Meld,
        "VengeanceCard" => CardLayout::Vengeance,
        _ => CardLayout::Normal,
    };

    // Card types
    let mut card_types: Vec<CardType> = Vec::new();
    if super_class == "BasicLand" {
        card_types.push(CardType::Land);
    } else if layout == CardLayout::Room {
        card_types.push(CardType::Enchantment);
    } else if let Some(first_arr) = re_card_types_arr().captures(ctor) {
        for m in re_card_type_enum().captures_iter(&first_arr[1]) {
            if let Some(ct) = CardType::from_java_enum(&m[1]) {
                if !card_types.contains(&ct) {
                    card_types.push(ct);
                }
            }
        }
    }
    // Fallback: scan constructor for CardType enums if super(...) wrapped across unusual syntax
    if card_types.is_empty() {
        for m in re_card_type_enum().captures_iter(ctor) {
            if let Some(ct) = CardType::from_java_enum(&m[1]) {
                if !card_types.contains(&ct) {
                    card_types.push(ct);
                }
            }
        }
    }
    if card_types.is_empty() {
        return Err(ParseError::NoCardTypes(path_str));
    }

    // Supertypes
    let mut supertypes: Vec<SuperType> = Vec::new();
    if super_class == "BasicLand" {
        supertypes.push(SuperType::Basic);
    }
    for m in re_supertype_enum().captures_iter(ctor) {
        // Ignore references inside static filters if clearly filter predicates
        if let Some(st) = SuperType::from_java_enum(&m[1]) {
            if !supertypes.contains(&st) {
                supertypes.push(st);
            }
        }
    }

    // Subtypes (extract from `this.subtype.add(...)` or super(...) SubType[] array)
    let mut subtypes: Vec<String> = Vec::new();
    if super_class == "BasicLand" {
        subtypes.push(class_name.to_string());
    } else if layout == CardLayout::Room {
        subtypes.push("Room".into());
    } else {
        for line in ctor.lines() {
            let trimmed = line.trim();
            if trimmed.contains("subtype.add")
                || trimmed.contains("new SubType[]")
                || trimmed.contains("getLeftHalfCard().subtype")
            {
                for m in re_subtype_add().captures_iter(trimmed) {
                    let formatted = format_subtype(&m[1]);
                    if !subtypes.contains(&formatted) {
                        subtypes.push(formatted);
                    }
                }
            }
        }
    }

    // Mana cost
    let mut mana_cost = String::new();
    if super_class != "BasicLand" {
        if let Some(cap) = re_quoted_mana_cost_after_types().captures(ctor) {
            if let Some(m) = cap.get(1) {
                let candidate = m.as_str().trim();
                if parse_mana_cost(candidate).is_ok() {
                    mana_cost = candidate.to_string();
                }
            }
        } else if layout == CardLayout::Room {
            let costs: Vec<String> = re_mana_literal()
                .captures_iter(ctor)
                .take(2)
                .map(|c| c[1].to_string())
                .collect();
            if let Some(first) = costs.first() {
                mana_cost = first.clone();
            }
        }
    }

    let cmc = compute_cmc(&mana_cost);
    let keywords = extract_keywords(ctor, src);
    let has_devoid = keywords.iter().any(|k| k.eq_ignore_ascii_case("Devoid"));

    // Colors: derived from mana cost + explicit color indicator (`this.color.setBlue(true)` etc.)
    let mut raw_colors = if has_devoid {
        Vec::new()
    } else {
        derive_colors_from_mana_cost(&mana_cost)
    };
    for cap in re_color_set().captures_iter(ctor) {
        if let Some(c) = Color::from_str_loose(&cap[1]) {
            raw_colors.push(c);
        }
    }
    let colors = normalize_colors(raw_colors);

    // Power / Toughness
    let (mut power, mut toughness) = (None, None);
    if let Some(cap) = re_power_toughness_mageint().captures(ctor) {
        power = Some(clean_stat(&cap[1]));
        toughness = Some(clean_stat(&cap[2]));
    } else if let Some(cap) = re_set_pt().captures(ctor) {
        power = Some(clean_stat(&cap[1]));
        toughness = Some(clean_stat(&cap[2]));
    } else if card_types.contains(&CardType::Creature) {
        // Some creatures set only one or use dynamic P/T
        power = Some("*".into());
        toughness = Some("*".into());
    }

    // Loyalty / Defense
    let loyalty = re_loyalty()
        .captures(ctor)
        .map(|c| clean_stat(&c[1]));
    let defense = re_defense()
        .captures(ctor)
        .map(|c| clean_stat(&c[1]));

    // Abilities & rules text
    let (abilities, recognized_effect) = extract_abilities(ctor, &card_types);
    let mut rules_text = extract_rules_text(ctor);
    if super_class == "BasicLand" && rules_text.is_empty() {
        let sym = match class_name {
            "Plains" => "{W}",
            "Island" => "{U}",
            "Swamp" => "{B}",
            "Mountain" => "{R}",
            "Forest" => "{G}",
            _ => "{C}",
        };
        rules_text = format!("({{T}}: Add {sym}.)");
    }

    // Color identity: colors + mana symbols in rules text / mana abilities
    let mut id_colors = colors.clone();
    for ab in &abilities {
        if let AbilitySpec::Mana { produces, .. } = ab {
            id_colors.extend(derive_colors_from_mana_cost(produces));
        }
    }
    for cap in re_mana_literal().captures_iter(&rules_text) {
        id_colors.extend(derive_colors_from_mana_cost(&cap[1]));
    }
    let color_identity = normalize_colors(id_colors);

    // Secondary face for non-normal layouts
    let secondary_face = if layout != CardLayout::Normal && layout != CardLayout::Leveler && layout != CardLayout::Meld {
        let second_name = re_second_face_name()
            .captures(ctor)
            .map(|c| c[1].to_string())
            .unwrap_or_else(|| format!("{class_name} (Back)"));
        Some(Box::new(CardFace {
            name: second_name,
            ..Default::default()
        }))
    } else {
        None
    };

    // Lookup display name & set printings from SetsIndex
    let (name, set_code, collector_number, rarity, printings) =
        if let Some(info) = sets_index.by_class.get(&fqcn) {
            let first = info.printings.first();
            (
                info.display_name.clone(),
                first.map(|p| p.set_code.clone()).unwrap_or_else(|| "XMAGE".into()),
                first.map(|p| p.collector_number.clone()).unwrap_or_default(),
                first.map(|p| p.rarity).unwrap_or(Rarity::Common),
                info.printings.clone(),
            )
        } else {
            (
                camel_to_display_name(class_name),
                "XMAGE".into(),
                String::new(),
                if super_class == "BasicLand" {
                    Rarity::Land
                } else {
                    Rarity::Common
                },
                Vec::new(),
            )
        };

    // Tier classification
    let has_custom_java = re_custom_class().is_match(src);
    let has_non_mana_ability = abilities
        .iter()
        .any(|a| !matches!(a, AbilitySpec::Mana { .. }));
    let ctor_has_other_add_ability = ctor.contains("addAbility(") || ctor.contains("getSpellAbility()");

    let tier = if super_class == "BasicLand"
        || (!has_custom_java && !has_non_mana_ability && layout == CardLayout::Normal && {
            // Pure vanilla, French-vanilla (keywords only), or basic mana dork/rock
            !ctor_has_other_add_ability || !keywords.is_empty() || !abilities.is_empty()
        } && !card_types.contains(&CardType::Instant) && !card_types.contains(&CardType::Sorcery))
    {
        MigrationTier::Tier1
    } else if !has_custom_java && (recognized_effect || !abilities.is_empty()) {
        MigrationTier::Tier2
    } else {
        MigrationTier::Tier3
    };

    let java_snippet = if tier == MigrationTier::Tier3 {
        Some(build_java_snippet(src, ctor))
    } else {
        None
    };

    Ok(CardDefinition {
        id: slug_from_class_name(class_name),
        name,
        set_code,
        collector_number,
        rarity,
        mana_cost,
        cmc,
        colors,
        color_identity,
        supertypes,
        card_types,
        subtypes,
        power,
        toughness,
        loyalty,
        defense,
        layout,
        keywords,
        abilities,
        rules_text,
        secondary_face,
        scripts: None,
        tier,
        java_class: Some(fqcn),
        java_snippet,
        printings,
    })
}
