//! Bridge converting `mage-dsl` `CardDefinition`s into executable `mage-core` `CardDef` blueprints
//! and registering them into a live `mage_core::GameState`.

use crate::catalog::CardPool;
use crate::mana::{parse_mana_cost, ManaSymbol as DslManaSymbol};
use crate::schema::{
    AbilitySpec, CardDefinition, CardType, Color, CostSpec, DurationSpec, EffectSpec, SuperType,
    TargetSpec, TriggerCondition, ValueExpr,
};
use mage_core::{
    ActivatedAbilityDef, CardDef, CardDefId, CardType as CoreCardType, Color as CoreColor,
    ContinuousEffectKind, ContinuousTarget, ControllerFilter, Cost as CoreCost,
    CounterType as CoreCounterType, Duration as CoreDuration, EffectSpec as CoreEffectSpec,
    EffectTarget, GameState, Keyword as CoreKeyword, ManaColor as CoreManaColor,
    ManaCost as CoreManaCost, ManaPool as CoreManaPool, ObjectFilter, PlayerTarget,
    ReplacementEffectDef, ReplacementEffectKind, StaticAbilityDef, SubType as CoreSubType,
    SuperType as CoreSuperType, TargetFilter, TargetSpec as CoreTargetSpec, Timing, TokenSpec,
    TriggerCondition as CoreTriggerCondition, TriggeredAbilityDef, ValueSpec, Zone,
};

fn map_colors(colors: &[Color]) -> CoreColor {
    let mut out = CoreColor::COLORLESS;
    for c in colors {
        out |= match c {
            Color::W => CoreColor::WHITE,
            Color::U => CoreColor::BLUE,
            Color::B => CoreColor::BLACK,
            Color::R => CoreColor::RED,
            Color::G => CoreColor::GREEN,
        };
    }
    out
}

fn map_card_types(types: &[CardType]) -> CoreCardType {
    let mut out = CoreCardType::empty();
    for t in types {
        if let Some(ct) = CoreCardType::parse_name(t.as_str()) {
            out |= ct;
        }
    }
    out
}

fn map_supertypes(types: &[SuperType]) -> CoreSuperType {
    let mut out = CoreSuperType::empty();
    for t in types {
        if let Some(st) = CoreSuperType::parse_name(t.as_str()) {
            out |= st;
        }
    }
    out
}

fn map_duration(d: &DurationSpec) -> CoreDuration {
    match d {
        DurationSpec::OneShot => CoreDuration::OneUse,
        DurationSpec::EndOfTurn => CoreDuration::UntilEndOfTurn,
        DurationSpec::WhileOnBattlefield => CoreDuration::WhileOnBattlefield,
        DurationSpec::UntilYourNextTurn => CoreDuration::UntilYourNextTurn,
        DurationSpec::EndOfCombat => CoreDuration::UntilEndOfCombat,
        DurationSpec::UntilSourceLeaves => CoreDuration::UntilSourceLeavesBattlefield,
        DurationSpec::EndOfGame => CoreDuration::EndOfGame,
        DurationSpec::Custom(_) => CoreDuration::UntilEndOfTurn,
    }
}

fn map_value(v: &ValueExpr) -> ValueSpec {
    match v {
        ValueExpr::Fixed(n) => ValueSpec::Fixed(*n),
        ValueExpr::Symbolic(s) if s.eq_ignore_ascii_case("X") => ValueSpec::X,
        ValueExpr::Symbolic(_) => ValueSpec::Fixed(1),
    }
}

fn map_counter(name: &str) -> CoreCounterType {
    match name.trim().to_ascii_lowercase().as_str() {
        "+1/+1" | "p1p1" => CoreCounterType::PlusOnePlusOne,
        "-1/-1" | "m1m1" => CoreCounterType::MinusOneMinusOne,
        "loyalty" => CoreCounterType::Loyalty,
        "poison" => CoreCounterType::Poison,
        "charge" => CoreCounterType::Charge,
        "energy" => CoreCounterType::Energy,
        "time" => CoreCounterType::Time,
        "shield" => CoreCounterType::Shield,
        "stun" => CoreCounterType::Stun,
        "finality" => CoreCounterType::Finality,
        other => CoreCounterType::Custom(other.to_string()),
    }
}

