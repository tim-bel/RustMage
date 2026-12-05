//! AI search engines: Heuristic Greedy (Easy), Multi-Ply Lookahead (Medium),
//! and UCT Monte Carlo Tree Search (Hard) leveraging `GameState::clone()`.

use crate::candidates::generate_candidate_actions;
use crate::evaluator::{evaluate_state, score_to_win_prob};
use mage_core::{GameAction, GameState, PlayerId};
use rand::Rng;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use serde::{Deserialize, Serialize};

/// AI difficulty tier matching `mage_protocol::AiDifficulty`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiDifficulty {
    Easy,
    #[default]
    Medium,
    Hard,
}

/// Configuration for an AI player instance.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiConfig {
    pub difficulty: AiDifficulty,
    /// Number of MCTS iterations for `Hard` difficulty.
    pub mcts_iterations: usize,
    /// Maximum rollout steps per MCTS simulation.
    pub rollout_depth: usize,
    /// Lookahead plies for `Medium` difficulty.
    pub lookahead_depth: usize,
    /// Deterministic RNG seed.
    pub seed: u64,
}

impl AiConfig {
    pub fn for_difficulty(difficulty: AiDifficulty, seed: u64) -> Self {
        match difficulty {
            AiDifficulty::Easy => Self {
                difficulty,
                mcts_iterations: 0,
                rollout_depth: 0,
                lookahead_depth: 1,
                seed,
            },
            AiDifficulty::Medium => Self {
                difficulty,
                mcts_iterations: 0,
                rollout_depth: 0,
                lookahead_depth: 3,
                seed,
            },
            AiDifficulty::Hard => Self {
                difficulty,
                mcts_iterations: 48,
                rollout_depth: 16,
                lookahead_depth: 3,
                seed,
            },
        }
    }
}

/// Stateful AI decision maker powered by `GameState::clone()` rollouts.
#[derive(Debug, Clone)]
pub struct AiPlayer {
    pub config: AiConfig,
    rng: ChaCha8Rng,
}

impl AiPlayer {
    pub fn new(config: AiConfig) -> Self {
        let rng = ChaCha8Rng::seed_from_u64(config.seed);
        Self { config, rng }
    }

    pub fn with_difficulty(difficulty: AiDifficulty, seed: u64) -> Self {
        Self::new(AiConfig::for_difficulty(difficulty, seed))
    }

    /// Chooses the best legal `GameAction` for `player_id` in `state`.
    pub fn choose_action(&mut self, state: &GameState, player_id: PlayerId) -> GameAction {
        let candidates = generate_candidate_actions(state, player_id);
        if candidates.is_empty() {
            return GameAction::PassPriority;
        }
        if candidates.len() == 1 {
            return candidates.into_iter().next().unwrap();
        }

        match self.config.difficulty {
            AiDifficulty::Easy => self.choose_greedy(state, player_id, &candidates),
            AiDifficulty::Medium => {
                self.choose_lookahead(state, player_id, &candidates, self.config.lookahead_depth)
            }
            AiDifficulty::Hard => self.choose_mcts(state, player_id, &candidates),
        }
    }

    /// 1-ply heuristic evaluation with minor noise for casual play.
    fn choose_greedy(
        &mut self,
        state: &GameState,
        player_id: PlayerId,
        candidates: &[GameAction],
    ) -> GameAction {
        let mut best_action = candidates[0].clone();
        let mut best_score = f64::NEG_INFINITY;

        for action in candidates {
            let mut sim = state.clone();
            if sim.apply_action(player_id, action.clone()).is_err() {
                continue;
            }
            // Immediate play-land and tap-then-cast bonus so Easy still plays spells
            let action_bias = immediate_action_bias(action);
            let noise: f64 = self.rng.gen_range(-0.5..0.5);
            let score = evaluate_state(&sim, player_id) + action_bias + noise;
            if score > best_score {
                best_score = score;
                best_action = action.clone();
            }
        }
        best_action
    }

