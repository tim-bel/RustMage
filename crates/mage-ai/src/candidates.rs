//! Candidate legal `GameAction` generator for AI search and rollouts.

use crate::evaluator::hand_card_value;
use mage_core::{
    legal_targets, CardType, ChoiceKind, ChoiceResponse, EffectSpec, GameAction, GameState,
    Keyword, ManaColor, ObjectChoiceReason, ObjectId, PlayerId, TargetId,
};

/// Generates a pruned, high-quality list of legal `GameAction`s for `player_id`
/// given the current `state.pending_choice`.
pub fn generate_candidate_actions(state: &GameState, player_id: PlayerId) -> Vec<GameAction> {
    if state.game_over {
        return Vec::new();
    }
    let Some(choice) = &state.pending_choice else {
        return Vec::new();
    };
    if choice.player_id != player_id {
        return Vec::new();
    }

    match &choice.kind {
        ChoiceKind::Priority => generate_priority_actions(state, player_id),
        ChoiceKind::Mulligan {
            mulligan_count,
            cards_to_bottom,
        } => vec![choose_mulligan_action(
            state,
            player_id,
            choice.id,
            *mulligan_count,
            *cards_to_bottom,
        )],
        ChoiceKind::DeclareAttackers {
            eligible_attackers,
            valid_defenders,
        } => generate_attacker_candidates(state, player_id, eligible_attackers, valid_defenders),
        ChoiceKind::DeclareBlockers {
            eligible_blockers,
            attackers,
        } => generate_blocker_candidates(state, player_id, eligible_blockers, attackers),
        ChoiceKind::ChooseTargets {
            min,
            max,
            valid_targets,
            ..
        } => {
            let mut picked = Vec::new();
            let target_count = (*min).max(1).min(*max).min(valid_targets.len());
            // Prefer opponent targets first, then own permanents
            let mut sorted = valid_targets.clone();
            sorted.sort_by_key(|t| target_preference_key(state, player_id, *t, true));
            for t in sorted.into_iter().take(target_count) {
                picked.push(t);
            }
            vec![GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::Targets(picked),
            }]
        }
        ChoiceKind::ChooseObjects {
            min,
            max,
            candidates,
            reason,
            ..
        } => {
            let picked = pick_objects_for_reason(state, *min, *max, candidates, reason);
            vec![GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::Objects(picked),
            }]
        }
        ChoiceKind::ChooseYesNo { .. } => vec![
            GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::YesNo(true),
            },
            GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::YesNo(false),
            },
        ],
        ChoiceKind::ChooseOption { options, .. } => {
            let count = options.len().max(1);
            (0..count)
                .map(|i| GameAction::SubmitChoice {
                    choice_id: choice.id,
                    response: ChoiceResponse::OptionIndex(i),
                })
                .collect()
        }
        ChoiceKind::ChooseColor { .. } => {
            let preferred = preferred_color_for_player(state, player_id);
            vec![GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::Color(preferred),
            }]
        }
        ChoiceKind::ChooseNumber { min, max, .. } => {
            let val = (*max).max(*min);
            vec![GameAction::SubmitChoice {
                choice_id: choice.id,
                response: ChoiceResponse::Number(val),
            }]
        }
    }
}