fn parse_mana_pool_production(produces: &str) -> CoreManaPool {
    let mut pool = CoreManaPool::default();
    let trimmed = produces.trim();
    if trimmed.eq_ignore_ascii_case("{ANY}") || trimmed.eq_ignore_ascii_case("ANY") {
        // Default single colorless/any fallback (choice handled by UI/TapForMana color param)
        pool.add(CoreManaColor::Colorless, 1);
        return pool;
    }
    if let Ok(syms) = parse_mana_cost(trimmed) {
        for sym in syms {
            match sym {
                DslManaSymbol::White => pool.add(CoreManaColor::White, 1),
                DslManaSymbol::Blue => pool.add(CoreManaColor::Blue, 1),
                DslManaSymbol::Black => pool.add(CoreManaColor::Black, 1),
                DslManaSymbol::Red => pool.add(CoreManaColor::Red, 1),
                DslManaSymbol::Green => pool.add(CoreManaColor::Green, 1),
                DslManaSymbol::Colorless | DslManaSymbol::Snow => {
                    pool.add(CoreManaColor::Colorless, 1)
                }
                DslManaSymbol::Generic(n) => pool.add(CoreManaColor::Colorless, n),
                DslManaSymbol::Hybrid(cs) => {
                    if let Some(first) = cs.first() {
                        pool.add(dsl_color_to_mana(*first), 1);
                    }
                }
                _ => pool.add(CoreManaColor::Colorless, 1),
            }
        }
    }
    pool
}

fn dsl_color_to_mana(c: Color) -> CoreManaColor {
    match c {
        Color::W => CoreManaColor::White,
        Color::U => CoreManaColor::Blue,
        Color::B => CoreManaColor::Black,
        Color::R => CoreManaColor::Red,
        Color::G => CoreManaColor::Green,
    }
}

