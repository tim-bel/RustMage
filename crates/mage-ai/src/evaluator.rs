//! Heuristic game state evaluator modeled on XMage's `GameStateEvaluator2` and
//! `ArtificialScoringSystem`.

use mage_core::{CardType, CounterType, GameState, Keyword, PlayerId};

pub const WIN_SCORE: f64 = 1_000_000.0;
pub const LOSE_SCORE: f64 = -1_000_000.0;

/// Nonlinear life score curve (0..=20) so low life is penalized steeply, matching XMage.
const LIFE_CURVE: [f64; 21] = [
    0.0, 10.0, 20.0, 30.0, 40.0, 46.0, 52.0, 58.0, 64.0, 70.0, 75.0, 79.0, 83.0, 87.0, 91.0, 94.0,
    96.0, 98.0, 99.0, 100.0, 101.0,
];

/// Evaluates `state` from `perspective`'s point of view. Higher is better.
pub fn evaluate_state(state: &GameState, perspective: PlayerId) -> f64 {
    if state.game_over {
        return match state.winner {
            Some(w) if w == perspective => WIN_SCORE,
            Some(_) => LOSE_SCORE,
            None => 0.0,
        };
    }

    let Some(me) = state.players.get(perspective) else {
        return LOSE_SCORE;
    };
    if me.has_lost {
        return LOSE_SCORE;
    }

    let my_score = evaluate_player(state, perspective);

    // Compare against the strongest living opponent (supports 2-player and multiplayer).
    let mut best_opp: Option<f64> = None;
    for &pid in &state.turn_order {
        if pid == perspective {
            continue;
        }
        if let Some(opp) = state.players.get(pid) {
            if !opp.has_lost {
                let s = evaluate_player(state, pid);
                best_opp = Some(match best_opp {
                    Some(prev) => prev.max(s),
                    None => s,
                });
            }
        }
    }

    match best_opp {
        Some(opp_score) => my_score - opp_score,
        None => WIN_SCORE,
    }
}

/// Converts an unbounded heuristic score into `[0.0, 1.0]` win probability estimate.
pub fn score_to_win_prob(score: f64) -> f64 {
    if score >= WIN_SCORE * 0.5 {
        return 1.0;
    }
    if score <= LOSE_SCORE * 0.5 {
        return 0.0;
    }
    1.0 / (1.0 + (-score / 35.0).exp())
}

fn evaluate_player(state: &GameState, pid: PlayerId) -> f64 {
    let Some(player) = state.players.get(pid) else {
        return 0.0;
    };
    if player.has_lost {
        return LOSE_SCORE * 0.5;
    }

    let mut score = life_score(player.life);

    // Poison danger curve
    if player.poison >= 10 {
        return LOSE_SCORE * 0.5;
    } else if player.poison > 0 {
        score -= (player.poison as f64).powf(1.6) * 2.5;
    }

    // Hand advantage & library safety
    score += player.hand.len() as f64 * 4.5;
    if player.library.len() < 5 {
        score -= (5 - player.library.len()) as f64 * 4.0;
    }

    // Battlefield permanents
    let mut land_count = 0u32;
    for oid in state.battlefield_for_player(pid) {
        let Some(obj) = state.objects.get(oid) else {
            continue;
        };
        let eff = &obj.effective;

        if eff.card_types.contains(CardType::LAND) {
            land_count += 1;
            // Diminishing value past 7 lands
            let land_val = if land_count <= 7 { 5.0 } else { 1.5 };
            let untapped_bonus = if obj.tapped { 0.0 } else { 0.35 };
            score += land_val + untapped_bonus;
        }

        if eff.card_types.contains(CardType::CREATURE) {
            let power = eff.power.unwrap_or(0).max(0) as f64;
            let toughness = eff.toughness.unwrap_or(0).max(0) as f64;
            let mut c_score = 4.0 + power * 3.2 + toughness * 2.0;

            // Keyword combat valuation
            for kw in &eff.keywords {
                c_score += keyword_score(kw, power);
            }

            // Counters & damage
            let plus_counters = obj
                .counters
                .get(&CounterType::PlusOnePlusOne)
                .copied()
                .unwrap_or(0) as f64;
            c_score += plus_counters * 0.5;
            c_score -= obj.damage_marked as f64 * 0.6;

            if obj.tapped {
                c_score -= 0.8;
            }
            if obj.summoning_sick && !eff.keywords.contains(&Keyword::Haste) {
                c_score -= 0.4;
            }
            score += c_score;
        } else if !eff.card_types.contains(CardType::LAND) {
            // Artifacts, enchantments, planeswalkers
            let mut perm_val = 4.0 + obj.mana_cost.cmc() as f64 * 1.2;
            if eff.card_types.contains(CardType::PLANESWALKER) {
                let loyalty = obj
                    .counters
                    .get(&CounterType::Loyalty)
                    .copied()
                    .unwrap_or(0) as f64;
                perm_val += 6.0 + loyalty * 2.0;
            }
            score += perm_val;
        }
    }

    // Small bonus for own spells currently on the stack (not yet resolved)
    for entry in &state.stack {
        if entry.controller_id == pid {
            score += 2.5 + entry.mana_cost.cmc() as f64 * 0.8;
        }
    }

    score
}

fn life_score(life: i32) -> f64 {
    if life <= 0 {
        return -150.0;
    }
    let idx = life as usize;
    if idx < LIFE_CURVE.len() {
        LIFE_CURVE[idx]
    } else {
        LIFE_CURVE[LIFE_CURVE.len() - 1] + (life - 20) as f64 * 1.0
    }
}

fn keyword_score(kw: &Keyword, power: f64) -> f64 {
    match kw {
        Keyword::Flying => 2.5 + power * 0.6,
        Keyword::DoubleStrike => 3.0 + power * 2.2,
        Keyword::FirstStrike => 2.0 + power * 0.5,
        Keyword::Deathtouch => 3.5,
        Keyword::Lifelink => 2.0 + power * 0.7,
        Keyword::Trample => 1.2 + power * 0.4,
        Keyword::Vigilance => 1.5 + power * 0.3,
        Keyword::Haste => 1.0,
        Keyword::Hexproof | Keyword::Shroud => 2.5,
        Keyword::Indestructible => 4.0,
        Keyword::Menace => 1.8 + power * 0.4,
        Keyword::Reach => 1.0,
        Keyword::Prowess => 1.5,
        Keyword::Flash => 0.8,
        Keyword::Defender => -2.0,
        Keyword::Ward(n) => 1.0 + *n as f64 * 0.6,
        Keyword::ProtectionFrom(_) => 2.5,
        Keyword::Custom(_) => 0.5,
    }
}

/// Evaluates how valuable a card in hand is (used for discard/mulligan/scry heuristics).
pub fn hand_card_value(state: &GameState, oid: mage_core::ObjectId) -> f64 {
    let Some(obj) = state.objects.get(oid) else {
        return 0.0;
    };
    if obj.is_land() {
        return 3.0;
    }
    let mut v = 4.0 + obj.mana_cost.cmc() as f64 * 0.5;
    if obj.is_creature() {
        v += obj.base_power.unwrap_or(0) as f64 + obj.base_toughness.unwrap_or(0) as f64;
    }
    if !obj.spell_effects.is_empty() {
        v += 2.5;
    }
    v
}
