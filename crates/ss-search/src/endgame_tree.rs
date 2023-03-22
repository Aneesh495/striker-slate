use std::collections::HashMap;

use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchPhase, MatchState, ShotIntent, Team};

use crate::candidates::generate_candidates;
use crate::utility::evaluate_board_utility;

/// Transposition-cached depth-limited endgame solver for sparse Carrom boards.
pub struct EndgameTreeSolver {
    table: HashMap<(String, u8, bool), f64>,
    pub nodes_evaluated: usize,
}

impl EndgameTreeSolver {
    pub fn new() -> Self {
        Self {
            table: HashMap::new(),
            nodes_evaluated: 0,
        }
    }

    pub fn solve_best_move(
        &mut self,
        state: &MatchState,
        physics_cfg: &PhysicsConfig,
        depth: u8,
        branch_width: usize,
    ) -> Option<(ShotIntent, f64)> {
        let perspective = state.active_team();
        let cands = generate_candidates(state, branch_width);
        let mut best: Option<(ShotIntent, f64)> = None;

        for cand in cands {
            if let Ok(tr) = simulate_shot(state, &cand.intent, physics_cfg, NoiseSample::zero()) {
                let mut nxt = state.clone();
                if nxt.apply_shot_outcome(&cand.intent, &tr.outcome).is_ok() {
                    let v = self.search(&nxt, physics_cfg, perspective, depth.saturating_sub(1), branch_width);
                    if best.as_ref().map_or(true, |(_, bv)| v > *bv) {
                        best = Some((cand.intent, v));
                    }
                }
            }
        }
        best
    }

    fn search(
        &mut self,
        state: &MatchState,
        physics_cfg: &PhysicsConfig,
        perspective: Team,
        depth: u8,
        branch_width: usize,
    ) -> f64 {
        self.nodes_evaluated += 1;
        if depth == 0
            || matches!(
                state.phase,
                MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
            )
        {
            return evaluate_board_utility(state, perspective);
        }

        let maximizing = state.active_team() == perspective;
        let key = (state.canonical_hash(), depth, maximizing);
        if let Some(&cached) = self.table.get(&key) {
            return cached;
        }

        let cands = generate_candidates(state, branch_width);
        if cands.is_empty() {
            return evaluate_board_utility(state, perspective);
        }

        let mut best = if maximizing { f64::NEG_INFINITY } else { f64::INFINITY };
        for cand in cands.into_iter().take(branch_width) {
            if let Ok(tr) = simulate_shot(state, &cand.intent, physics_cfg, NoiseSample::zero()) {
                let mut nxt = state.clone();
                if nxt.apply_shot_outcome(&cand.intent, &tr.outcome).is_ok() {
                    let v = self.search(&nxt, physics_cfg, perspective, depth - 1, branch_width);
                    if maximizing {
                        best = best.max(v);
                    } else {
                        best = best.min(v);
                    }
                }
            }
        }

        let final_v = if best.is_finite() {
            best
        } else {
            evaluate_board_utility(state, perspective)
        };
        self.table.insert(key, final_v);
        final_v
    }
}

impl Default for EndgameTreeSolver {
    fn default() -> Self {
        Self::new()
    }
}