fn map_target_spec(spec: &TargetSpec) -> Option<CoreTargetSpec> {
    let (filter, prompt) = match spec {
        TargetSpec::None
        | TargetSpec::SelfSource
        | TargetSpec::Controller
        | TargetSpec::EachOpponent
        | TargetSpec::EachPlayer
        | TargetSpec::AttachedPermanent => return None,
        TargetSpec::AnyTarget => (TargetFilter::AnyTarget, "Choose any target"),
        TargetSpec::Creature => (TargetFilter::Object(ObjectFilter::creature()), "Choose target creature"),
        TargetSpec::ControlledCreature => (
            TargetFilter::Object(ObjectFilter::creature().with_controller(ControllerFilter::You)),
            "Choose target creature you control",
        ),
        TargetSpec::OpponentsCreature => (
            TargetFilter::Object(
                ObjectFilter::creature().with_controller(ControllerFilter::Opponent),
            ),
            "Choose target creature an opponent controls",
        ),
        TargetSpec::Player => (TargetFilter::Player(ControllerFilter::Any), "Choose target player"),
        TargetSpec::Opponent => (
            TargetFilter::Player(ControllerFilter::Opponent),
            "Choose target opponent",
        ),
        TargetSpec::Permanent => (
            TargetFilter::Object(ObjectFilter::permanent()),
            "Choose target permanent",
        ),
        TargetSpec::NonlandPermanent => (
            TargetFilter::Object(ObjectFilter::nonland_permanent()),
            "Choose target nonland permanent",
        ),
        TargetSpec::Spell => (TargetFilter::Spell(ObjectFilter::spell()), "Choose target spell"),
        TargetSpec::Artifact => (
            TargetFilter::Object(ObjectFilter::artifact()),
            "Choose target artifact",
        ),
        TargetSpec::Enchantment => (
            TargetFilter::Object(ObjectFilter::enchantment()),
            "Choose target enchantment",
        ),
        TargetSpec::ArtifactOrEnchantment => {
            let mut f = ObjectFilter::permanent();
            f.any_card_types = CoreCardType::ARTIFACT | CoreCardType::ENCHANTMENT;
            (TargetFilter::Object(f), "Choose target artifact or enchantment")
        }
        TargetSpec::Land => (TargetFilter::Object(ObjectFilter::land()), "Choose target land"),
        TargetSpec::Planeswalker => (
            TargetFilter::Object(ObjectFilter::planeswalker()),
            "Choose target planeswalker",
        ),
        TargetSpec::CreatureOrPlaneswalker => {
            let mut f = ObjectFilter::permanent();
            f.any_card_types = CoreCardType::CREATURE | CoreCardType::PLANESWALKER;
            (TargetFilter::Object(f), "Choose target creature or planeswalker")
        }
        TargetSpec::PlayerOrPlaneswalker => (
            TargetFilter::AnyTarget,
            "Choose target player or planeswalker",
        ),
        TargetSpec::CardInYourGraveyard => (
            TargetFilter::Object(
                ObjectFilter::card_in_zone(Zone::Graveyard)
                    .with_controller(ControllerFilter::You),
            ),
            "Choose target card in your graveyard",
        ),
        TargetSpec::CardInGraveyard => (
            TargetFilter::Object(ObjectFilter::card_in_zone(Zone::Graveyard)),
            "Choose target card in a graveyard",
        ),
        TargetSpec::CardInHand => (
            TargetFilter::Object(ObjectFilter::card_in_zone(Zone::Hand)),
            "Choose target card in hand",
        ),
        TargetSpec::CardInLibrary => (
            TargetFilter::Object(ObjectFilter::card_in_zone(Zone::Library)),
            "Choose target card in library",
        ),
        TargetSpec::Custom(desc) => (TargetFilter::Object(ObjectFilter::permanent()), desc.as_str()),
    };

    Some(CoreTargetSpec {
        filter,
        min: 1,
        max: 1,
        prompt: prompt.to_string(),
    })
}

fn map_effect_target(t: &TargetSpec) -> EffectTarget {
    match t {
        TargetSpec::SelfSource => EffectTarget::Source,
        TargetSpec::Controller => EffectTarget::Controller,
        TargetSpec::EachOpponent => EffectTarget::EachOpponent,
        TargetSpec::EachPlayer => EffectTarget::EachPlayer,
        _ => EffectTarget::FirstTarget,
    }
}

fn map_player_target(t: &TargetSpec) -> PlayerTarget {
    match t {
        TargetSpec::Controller | TargetSpec::None | TargetSpec::SelfSource => {
            PlayerTarget::Controller
        }
        TargetSpec::EachOpponent => PlayerTarget::EachOpponent,
        TargetSpec::EachPlayer => PlayerTarget::EachPlayer,
        TargetSpec::Player | TargetSpec::Opponent => PlayerTarget::TargetPlayer(0),
        _ => PlayerTarget::Controller,
    }
}

fn map_costs(costs: &[CostSpec]) -> CoreCost {
    let mut mapped = Vec::new();
    for c in costs {
        match c {
            CostSpec::Tap => mapped.push(CoreCost::Tap),
            CostSpec::Mana { cost } => {
                if let Ok(mc) = CoreManaCost::parse(cost) {
                    mapped.push(CoreCost::Mana(mc));
                }
            }
            CostSpec::SacrificeSelf => mapped.push(CoreCost::SacrificeSelf),
            CostSpec::Sacrifice { .. } => mapped.push(CoreCost::Sacrifice(ObjectFilter::creature())),
            CostSpec::PayLife { amount } => mapped.push(CoreCost::PayLife(*amount as i32)),
            CostSpec::Discard { count } => mapped.push(CoreCost::Discard(*count as usize)),
            CostSpec::RemoveCounter { counter, count } => {
                mapped.push(CoreCost::RemoveCounters(map_counter(counter), *count))
            }
            CostSpec::Loyalty { delta } => mapped.push(CoreCost::LoyaltyDelta(*delta)),
            CostSpec::Untap | CostSpec::ExileSelf | CostSpec::Custom { .. } => {}
        }
    }
    match mapped.len() {
        0 => CoreCost::None,
        1 => mapped.into_iter().next().unwrap(),
        _ => CoreCost::Composite(mapped),
    }
}