    /// Multi-ply lookahead via `GameState::clone()` (captures tap->cast chains & combat).
    fn choose_lookahead(
        &mut self,
        state: &GameState,
        player_id: PlayerId,
        candidates: &[GameAction],
        depth: usize,
    ) -> GameAction {
        let mut best_action = candidates[0].clone();
        let mut best_score = f64::NEG_INFINITY;

        for action in candidates {
            let mut sim = state.clone();
            if sim.apply_action(player_id, action.clone()).is_err() {
                continue;
            }
            let val = self.minimax_eval(&sim, player_id, depth.saturating_sub(1), 6);
            if val > best_score {
                best_score = val;
                best_action = action.clone();
            }
        }
        best_action
    }

    fn minimax_eval(
        &self,
        state: &GameState,
        perspective: PlayerId,
        depth: usize,
        branch_limit: usize,
    ) -> f64 {
        if depth == 0 || state.game_over {
            return evaluate_state(state, perspective);
        }
        let Some(choice) = &state.pending_choice else {
            return evaluate_state(state, perspective);
        };
        let actor = choice.player_id;
        let mut actions = generate_candidate_actions(state, actor);
        if actions.is_empty() {
            return evaluate_state(state, perspective);
        }
        actions.truncate(branch_limit);

        let maximizing = actor == perspective;
        let mut best = if maximizing {
            f64::NEG_INFINITY
        } else {
            f64::INFINITY
        };

        for action in actions {
            let mut next = state.clone();
            if next.apply_action(actor, action).is_err() {
                continue;
            }
            let score = self.minimax_eval(&next, perspective, depth - 1, branch_limit);
            if maximizing {
                if score > best {
                    best = score;
                }
            } else if score < best {
                best = score;
            }
        }

        if best.is_finite() {
            best
        } else {
            evaluate_state(state, perspective)
        }
    }

    /// UCT Monte Carlo Tree Search over cloned `GameState` nodes with heuristic rollouts.
    fn choose_mcts(
        &mut self,
        state: &GameState,
        player_id: PlayerId,
        root_candidates: &[GameAction],
    ) -> GameAction {
        let mut nodes = vec![MctsNode::new_root(state.clone(), player_id, root_candidates.to_vec())];
        let iterations = self.config.mcts_iterations.max(8);
        let rollout_depth = self.config.rollout_depth.max(4);

        for _ in 0..iterations {
            // 1. Selection
            let mut current = 0usize;
            while nodes[current].untried_actions.is_empty()
                && !nodes[current].children.is_empty()
                && !nodes[current].state.game_over
            {
                current = select_uct_child(&nodes, current, player_id);
            }

            // 2. Expansion
            if !nodes[current].state.game_over && !nodes[current].untried_actions.is_empty() {
                let action = nodes[current].untried_actions.remove(0);
                let actor = nodes[current].actor;
                let mut next_state = nodes[current].state.clone();
                if next_state.apply_action(actor, action.clone()).is_ok() {
                    let next_actor = next_state
                        .pending_choice
                        .as_ref()
                        .map(|c| c.player_id)
                        .unwrap_or(player_id);
                    let next_actions = generate_candidate_actions(&next_state, next_actor);
                    let child_idx = nodes.len();
                    nodes.push(MctsNode {
                        parent: Some(current),
                        action: Some(action),
                        actor: next_actor,
                        state: next_state,
                        untried_actions: next_actions,
                        children: Vec::new(),
                        visits: 0,
                        value_sum: 0.0,
                    });
                    nodes[current].children.push(child_idx);
                    current = child_idx;
                }
            }

            // 3. Simulation (heuristic-guided rollout)
            let reward = self.rollout(&nodes[current].state, player_id, rollout_depth);

            // 4. Backpropagation
            let mut cursor = Some(current);
            while let Some(idx) = cursor {
                nodes[idx].visits += 1;
                nodes[idx].value_sum += reward;
                cursor = nodes[idx].parent;
            }
        }

        // Choose child with highest average value (tie-broken by visit count).
        nodes[0]
            .children
            .iter()
            .filter_map(|&idx| {
                let child = &nodes[idx];
                child.action.as_ref().map(|act| {
                    let mean = if child.visits > 0 {
                        child.value_sum / child.visits as f64
                    } else {
                        0.0
                    };
                    (act.clone(), mean, child.visits)
                })
            })
            .max_by(|a, b| {
                a.1.partial_cmp(&b.1)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.2.cmp(&b.2))
            })
            .map(|(act, _, _)| act)
            .unwrap_or_else(|| root_candidates[0].clone())
    }

    fn rollout(&mut self, start: &GameState, perspective: PlayerId, max_steps: usize) -> f64 {
        let mut sim = start.clone();
        for _ in 0..max_steps {
            if sim.game_over {
                break;
            }
            let Some(choice) = &sim.pending_choice else {
                break;
            };
            let actor = choice.player_id;
            let actions = generate_candidate_actions(&sim, actor);
            if actions.is_empty() {
                break;
            }
            // Pick heuristic-preferred action 75% of the time, random 25% for exploration.
            let chosen = if actions.len() == 1 || self.rng.gen_bool(0.75) {
                actions[0].clone()
            } else {
                let idx = self.rng.gen_range(0..actions.len());
                actions[idx].clone()
            };
            if sim.apply_action(actor, chosen).is_err()
                && sim.apply_action(actor, GameAction::PassPriority).is_err()
            {
                break;
            }
        }
        score_to_win_prob(evaluate_state(&sim, perspective))
    }
}

