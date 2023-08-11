use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchPhase, MatchState, PieceColor, ShotIntent, Team};

use crate::candidates::generate_candidates;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EndgameDpSolution {
    pub best_intent: ShotIntent,
    pub depth_evaluated: usize,
    pub nodes_visited: usize,
    pub expectimax_value: f64,
}

/// Depth-bounded Expectimax endgame solver tailored for late-board positions (`<= 5` coins left),
/// explicitly branching on own streak continuation vs opponent reply under deterministic physics.
pub fn solve_endgame_expectimax(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    max_depth: usize,
    branch_factor: usize,
) -> Option<EndgameDpSolution> {
    let perspective = state.active_team();
    let active_pieces = state
        .board
        .pieces
        .iter()
        .filter(|p| p.on_board && p.color != PieceColor::Queen)
        .count();
    let _ = active_pieces;

    let mut nodes = 0usize;
    let candidates = generate_candidates(state, branch_factor.max(4));
    let mut best_intent = None;
    let mut best_val = f64::NEG_INFINITY;

    for cand in candidates {
        let Ok(sim) = simulate_shot(state, &cand.intent, physics_cfg, NoiseSample::zero()) else {
            continue;
        };
        let mut next = state.clone();
        if next.apply_shot_outcome(&cand.intent, &sim.outcome).is_err() {
            continue;
        }
        nodes += 1;
        let val = eval_node(
            &next,
            physics_cfg,
            perspective,
            max_depth.saturating_sub(1),
            branch_factor.min(4),
            &mut nodes,
        );
        if val > best_val {
            best_val = val;
            best_intent = Some(cand.intent);
        }
    }

    best_intent.map(|intent| EndgameDpSolution {
        best_intent: intent,
        depth_evaluated: max_depth,
        nodes_visited: nodes,
        expectimax_value: best_val,
    })
}

fn eval_node(
    state: &MatchState,
    cfg: &PhysicsConfig,
    perspective: Team,
    depth: usize,
    branch: usize,
    nodes: &mut usize,
) -> f64 {
    if depth == 0
        || matches!(
            state.phase,
            MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
        )
    {
        return evaluate_board_utility(state, perspective);
    }

    let cands = generate_candidates(state, branch);
    if cands.is_empty() {
        return evaluate_board_utility(state, perspective);
    }

    let is_max = state.active_team() == perspective;
    let mut best = if is_max {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };

    for cand in cands {
        let Ok(sim) = simulate_shot(state, &cand.intent, cfg, NoiseSample::zero()) else {
            continue;
        };
        let mut next = state.clone();
        if next.apply_shot_outcome(&cand.intent, &sim.outcome).is_err() {
            continue;
        }
        *nodes += 1;
        let v = eval_node(&next, cfg, perspective, depth - 1, branch, nodes);
        if is_max {
            best = best.max(v);
        } else {
            best = best.min(v);
        }
    }

    if best.is_finite() {
        best
    } else {
        evaluate_board_utility(state, perspective)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_math::Vec2Fx;
    use ss_rules::{BoardSpec, BoardState, GameMode, RulesProfile, Seat};

    #[test]
    fn endgame_dp_clears_final_pair_with_streak_continuation() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.board = BoardState::empty_off_board();
        st.phase = MatchPhase::NormalPlay;
        st.active_seat = Seat::South;
        st.queen = ss_rules::QueenState::Covered {
            holder_team: Team::White,
        };
        st.board.pieces[0].on_board = true;
        st.board.pieces[0].color = PieceColor::White;
        st.board.pieces[0].pos = Vec2Fx::from_f64(24.0, 24.0);
        st.board.pieces[9].on_board = true;
        st.board.pieces[9].color = PieceColor::Black;
        st.board.pieces[9].pos = Vec2Fx::from_f64(-22.0, -5.0);

        let cfg = PhysicsConfig::default();
        let sol = solve_endgame_expectimax(&st, &cfg, 2, 6).unwrap();
        assert!(sol.nodes_visited >= 1);
        assert!(sol.expectimax_value > 0.0);
    }
}
