use ss_math::NoiseSample;
use ss_physics::{pocket_centers, simulate_shot, PhysicsConfig};
use ss_rules::{MatchPhase, MatchState, PieceColor, QueenState, Team};

use crate::candidates::generate_candidates;

/// Evaluates a `MatchState` from `perspective_team`'s point of view.
///
/// Positive values indicate advantage for `perspective_team`. Terminal wins/losses
/// carry large margins (+/- 100.0 plus score margin).
pub fn evaluate_board_utility(state: &MatchState, perspective_team: Team) -> f64 {
    match state.phase {
        MatchPhase::MatchComplete { winner, scores } => {
            let diff = (scores[perspective_team.index()] as f64)
                - (scores[perspective_team.opponent().index()] as f64);
            return if winner == perspective_team {
                150.0 + diff
            } else {
                -150.0 + diff
            };
        }
        MatchPhase::BoardComplete {
            winner,
            points_awarded,
            ..
        } => {
            return if winner == perspective_team {
                90.0 + (points_awarded as f64)
            } else {
                -90.0 - (points_awarded as f64)
            };
        }
        _ => {}
    }

    let own_color = perspective_team.piece_color();
    let opp_color = perspective_team.opponent().piece_color();
    let own_left = state.board.count_on_board(own_color) as f64;
    let opp_left = state.board.count_on_board(opp_color) as f64;

    // Material advantage: having fewer remaining coins is strictly better
    let mut score = (opp_left - own_left) * 5.2;

    // Queen status value
    match state.queen {
        QueenState::Covered { holder_team } => {
            if state.scores[holder_team.index()] < state.profile.queen_score_cap {
                score += if holder_team == perspective_team {
                    7.5
                } else {
                    -7.5
                };
            }
        }
        QueenState::PendingCover { holder_team, .. } => {
            score += if holder_team == perspective_team {
                4.2
            } else {
                -4.2
            };
        }
        QueenState::OnBoard | QueenState::ReturnedToCenter => {}
    }

    // Pending dues penalize the owing team
    let own_due = state.dues.pending_dues[perspective_team.index()] as f64;
    let opp_due = state.dues.pending_dues[perspective_team.opponent().index()] as f64;
    score += (opp_due - own_due) * 4.5;

    // Turn ownership bonus
    if state.active_team() == perspective_team {
        score += 1.8;
    } else {
        score -= 1.8;
    }

    // Positional pocket proximity and center congestion heuristics
    let pockets = pocket_centers(&state.spec);
    for p in &state.board.pieces {
        if !p.on_board {
            continue;
        }
        let d_min = pockets
            .iter()
            .map(|&pk| p.pos.dist(pk).to_f64())
            .fold(f64::INFINITY, f64::min);
        let proximity = (1.0 - (d_min / 38.0)).clamp(0.0, 1.0);
        if p.color == own_color {
            score += 0.65 * proximity;
        } else if p.color == opp_color {
            score -= 0.70 * proximity;
        } else if p.color == PieceColor::Queen && own_left >= 2.0 {
            score += 0.25 * proximity;
        }
    }

    // Cumulative match score edge
    let s_diff = (state.scores[perspective_team.index()] as f64)
        - (state.scores[perspective_team.opponent().index()] as f64);
    score + 0.35 * s_diff
}

/// Exact depth-bounded deterministic resolver for small endgame positions (<= 5 coins on board).
///
/// Explores top tactical candidates at depth `depth_remaining` and returns the minimax
/// utility from `perspective_team`'s perspective.
pub fn exact_endgame_value(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    perspective_team: Team,
    depth_remaining: u8,
) -> f64 {
    let total_left = state.board.pieces.iter().filter(|p| p.on_board).count();
    if depth_remaining == 0
        || total_left == 0
        || matches!(
            state.phase,
            MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
        )
    {
        return evaluate_board_utility(state, perspective_team);
    }

    let cands = generate_candidates(state, 10);
    if cands.is_empty() {
        return evaluate_board_utility(state, perspective_team);
    }

    let maximizing = state.active_team() == perspective_team;
    let mut best = if maximizing {
        f64::NEG_INFINITY
    } else {
        f64::INFINITY
    };

    for cand in cands.into_iter().take(6) {
        if let Ok(trace) = simulate_shot(state, &cand.intent, physics_cfg, NoiseSample::zero()) {
            let mut next_state = state.clone();
            if next_state
                .apply_shot_outcome(&cand.intent, &trace.outcome)
                .is_ok()
            {
                let val = exact_endgame_value(
                    &next_state,
                    physics_cfg,
                    perspective_team,
                    depth_remaining - 1,
                );
                if maximizing {
                    best = best.max(val);
                } else {
                    best = best.min(val);
                }
            }
        }
    }

    if best.is_finite() {
        best
    } else {
        evaluate_board_utility(state, perspective_team)
    }
}