fn generate_priority_actions(state: &GameState, player_id: PlayerId) -> Vec<GameAction> {
    let mut actions = Vec::new();
    let legal = state.legal_actions(player_id);

    // 1. Playing a land is strictly dominant when available during own main phase.
    let mut land_played_candidate = false;
    for la in &legal {
        if la.kind == "play_land" {
            if let Some(oid) = la.object_id {
                actions.push(GameAction::PlayLand { object_id: oid });
                land_played_candidate = true;
            }
        }
    }

    // 2. Castable spells (mana already in pool)
    for la in &legal {
        if la.kind == "cast_spell" {
            if let Some(oid) = la.object_id {
                if let Some(obj) = state.objects.get(oid) {
                    if obj.spell_targets.is_empty() {
                        actions.push(GameAction::CastSpell {
                            object_id: oid,
                            targets: Vec::new(),
                            x_value: 0,
                            mode: None,
                        });
                    } else {
                        let offensive = is_offensive_spell(&obj.spell_effects);
                        let target_combos =
                            enumerate_target_choices(state, player_id, oid, &obj.spell_targets, offensive);
                        for targets in target_combos {
                            actions.push(GameAction::CastSpell {
                                object_id: oid,
                                targets,
                                x_value: 0,
                                mode: None,
                            });
                        }
                    }
                }
            }
        }
    }

    // 3. Non-mana activated abilities
    for la in &legal {
        if la.kind == "activate_ability" {
            if let (Some(oid), Some(idx)) = (la.object_id, la.ability_index) {
                if let Some(obj) = state.objects.get(oid) {
                    if let Some(ab) = obj.effective.activated_abilities.get(idx) {
                        if ab.targets.is_empty() {
                            actions.push(GameAction::ActivateAbility {
                                object_id: oid,
                                ability_index: idx,
                                targets: Vec::new(),
                            });
                        } else {
                            let offensive = is_offensive_spell(&ab.effects);
                            let combos =
                                enumerate_target_choices(state, player_id, oid, &ab.targets, offensive);
                            for targets in combos {
                                actions.push(GameAction::ActivateAbility {
                                    object_id: oid,
                                    ability_index: idx,
                                    targets,
                                });
                            }
                        }
                    }
                }
            }
        }
    }

    // 4. Smart mana tapping: ONLY tap a mana source if the player has a spell in hand
    //    they can cast with untapped sources (and cannot already pay from mana_pool).
    let needs_mana_for_spell = has_affordable_unpaid_spell(state, player_id);
    if needs_mana_for_spell {
        // Pick up to 2 distinct mana sources (preferring colors needed by castable spells)
        let mut tap_sources: Vec<ObjectId> = legal
            .iter()
            .filter(|la| la.kind == "tap_for_mana")
            .filter_map(|la| la.object_id)
            .collect();
        tap_sources.truncate(3);
        for oid in tap_sources {
            actions.push(GameAction::TapForMana {
                object_id: oid,
                color: None,
            });
        }
    }

    // 5. Pass priority (if a land can be played on our main phase with empty stack, put Pass last)
    actions.push(GameAction::PassPriority);
    let _ = land_played_candidate;
    actions
}

fn has_affordable_unpaid_spell(state: &GameState, player_id: PlayerId) -> bool {
    let Some(player) = state.players.get(player_id) else {
        return false;
    };
    let total_avail = state.available_mana_including_sources(player_id);
    let is_sorcery = state.is_sorcery_timing(player_id);

    for &oid in &player.hand {
        let Some(obj) = state.objects.get(oid) else {
            continue;
        };
        if obj.is_land() {
            continue;
        }
        if !obj.is_instant_speed() && !is_sorcery {
            continue;
        }
        if player.mana_pool.can_pay(&obj.mana_cost, 0) {
            continue;
        }
        if !total_avail.can_pay(&obj.mana_cost, 0) {
            continue;
        }
        // Ensure required targets exist before tapping lands
        let targets_ok = obj.spell_targets.iter().all(|spec| {
            spec.min == 0 || legal_targets(state, player_id, Some(oid), spec).len() >= spec.min
        });
        if targets_ok {
            return true;
        }
    }
    false
}

fn is_offensive_spell(effects: &[EffectSpec]) -> bool {
    effects.iter().any(|e| match e {
        EffectSpec::DealDamage { .. }
        | EffectSpec::Destroy { .. }
        | EffectSpec::Exile { .. }
        | EffectSpec::ReturnToHand { .. }
        | EffectSpec::CounterSpell { .. }
        | EffectSpec::Tap { .. }
        | EffectSpec::LoseLife { .. }
        | EffectSpec::DiscardCards { .. }
        | EffectSpec::Mill { .. } => true,
        EffectSpec::Pump { power, toughness, .. } => *power < 0 || *toughness < 0,
        _ => false,
    })
}