fn map_filter_name(filter: &str) -> ObjectFilter {
    match filter.trim().to_ascii_lowercase().as_str() {
        "basic_land" => ObjectFilter::any()
            .with_card_type(CoreCardType::LAND)
            .with_supertype(CoreSuperType::BASIC),
        "land" => ObjectFilter::land(),
        "creatures" | "creature" => ObjectFilter::creature(),
        "artifact" => ObjectFilter::artifact(),
        "enchantment" => ObjectFilter::enchantment(),
        _ => ObjectFilter::any(),
    }
}

fn map_effect(eff: &EffectSpec) -> Option<CoreEffectSpec> {
    Some(match eff {
        EffectSpec::Damage { amount, target } => CoreEffectSpec::DealDamage {
            amount: map_value(amount),
            target: map_effect_target(target),
        },
        EffectSpec::Destroy {
            target,
            no_regenerate,
        } => CoreEffectSpec::Destroy {
            target: map_effect_target(target),
            can_regenerate: !*no_regenerate,
        },
        EffectSpec::DestroyAll { filter } => CoreEffectSpec::DestroyAll {
            filter: map_filter_name(filter),
            can_regenerate: false,
        },
        EffectSpec::Exile { target } => CoreEffectSpec::Exile {
            target: map_effect_target(target),
        },
        EffectSpec::CounterSpell { target } => CoreEffectSpec::CounterSpell {
            target: map_effect_target(target),
        },
        EffectSpec::DrawCards { count, target } => CoreEffectSpec::DrawCards {
            count: map_value(count),
            player: map_player_target(target),
        },
        EffectSpec::DiscardCards { count, target } => {
            let n = match count {
                ValueExpr::Fixed(v) if *v > 0 => *v as u32,
                _ => 1,
            };
            CoreEffectSpec::DiscardCards {
                count: n,
                player: map_player_target(target),
            }
        }
        EffectSpec::GainLife { amount, target } => CoreEffectSpec::GainLife {
            amount: map_value(amount),
            player: map_player_target(target),
        },
        EffectSpec::LoseLife { amount, target } => CoreEffectSpec::LoseLife {
            amount: map_value(amount),
            player: map_player_target(target),
        },
        EffectSpec::Boost {
            power,
            toughness,
            duration,
            target,
        } => CoreEffectSpec::Pump {
            target: map_effect_target(target),
            power: *power,
            toughness: *toughness,
            duration: map_duration(duration),
        },
        EffectSpec::GrantKeyword {
            keyword,
            duration,
            target,
        } => CoreEffectSpec::GrantKeyword {
            target: map_effect_target(target),
            keyword: CoreKeyword::from_name(keyword),
            duration: map_duration(duration),
        },
        EffectSpec::AddMana { mana } => CoreEffectSpec::AddMana {
            mana: parse_mana_pool_production(mana),
        },
        EffectSpec::CreateToken {
            name,
            power,
            toughness,
            colors,
            card_types,
            subtypes,
            keywords,
            count,
        } => CoreEffectSpec::CreateToken {
            token: TokenSpec {
                name: name.clone(),
                colors: map_colors(colors),
                card_types: if card_types.is_empty() {
                    CoreCardType::CREATURE
                } else {
                    map_card_types(card_types)
                },
                subtypes: subtypes.iter().map(CoreSubType::new).collect(),
                power: Some(*power),
                toughness: Some(*toughness),
                keywords: keywords.iter().map(|k| CoreKeyword::from_name(k)).collect(),
            },
            count: *count,
            tapped_and_attacking: false,
        },
        EffectSpec::AddCounters {
            counter,
            count,
            target,
        } => CoreEffectSpec::AddCounters {
            target: map_effect_target(target),
            counter: map_counter(counter),
            count: *count,
        },
        EffectSpec::ReturnToHand { target } => CoreEffectSpec::ReturnToHand {
            target: map_effect_target(target),
        },
        EffectSpec::ReturnFromGraveyard {
            target,
            destination,
        } => {
            if destination.eq_ignore_ascii_case("battlefield") {
                CoreEffectSpec::ReturnToBattlefield {
                    target: map_effect_target(target),
                    tapped: false,
                }
            } else {
                CoreEffectSpec::ReturnToHand {
                    target: map_effect_target(target),
                }
            }
        }
        EffectSpec::Tap { target } => CoreEffectSpec::Tap {
            target: map_effect_target(target),
        },
        EffectSpec::Untap { target } => CoreEffectSpec::Untap {
            target: map_effect_target(target),
        },
        EffectSpec::Scry { count } => CoreEffectSpec::Scry { count: *count },
        EffectSpec::Mill { count, target } => CoreEffectSpec::Mill {
            count: *count,
            player: map_player_target(target),
        },
        EffectSpec::SearchLibrary {
            filter,
            destination,
            tapped,
        } => {
            let f = map_filter_name(filter);
            if destination.eq_ignore_ascii_case("battlefield") {
                CoreEffectSpec::SearchLibraryToBattlefield {
                    filter: f,
                    tapped: *tapped,
                }
            } else {
                CoreEffectSpec::SearchLibraryToHand { filter: f }
            }
        }
        EffectSpec::Script { hook } => CoreEffectSpec::CustomScript {
            hook: hook.clone(),
            args: Vec::new(),
        },
        EffectSpec::Attach { .. }
        | EffectSpec::CantAttackOrBlock { .. }
        | EffectSpec::PreventCombatDamage { .. }
        | EffectSpec::GainControl { .. }
        | EffectSpec::RawJava { .. } => return None,
    })
}

