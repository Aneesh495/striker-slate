use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchState, ShotIntent};

use crate::candidates::generate_candidates;
use crate::safety_map::compute_opponent_threat_map;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SafetyPlanEvaluation {
    pub intent: ShotIntent,
    pub immediate_utility_delta: f64,
    pub post_shot_opp_threat: f64,
    pub minimax_safety_score: f64,
}

/// Evaluates candidate shots using a 2-ply safety criterion balancing immediate board
/// advantage against opponent threat exposure on the subsequent turn.
pub fn select_threat_aware_safety_shot(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    threat_weight: f64,
) -> Option<SafetyPlanEvaluation> {
    let cands = generate_candidates(state, 14);
    let actor = state.active_team();
    let base_u = evaluate_board_utility(state, actor);
    let mut best: Option<SafetyPlanEvaluation> = None;

    for cand in cands {
        if let Ok(tr) = simulate_shot(state, &cand.intent, physics_cfg, NoiseSample::zero()) {
            let mut nxt = state.clone();
            if nxt.apply_shot_outcome(&cand.intent, &tr.outcome).is_ok() {
                let imm = evaluate_board_utility(&nxt, actor) - base_u;
                let threat = if nxt.active_team() == actor {
                    0.0
                } else {
                    compute_opponent_threat_map(&nxt, actor).threat_index
                };
                let score = imm - threat_weight * threat;
                if best.as_ref().map_or(true, |b| score > b.minimax_safety_score) {
                    best = Some(SafetyPlanEvaluation {
                        intent: cand.intent,
                        immediate_utility_delta: imm,
                        post_shot_opp_threat: threat,
                        minimax_safety_score: score,
                    });
                }
            }
        }
    }
    best
}