fn enumerate_target_choices(
    state: &GameState,
    player_id: PlayerId,
    source_id: ObjectId,
    specs: &[mage_core::TargetSpec],
    offensive: bool,
) -> Vec<Vec<TargetId>> {
    if specs.is_empty() {
        return vec![Vec::new()];
    }
    let first = &specs[0];
    let mut candidates = legal_targets(state, player_id, Some(source_id), first);
    if candidates.len() < first.min {
        return Vec::new();
    }
    candidates.sort_by_key(|t| target_preference_key(state, player_id, *t, offensive));
    // Keep top 4 most relevant targets to bound branching factor.
    candidates.truncate(4);

    if specs.len() == 1 && first.min <= 1 {
        return candidates.into_iter().map(|t| vec![t]).collect();
    }

    // Fallback for multi-target spells: pick the top `min` targets per spec.
    let mut single_combo = Vec::new();
    for spec in specs {
        let mut cands = legal_targets(state, player_id, Some(source_id), spec);
        cands.sort_by_key(|t| target_preference_key(state, player_id, *t, offensive));
        let take_n = spec.min.max(1).min(spec.max).min(cands.len());
        single_combo.extend(cands.into_iter().take(take_n));
    }
    vec![single_combo]
}

fn target_preference_key(
    state: &GameState,
    player_id: PlayerId,
    target: TargetId,
    offensive: bool,
) -> (i32, i32) {
    match target {
        TargetId::Player(pid) => {
            let is_opp = pid != player_id;
            let rank = if offensive {
                if is_opp { 0 } else { 10 }
            } else if !is_opp {
                0
            } else {
                10
            };
            let life = state.players.get(pid).map(|p| p.life).unwrap_or(20);
            (rank, life)
        }
        TargetId::Object(oid) => {
            let Some(obj) = state.objects.get(oid) else {
                return (50, 0);
            };
            let is_opp = obj.effective.controller_id != player_id;
            let threat = obj.effective.power.unwrap_or(1) * 3 + obj.effective.toughness.unwrap_or(1);
            let rank = if offensive {
                if is_opp { 1 } else { 9 }
            } else if !is_opp {
                1
            } else {
                9
            };
            (rank, -threat)
        }
    }
}

fn choose_mulligan_action(
    state: &GameState,
    player_id: PlayerId,
    choice_id: u64,
    mulligan_count: u32,
    cards_to_bottom: usize,
) -> GameAction {
    let hand = state
        .players
        .get(player_id)
        .map(|p| p.hand.clone())
        .unwrap_or_default();

    let land_count = hand
        .iter()
        .filter(|&&oid| state.objects.get(oid).is_some_and(|o| o.is_land()))
        .count();

    let keep = if mulligan_count >= 2 || hand.len() <= 5 {
        true
    } else {
        (2..=5).contains(&land_count)
    };

    if !keep {
        return GameAction::SubmitChoice {
            choice_id,
            response: ChoiceResponse::Mulligan {
                keep: false,
                bottom_cards: Vec::new(),
            },
        };
    }

    // Bottom the least useful cards (excess lands if >3, otherwise highest CMC)
    let mut ranked: Vec<(ObjectId, f64)> = hand
        .into_iter()
        .map(|oid| {
            let obj = state.objects.get(oid);
            let keep_score = match obj {
                Some(o) if o.is_land() => {
                    if land_count > 4 {
                        1.0
                    } else {
                        8.0
                    }
                }
                Some(o) => 10.0 - o.mana_cost.cmc() as f64,
                None => 0.0,
            };
            (oid, keep_score)
        })
        .collect();
    ranked.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    let bottom_cards = ranked
        .into_iter()
        .take(cards_to_bottom)
        .map(|(oid, _)| oid)
        .collect();

    GameAction::SubmitChoice {
        choice_id,
        response: ChoiceResponse::Mulligan {
            keep: true,
            bottom_cards,
        },
    }
}

