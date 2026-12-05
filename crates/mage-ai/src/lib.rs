//! Heuristic evaluator, multi-ply lookahead, and UCT MCTS AI player built on `mage-core`.

pub mod candidates;
pub mod evaluator;
pub mod search;

pub use candidates::generate_candidate_actions;
pub use evaluator::{evaluate_state, score_to_win_prob, LOSE_SCORE, WIN_SCORE};
pub use search::{run_ai_vs_ai, AiConfig, AiDifficulty, AiPlayer};

#[cfg(test)]
mod tests {
    use super::*;
    use mage_core::{
        CardDef, EffectSpec, EffectTarget, GameConfig, GameState, Keyword, SubType, TargetSpec,
        ValueSpec,
    };

    fn register_sample_cards(state: &mut GameState) {
        state.register_basic_lands();

        let bolt = CardDef::instant(
            "Lightning Bolt",
            "{R}",
            "Lightning Bolt deals 3 damage to any target.",
            vec![TargetSpec::any_target()],
            vec![EffectSpec::DealDamage {
                amount: ValueSpec::Fixed(3),
                target: EffectTarget::FirstTarget,
            }],
        );
        state.register_card_def(bolt);

        let bears = CardDef::creature(
            "Grizzly Bears",
            "{1}{G}",
            2,
            2,
            vec![SubType::new("Bear")],
            vec![],
        );
        state.register_card_def(bears);

        let goblin = CardDef::creature(
            "Raging Goblin",
            "{R}",
            1,
            1,
            vec![SubType::new("Goblin")],
            vec![Keyword::Haste],
        );
        state.register_card_def(goblin);

        let angel = CardDef::creature(
            "Serra Angel",
            "{3}{W}{W}",
            4,
            4,
            vec![SubType::new("Angel")],
            vec![Keyword::Flying, Keyword::Vigilance],
        );
        state.register_card_def(angel);
    }

    fn build_two_player_game(seed: u64) -> (GameState, mage_core::PlayerId, mage_core::PlayerId) {
        let cfg = GameConfig {
            skip_mulligans: true,
            ..Default::default()
        };
        let mut state = GameState::new(seed, cfg);
        register_sample_cards(&mut state);

        let p1 = state.add_player("Red Aggro AI", true);
        let p2 = state.add_player("Green-White AI", true);

        let mut red_deck = Vec::new();
        red_deck.extend(std::iter::repeat_n("Mountain", 16));
        red_deck.extend(std::iter::repeat_n("Raging Goblin", 12));
        red_deck.extend(std::iter::repeat_n("Lightning Bolt", 12));

        let mut gw_deck = Vec::new();
        gw_deck.extend(std::iter::repeat_n("Forest", 10));
        gw_deck.extend(std::iter::repeat_n("Plains", 10));
        gw_deck.extend(std::iter::repeat_n("Grizzly Bears", 12));
        gw_deck.extend(std::iter::repeat_n("Serra Angel", 8));

        state.add_deck_by_names(p1, &red_deck).unwrap();
        state.add_deck_by_names(p2, &gw_deck).unwrap();
        state.start_game().unwrap();
        (state, p1, p2)
    }

    #[test]
    fn evaluator_prefers_board_and_life_advantage() {
        let (mut state, p1, p2) = build_two_player_game(7);
        let base = evaluate_state(&state, p1);
        state.players[p2].life -= 6;
        let better = evaluate_state(&state, p1);
        assert!(better > base, "expected {better} > {base}");
    }

    #[test]
    fn ai_vs_ai_medium_plays_to_completion_and_casts_spells() {
        let (mut state, p1, p2) = build_two_player_game(101);
        let steps = run_ai_vs_ai(
            &mut state,
            &[(p1, AiDifficulty::Medium), (p2, AiDifficulty::Easy)],
            42,
            2000,
        );
        assert!(steps > 10, "AI should take meaningful actions");
        assert!(
            state.game_over,
            "AI vs AI match should reach a winner within 2000 actions (turn={}, p1_life={}, p2_life={})",
            state.turn_number,
            state.players[p1].life,
            state.players[p2].life
        );
        assert!(state.winner.is_some());
    }

    #[test]
    fn mcts_hard_ai_selects_valid_actions_without_mutating_source_state() {
        let (state, p1, _p2) = build_two_player_game(202);
        let snapshot_json = state.to_json().unwrap();
        let mut ai = AiPlayer::with_difficulty(AiDifficulty::Hard, 999);
        let actor = state.pending_choice.as_ref().unwrap().player_id;
        let action = ai.choose_action(&state, actor);

        // Source state untouched by MCTS clones
        assert_eq!(state.to_json().unwrap(), snapshot_json);
        let mut applied = state.clone();
        assert!(applied.apply_action(actor, action).is_ok());
        let _ = p1;
    }
}