fn map_trigger(cond: &TriggerCondition) -> CoreTriggerCondition {
    match cond {
        TriggerCondition::EntersBattlefield => CoreTriggerCondition::EntersBattlefield {
            filter: ObjectFilter::any(),
            self_only: true,
        },
        TriggerCondition::LeavesBattlefield => CoreTriggerCondition::LeavesBattlefield {
            filter: ObjectFilter::any(),
            self_only: true,
        },
        TriggerCondition::Dies => CoreTriggerCondition::Dies {
            filter: ObjectFilter::any(),
            self_only: true,
        },
        TriggerCondition::Attacks => CoreTriggerCondition::Attacks { self_only: true },
        TriggerCondition::DealsCombatDamageToPlayer => {
            CoreTriggerCondition::DealsCombatDamageToPlayer { self_only: true }
        }
        TriggerCondition::BeginningOfUpkeep => CoreTriggerCondition::BeginningOfUpkeep {
            controller: ControllerFilter::You,
        },
        TriggerCondition::BeginningOfEndStep => CoreTriggerCondition::BeginningOfEndStep {
            controller: ControllerFilter::You,
        },
        TriggerCondition::SpellCast => CoreTriggerCondition::CastSpell {
            filter: ObjectFilter::any(),
            controller: ControllerFilter::You,
        },
        TriggerCondition::Landfall => CoreTriggerCondition::Landfall,
        TriggerCondition::LifeGain => CoreTriggerCondition::GainLife {
            controller: ControllerFilter::You,
        },
        TriggerCondition::Blocks
        | TriggerCondition::BeginningOfCombat
        | TriggerCondition::BecomesTarget
        | TriggerCondition::Custom(_) => CoreTriggerCondition::EntersBattlefield {
            filter: ObjectFilter::any(),
            self_only: true,
        },
    }
}