struct MctsNode {
    parent: Option<usize>,
    action: Option<GameAction>,
    actor: PlayerId,
    state: GameState,
    untried_actions: Vec<GameAction>,
    children: Vec<usize>,
    visits: u32,
    value_sum: f64,
}

impl MctsNode {
    fn new_root(state: GameState, actor: PlayerId, actions: Vec<GameAction>) -> Self {
        Self {
            parent: None,
            action: None,
            actor,
            state,
            untried_actions: actions,
            children: Vec::new(),
            visits: 0,
            value_sum: 0.0,
        }
    }
}

fn select_uct_child(nodes: &[MctsNode], parent_idx: usize, perspective: PlayerId) -> usize {
    const EXPLORATION: f64 = std::f64::consts::SQRT_2;
    let parent = &nodes[parent_idx];
    let parent_visits = (parent.visits.max(1)) as f64;
    let maximizing = parent.actor == perspective;

    let mut best_child = parent.children[0];
    let mut best_uct = f64::NEG_INFINITY;

    for &child_idx in &parent.children {
        let child = &nodes[child_idx];
        let uct = if child.visits == 0 {
            f64::INFINITY
        } else {
            let mean = child.value_sum / child.visits as f64;
            let exploit = if maximizing { mean } else { 1.0 - mean };
            let explore = EXPLORATION * (parent_visits.ln() / child.visits as f64).sqrt();
            exploit + explore
        };
        if uct > best_uct {
            best_uct = uct;
            best_child = child_idx;
        }
    }
    best_child
}

fn immediate_action_bias(action: &GameAction) -> f64 {
    match action {
        GameAction::PlayLand { .. } => 6.0,
        GameAction::CastSpell { .. } => 4.0,
        GameAction::TapForMana { .. } => 1.5,
        GameAction::ActivateAbility { .. } => 2.0,
        _ => 0.0,
    }
}

/// Runs a full simulated AI-vs-AI match up to `max_actions` actions and returns the
/// number of actions executed.
pub fn run_ai_vs_ai(
    state: &mut GameState,
    difficulties: &[(PlayerId, AiDifficulty)],
    seed: u64,
    max_actions: usize,
) -> usize {
    let mut players: std::collections::HashMap<PlayerId, AiPlayer> = difficulties
        .iter()
        .enumerate()
        .map(|(i, &(pid, diff))| (pid, AiPlayer::with_difficulty(diff, seed + i as u64 * 997)))
        .collect();

    let mut steps = 0;
    while !state.game_over && steps < max_actions {
        let Some(choice) = state.pending_choice.clone() else {
            break;
        };
        let pid = choice.player_id;
        let action = players
            .entry(pid)
            .or_insert_with(|| AiPlayer::with_difficulty(AiDifficulty::Medium, seed))
            .choose_action(state, pid);

        if state.apply_action(pid, action).is_err() {
            // Safe fallback if a generated action fails validation
            if state.apply_action(pid, GameAction::PassPriority).is_err() {
                break;
            }
        }
        steps += 1;
    }
    steps
}
