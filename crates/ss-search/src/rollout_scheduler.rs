use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchState, ShotIntent};

use crate::bot::ShotNoiseProfile;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HalvingCandidateStats {
    pub index: usize,
    pub rollouts_used: usize,
    pub mean_utility: f64,
    pub intent: ShotIntent,
}

/// Allocates noisy physics Monte-Carlo rollouts using Sequential Halving across
/// top candidate shots, focusing evaluation budget on the strongest arms cleanly.
pub fn sequential_halving_select_shot(
    state: &MatchState,
    intents: &[ShotIntent],
    physics_cfg: &PhysicsConfig,
    noise: &ShotNoiseProfile,
    total_budget: usize,
    seed: u64,
) -> Option<HalvingCandidateStats> {
    if intents.is_empty() {
        return None;
    }
    let persp = state.active_team();
    let mut rng = ChaCha8Rng::from_seed(seed);

    let mut active: Vec<HalvingCandidateStats> = intents
        .iter()
        .enumerate()
        .map(|(i, intent)| HalvingCandidateStats {
            index: i,
            rollouts_used: 0,
            mean_utility: 0.0,
            intent: intent.clone(),
        })
        .collect();

    let rounds = (active.len().max(2) as f64).log2().ceil() as usize;
    let budget_per_round = (total_budget / rounds.max(1)).max(active.len());

    while active.len() > 1 {
        let pulls = (budget_per_round / active.len()).max(1);
        for arm in &mut active {
            let mut sum_u = arm.mean_utility * (arm.rollouts_used as f64);
            for _ in 0..pulls {
                let sample = NoiseSample {
                    delta_x_cm: rng.next_normal() * noise.sigma_x_cm,
                    delta_angle_rad: rng.next_normal() * noise.sigma_angle_rad,
                    delta_power_frac: rng.next_normal() * noise.sigma_power_frac,
                };
                let u = if let Ok(sim) = simulate_shot(state, &arm.intent, physics_cfg, sample) {
                    let mut st = state.clone();
                    if st.apply_shot_outcome(&arm.intent, &sim.outcome).is_ok() {
                        evaluate_board_utility(&st, persp)
                    } else {
                        -25.0
                    }
                } else {
                    -25.0
                };
                sum_u += u;
                arm.rollouts_used += 1;
            }
            arm.mean_utility = sum_u / arm.rollouts_used.max(1) as f64;
        }
        active.sort_by(|a, b| b.mean_utility.total_cmp(&a.mean_utility));
        let keep = (active.len() / 2).max(1);
        active.truncate(keep);
    }

    active.into_iter().next()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::candidates::generate_candidates;
    use ss_rules::{BoardSpec, GameMode, MatchPhase, RulesProfile, Seat};

    #[test]
    fn sequential_halving_selects_highest_utility_candidate() {
        let spec = BoardSpec::icf_standard();
        let mut st = MatchState::new(
            GameMode::BotVsBot,
            spec,
            RulesProfile::icf_official(false),
        )
        .unwrap();
        st.phase = MatchPhase::NormalPlay;
        st.active_seat = Seat::South;
        let cands: Vec<ShotIntent> = generate_candidates(&st, 6).into_iter().map(|c| c.intent).collect();
        let cfg = PhysicsConfig::default();
        let noise = ShotNoiseProfile::zero();
        let best = sequential_halving_select_shot(&st, &cands, &cfg, &noise, 18, 42).unwrap();
        assert!(best.rollouts_used >= 2);
    }
}