/// Convert a `mage-dsl` `CardDefinition` into an executable `mage-core` `CardDef`.
pub fn to_core_card_def(def: &CardDefinition) -> CardDef {
    let mana_cost = CoreManaCost::parse(&def.mana_cost).unwrap_or_else(|_| CoreManaCost::zero());
    let derived_colors = mana_cost.colors();
    let explicit_colors = map_colors(&def.colors);
    let color_override = if explicit_colors != derived_colors || def.is_land() {
        Some(explicit_colors)
    } else {
        None
    };

    let mut spell_targets = Vec::new();
    let mut spell_effects = Vec::new();
    let mut activated_abilities = Vec::new();
    let mut triggered_abilities = Vec::new();
    let mut static_abilities = Vec::new();
    let mut replacement_effects = Vec::new();

    if def.has_keyword("Enters tapped") {
        replacement_effects.push(ReplacementEffectDef {
            kind: ReplacementEffectKind::EntersTapped,
            description: format!("{} enters the battlefield tapped.", def.name),
        });
    }

    for ab in &def.abilities {
        match ab {
            AbilitySpec::Spell {
                targets,
                effects,
                modes,
                ..
            } => {
                for t in targets {
                    if let Some(ct) = map_target_spec(t) {
                        spell_targets.push(ct);
                    }
                }
                for e in effects {
                    if let Some(ce) = map_effect(e) {
                        spell_effects.push(ce);
                    }
                }
                if spell_effects.is_empty() {
                    if let Some(first_mode) = modes.first() {
                        for t in &first_mode.targets {
                            if let Some(ct) = map_target_spec(t) {
                                spell_targets.push(ct);
                            }
                        }
                        for e in &first_mode.effects {
                            if let Some(ce) = map_effect(e) {
                                spell_effects.push(ce);
                            }
                        }
                    }
                }
            }
            AbilitySpec::Mana { costs, produces } => {
                let pool = parse_mana_pool_production(produces);
                activated_abilities.push(ActivatedAbilityDef {
                    cost: map_costs(costs),
                    timing: Timing::ManaAbility,
                    targets: Vec::new(),
                    effects: vec![CoreEffectSpec::AddMana { mana: pool }],
                    description: format!("{{T}}: Add {produces}."),
                    is_mana_ability: true,
                });
            }
            AbilitySpec::Activated {
                costs,
                targets,
                effects,
                sorcery_only,
            } => {
                activated_abilities.push(ActivatedAbilityDef {
                    cost: map_costs(costs),
                    timing: if *sorcery_only {
                        Timing::Sorcery
                    } else {
                        Timing::Instant
                    },
                    targets: targets.iter().filter_map(map_target_spec).collect(),
                    effects: effects.iter().filter_map(map_effect).collect(),
                    description: def.rules_text.clone(),
                    is_mana_ability: false,
                });
            }
            AbilitySpec::Triggered {
                trigger,
                targets,
                effects,
                optional,
            } => {
                triggered_abilities.push(TriggeredAbilityDef {
                    condition: map_trigger(trigger),
                    targets: targets.iter().filter_map(map_target_spec).collect(),
                    effects: effects.iter().filter_map(map_effect).collect(),
                    description: def.rules_text.clone(),
                    optional: *optional,
                });
            }
            AbilitySpec::Static {
                effects,
                description,
            } => {
                for eff in effects {
                    match eff {
                        EffectSpec::Boost {
                            power,
                            toughness,
                            target,
                            ..
                        } => {
                            let ctarget = match target {
                                TargetSpec::ControlledCreature => ContinuousTarget::Filter(
                                    ObjectFilter::creature().with_controller(ControllerFilter::You),
                                ),
                                TargetSpec::AttachedPermanent => ContinuousTarget::AttachedPermanent,
                                TargetSpec::SelfSource => ContinuousTarget::Source,
                                _ => ContinuousTarget::Filter(ObjectFilter::creature()),
                            };
                            static_abilities.push(StaticAbilityDef {
                                kind: ContinuousEffectKind::ModifyPt {
                                    power: *power,
                                    toughness: *toughness,
                                },
                                target: ctarget,
                                description: description.clone(),
                                dependency_group: None,
                                depends_on: None,
                            });
                        }
                        EffectSpec::GrantKeyword {
                            keyword, target, ..
                        } => {
                            let ctarget = match target {
                                TargetSpec::ControlledCreature => ContinuousTarget::Filter(
                                    ObjectFilter::creature().with_controller(ControllerFilter::You),
                                ),
                                TargetSpec::AttachedPermanent => ContinuousTarget::AttachedPermanent,
                                _ => ContinuousTarget::Source,
                            };
                            static_abilities.push(StaticAbilityDef {
                                kind: ContinuousEffectKind::AddKeyword(CoreKeyword::from_name(
                                    keyword,
                                )),
                                target: ctarget,
                                description: description.clone(),
                                dependency_group: None,
                                depends_on: None,
                            });
                        }
                        _ => {}
                    }
                }
            }
            AbilitySpec::Loyalty {
                cost,
                targets,
                effects,
            } => {
                activated_abilities.push(ActivatedAbilityDef {
                    cost: CoreCost::LoyaltyDelta(*cost),
                    timing: Timing::Sorcery,
                    targets: targets.iter().filter_map(map_target_spec).collect(),
                    effects: effects.iter().filter_map(map_effect).collect(),
                    description: format!("{cost:+}: Loyalty ability"),
                    is_mana_ability: false,
                });
            }
            AbilitySpec::Replacement { .. } => {}
        }
    }

    CardDef {
        name: def.name.clone(),
        mana_cost,
        color_override,
        card_types: map_card_types(&def.card_types),
        supertypes: map_supertypes(&def.supertypes),
        subtypes: def.subtypes.iter().map(CoreSubType::new).collect(),
        power: def.power_i32(),
        toughness: def.toughness_i32(),
        loyalty: def.loyalty_i32(),
        keywords: def
            .keywords
            .iter()
            .filter(|k| !k.eq_ignore_ascii_case("Enters tapped"))
            .map(|k| CoreKeyword::from_name(k))
            .collect(),
        rules_text: def.rules_text.clone(),
        set_code: if def.set_code.is_empty() {
            None
        } else {
            Some(def.set_code.clone())
        },
        spell_targets,
        spell_effects,
        activated_abilities,
        triggered_abilities,
        static_abilities,
        replacement_effects,
    }
}

/// Convert and register a single `CardDefinition` into a `mage_core::GameState`.
pub fn register_card_in_game(def: &CardDefinition, state: &mut GameState) -> CardDefId {
    state.register_card_def(to_core_card_def(def))
}

/// Register every card in a `CardPool` into a `mage_core::GameState`.
pub fn register_pool_in_game(pool: &CardPool, state: &mut GameState) -> usize {
    let mut count = 0;
    for card in pool.all() {
        state.register_card_def(to_core_card_def(card));
        count += 1;
    }
    count
}

/// Register only the named cards (e.g. from two decklists) from a `CardPool` into a `GameState`.
pub fn register_deck_cards_in_game<'a>(
    pool: &CardPool,
    names: impl IntoIterator<Item = &'a str>,
    state: &mut GameState,
) -> Vec<String> {
    let mut missing = Vec::new();
    for name in names {
        if state.card_def_by_name(name).is_some() {
            continue;
        }
        if let Some(def) = pool.get_by_name(name) {
            state.register_card_def(to_core_card_def(def));
        } else {
            missing.push(name.to_string());
        }
    }
    missing
}