fn generate_attacker_candidates(
    state: &GameState,
    player_id: PlayerId,
    eligible: &[ObjectId],
    valid_defenders: &[TargetId],
) -> Vec<GameAction> {
    let mut candidates = Vec::new();
    let Some(&primary_defender) = valid_defenders.first() else {
        return vec![GameAction::DeclareAttackers {
            attackers: Vec::new(),
        }];
    };

    if eligible.is_empty() {
        return vec![GameAction::DeclareAttackers {
            attackers: Vec::new(),
        }];
    }

    // Find opponent's biggest untapped potential blocker power/toughness
    let opp_id = match primary_defender {
        TargetId::Player(pid) => Some(pid),
        TargetId::Object(oid) => state.objects.get(oid).map(|o| o.effective.controller_id),
    };
    let (max_blocker_power, has_flying_blocker) = opp_id
        .map(|pid| {
            let mut max_p = 0i32;
            let mut fly_block = false;
            for oid in state.battlefield_for_player(pid) {
                if let Some(o) = state.objects.get(oid) {
                    if o.effective.card_types.contains(CardType::CREATURE) && !o.tapped {
                        max_p = max_p.max(o.effective.power.unwrap_or(0));
                        if o.has_keyword(&Keyword::Flying) || o.has_keyword(&Keyword::Reach) {
                            fly_block = true;
                        }
                    }
                }
            }
            (max_p, fly_block)
        })
        .unwrap_or((0, false));

    // Candidate 1: Safe/favorable attackers (evasive, indestructible, vigilance, or survives biggest blocker)
    let safe_attackers: Vec<(ObjectId, TargetId)> = eligible
        .iter()
        .copied()
        .filter(|&oid| {
            let Some(o) = state.objects.get(oid) else {
                return false;
            };
            let power = o.effective.power.unwrap_or(0);
            let toughness = o.effective.toughness.unwrap_or(0);
            if power <= 0 {
                return false;
            }
            let evasive = o.has_keyword(&Keyword::Flying) && !has_flying_blocker;
            evasive
                || o.has_keyword(&Keyword::Indestructible)
                || o.has_keyword(&Keyword::Vigilance)
                || o.has_keyword(&Keyword::Deathtouch)
                || toughness > max_blocker_power
                || max_blocker_power == 0
        })
        .map(|oid| (oid, primary_defender))
        .collect();

    // Candidate 2: Alpha strike with all positive-power creatures
    let all_attackers: Vec<(ObjectId, TargetId)> = eligible
        .iter()
        .copied()
        .filter(|&oid| {
            state
                .objects
                .get(oid)
                .and_then(|o| o.effective.power)
                .unwrap_or(0)
                > 0
        })
        .map(|oid| (oid, primary_defender))
        .collect();

    if !safe_attackers.is_empty() {
        candidates.push(GameAction::DeclareAttackers {
            attackers: safe_attackers.clone(),
        });
    }
    if !all_attackers.is_empty() && all_attackers != safe_attackers {
        candidates.push(GameAction::DeclareAttackers {
            attackers: all_attackers,
        });
    }
    // Candidate 3: No attack (hold back defenders)
    candidates.push(GameAction::DeclareAttackers {
        attackers: Vec::new(),
    });

    // Candidate 4: Single best attacker if multiple eligible
    if eligible.len() > 1 {
        if let Some(&best) = eligible.iter().max_by_key(|&&oid| {
            state
                .objects
                .get(oid)
                .and_then(|o| o.effective.power)
                .unwrap_or(0)
        }) {
            let single = vec![(best, primary_defender)];
            if !candidates.iter().any(|a| {
                matches!(a, GameAction::DeclareAttackers { attackers } if attackers == &single)
            }) {
                candidates.push(GameAction::DeclareAttackers { attackers: single });
            }
        }
    }

    let _ = player_id;
    candidates
}

