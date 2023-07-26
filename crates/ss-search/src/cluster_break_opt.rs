use serde::{Deserialize, Serialize};
use ss_math::NoiseSample;
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchState, ShotIntent};

use crate::opening_book::default_break_book;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BreakCandidateEval {
    pub label: String,
    pub intent: ShotIntent,
    pub mean_coin_spread_cm: f64,
    pub own_coins_pocketed: usize,
    pub opp_coins_pocketed: usize,
    pub striker_fouled: bool,
    pub utility_score: f64,
    pub combined_break_score: f64,
}

/// Evaluates opening break candidates across dispersal geometry, immediate pocketing,
/// and board safety, selecting the strongest deterministic break shot for the given surface.
pub fn select_optimal_break_shot(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
) -> Option<BreakCandidateEval> {
    let entries = default_break_book();
    let my_team = state.active_team();
    let own_color = my_team.piece_color();
    let opp_color = my_team.opponent().piece_color();
    let baseline_off = state.spec.baseline_center_offset_cm.to_f64();
    let mut best: Option<BreakCandidateEval> = None;

    for entry in entries {
        let intent = entry.to_shot_intent(state.active_seat, baseline_off);
        if intent.validate(&state.spec, &state.profile).is_err() {
            continue;
        }
        let Ok(sim) = simulate_shot(state, &intent, physics_cfg, NoiseSample::zero()) else {
            continue;
        };

        let mut next = state.clone();
        if next.apply_shot_outcome(&intent, &sim.outcome).is_err() {
            continue;
        }

        // Measure radial coin dispersal away from center (0, 0)
        let mut rad_sum = 0.0;
        let mut active_cnt = 0usize;
        for (_, on_board, pos) in &sim.outcome.final_positions {
            if *on_board {
                let (x, y) = pos.to_f64_pair();
                rad_sum += x.hypot(y);
                active_cnt += 1;
            }
        }
        let mean_spread = rad_sum / active_cnt.max(1) as f64;
        let own_potted = sim
            .outcome
            .pocketed_pieces
            .iter()
            .filter(|e| e.color == own_color)
            .count();
        let opp_potted = sim
            .outcome
            .pocketed_pieces
            .iter()
            .filter(|e| e.color == opp_color)
            .count();
        let striker_fouled = sim.outcome.striker_pocketed.is_some();
        let util = evaluate_board_utility(&next, my_team);

        let score = util + mean_spread * 0.45 + (own_potted as f64) * 3.0
            - (opp_potted as f64) * 1.2
            - if striker_fouled { 15.0 } else { 0.0 };

        let ev = BreakCandidateEval {
            label: entry.label,
            intent,
            mean_coin_spread_cm: mean_spread,
            own_coins_pocketed: own_potted,
            opp_coins_pocketed: opp_potted,
            striker_fouled,
            utility_score: util,
            combined_break_score: score,
        };
        if best
            .as_ref()
            .map_or(true, |b| ev.combined_break_score > b.combined_break_score)
        {
            best = Some(ev);
        }
    }

    best
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_rules::{BoardSpec, GameMode, RulesProfile};

    #[test]
    fn break_optimizer_disperses_icf_rack_without_foul() {
        let spec = BoardSpec::icf_standard();
        let state = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        let cfg = PhysicsConfig::default();
        let chosen = select_optimal_break_shot(&state, &cfg).unwrap();
        assert!(!chosen.striker_fouled);
        assert!(chosen.mean_coin_spread_cm > 8.0);
    }
}