fn generate_blocker_candidates(
    state: &GameState,
    player_id: PlayerId,
    eligible_blockers: &[ObjectId],
    attackers: &[ObjectId],
) -> Vec<GameAction> {
    if eligible_blockers.is_empty() || attackers.is_empty() {
        return vec![GameAction::DeclareBlockers {
            blockers: Vec::new(),
        }];
    }

    let mut sorted_attackers = attackers.to_vec();
    sorted_attackers.sort_by_key(|&aid| {
        -state
            .objects
            .get(aid)
            .and_then(|o| o.effective.power)
            .unwrap_or(0)
    });

    let my_life = state.players.get(player_id).map(|p| p.life).unwrap_or(20);
    let incoming_damage: i32 = attackers
        .iter()
        .filter_map(|&aid| state.objects.get(aid).and_then(|o| o.effective.power))
        .map(|p| p.max(0))
        .sum();
    let lethal_incoming = incoming_damage >= my_life;

    // Candidate 1: Favorable trades (or chump blocks if incoming damage is lethal)
    let mut smart_blocks: Vec<(ObjectId, ObjectId)> = Vec::new();
    let mut used_blockers = Vec::new();

    for &aid in &sorted_attackers {
        let Some(att) = state.objects.get(aid) else {
            continue;
        };
        let att_p = att.effective.power.unwrap_or(0);
        let att_t = att.effective.toughness.unwrap_or(0);
        let att_flying = att.has_keyword(&Keyword::Flying);

        // Find best legal blocker for this attacker
        let best_blocker = eligible_blockers
            .iter()
            .copied()
            .filter(|bid| !used_blockers.contains(bid))
            .filter(|&bid| {
                let Some(blk) = state.objects.get(bid) else {
                    return false;
                };
                if att_flying
                    && !blk.has_keyword(&Keyword::Flying)
                    && !blk.has_keyword(&Keyword::Reach)
                {
                    return false;
                }
                let blk_p = blk.effective.power.unwrap_or(0);
                let blk_t = blk.effective.toughness.unwrap_or(0);
                let survives = blk_t > att_p || blk.has_keyword(&Keyword::Indestructible);
                let kills = blk_p >= att_t || blk.has_keyword(&Keyword::Deathtouch);
                // Block if favorable/even trade, or if we would otherwise die
                (survives && kills)
                    || (kills && att_p >= blk_p)
                    || (survives && att_p >= 2)
                    || lethal_incoming
            })
            .max_by_key(|&bid| {
                let blk = &state.objects[bid];
                let blk_p = blk.effective.power.unwrap_or(0);
                let blk_t = blk.effective.toughness.unwrap_or(0);
                let survives = i32::from(blk_t > att_p);
                let kills = i32::from(blk_p >= att_t || blk.has_keyword(&Keyword::Deathtouch));
                (survives * 10 + kills * 5, -blk_p)
            });

        if let Some(bid) = best_blocker {
            used_blockers.push(bid);
            smart_blocks.push((bid, aid));
        }
    }

    let mut candidates = Vec::new();
    if !smart_blocks.is_empty() {
        candidates.push(GameAction::DeclareBlockers {
            blockers: smart_blocks,
        });
    }
    candidates.push(GameAction::DeclareBlockers {
        blockers: Vec::new(),
    });
    candidates
}

fn pick_objects_for_reason(
    state: &GameState,
    min: usize,
    max: usize,
    candidates: &[ObjectId],
    reason: &ObjectChoiceReason,
) -> Vec<ObjectId> {
    let count = min.min(max).min(candidates.len());
    let mut ranked: Vec<(ObjectId, f64)> = candidates
        .iter()
        .copied()
        .map(|oid| (oid, hand_card_value(state, oid)))
        .collect();

    match reason {
        ObjectChoiceReason::CleanupDiscard
        | ObjectChoiceReason::DiscardEffect
        | ObjectChoiceReason::SacrificeEffect => {
            // Discard / sacrifice the lowest value objects
            ranked.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
        }
        ObjectChoiceReason::LegendRuleKeep { .. }
        | ObjectChoiceReason::ScryTop
        | ObjectChoiceReason::SearchLibraryToHand
        | ObjectChoiceReason::SearchLibraryToBattlefield { .. } => {
            // Keep / fetch the highest value objects
            ranked.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        }
    }

    ranked
        .into_iter()
        .take(count)
        .map(|(oid, _)| oid)
        .collect()
}

fn preferred_color_for_player(state: &GameState, player_id: PlayerId) -> ManaColor {
    let mut counts = [0u32; 5];
    if let Some(player) = state.players.get(player_id) {
        for &oid in &player.hand {
            if let Some(obj) = state.objects.get(oid) {
                for mc in obj.effective.colors.to_mana_colors() {
                    match mc {
                        ManaColor::White => counts[0] += 1,
                        ManaColor::Blue => counts[1] += 1,
                        ManaColor::Black => counts[2] += 1,
                        ManaColor::Red => counts[3] += 1,
                        ManaColor::Green => counts[4] += 1,
                        ManaColor::Colorless => {}
                    }
                }
            }
        }
    }
    let colors = [
        ManaColor::White,
        ManaColor::Blue,
        ManaColor::Black,
        ManaColor::Red,
        ManaColor::Green,
    ];
    counts
        .iter()
        .enumerate()
        .max_by_key(|(_, &c)| c)
        .map(|(i, _)| colors[i])
        .unwrap_or(ManaColor::Red)
}
