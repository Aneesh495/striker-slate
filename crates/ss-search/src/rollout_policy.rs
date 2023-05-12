use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::MatchState;

use crate::bot::ShotNoiseProfile;
use crate::candidates::ShotCandidate;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UcbArmStats {
    pub candidate_index: usize,
    pub pulls: usize,
    pub mean_utility: f64,
    pub ucb_score: f64,
}

/// Adaptive UCB1 Monte Carlo bandit allocating simulation rollouts toward promising
/// shot candidates under physical motor execution noise.
pub fn allocate_rollouts_ucb1(
    state: &MatchState,
    candidates: &[ShotCandidate],
    physics_cfg: &PhysicsConfig,
    noise_profile: &ShotNoiseProfile,
    total_budget: usize,
    exploration_c: f64,
    seed: u64,
) -> Option<(usize, Vec<UcbArmStats>)> {
    if candidates.is_empty() || total_budget == 0 {
        return None;
    }
    let k = candidates.len().min(total_budget);
    let actor = state.active_team();
    let base_u = evaluate_board_utility(state, actor);
    let mut rng = ChaCha8Rng::from_seed(seed);

    let mut pulls = vec![0_usize; k];
    let mut sum_u = vec![0.0_f64; k];

    // Initial 1-sample pull per arm
    let mut step = 0_usize;
    for i in 0..k {
        let ns = NoiseSample::sample(
            &mut rng,
            noise_profile.sigma_x_cm,
            noise_profile.sigma_angle_rad,
            noise_profile.sigma_power_frac,
        );
        let u = if let Ok(tr) = simulate_shot(state, &candidates[i].intent, physics_cfg, ns) {
            let mut nxt = state.clone();
            if nxt.apply_shot_outcome(&candidates[i].intent, &tr.outcome).is_ok() {
                evaluate_board_utility(&nxt, actor) - base_u
            } else {
                -20.0
            }
        } else {
            -20.0
        };
        pulls[i] = 1;
        sum_u[i] = u;
        step += 1;
    }

    while step < total_budget {
        let ln_t = ((step + 1) as f64).ln();
        let mut best_arm = 0;
        let mut best_ucb = f64::NEG_INFINITY;
        for i in 0..k {
            let mean = sum_u[i] / (pulls[i] as f64);
            let bonus = exploration_c * (ln_t / (pulls[i] as f64)).sqrt();
            let ucb = mean + bonus;
            if ucb > best_ucb {
                best_ucb = ucb;
                best_arm = i;
            }
        }

        let ns = NoiseSample::sample(
            &mut rng,
            noise_profile.sigma_x_cm,
            noise_profile.sigma_angle_rad,
            noise_profile.sigma_power_frac,
        );
        let u = if let Ok(tr) = simulate_shot(state, &candidates[best_arm].intent, physics_cfg, ns)
        {
            let mut nxt = state.clone();
            if nxt
                .apply_shot_outcome(&candidates[best_arm].intent, &tr.outcome)
                .is_ok()
            {
                evaluate_board_utility(&nxt, actor) - base_u
            } else {
                -20.0
            }
        } else {
            -20.0
        };
        pulls[best_arm] += 1;
        sum_u[best_arm] += u;
        step += 1;
    }

    let ln_final = (step as f64).ln();
    let mut stats: Vec<UcbArmStats> = (0..k)
        .map(|i| {
            let mean = sum_u[i] / (pulls[i] as f64);
            UcbArmStats {
                candidate_index: i,
                pulls: pulls[i],
                mean_utility: mean,
                ucb_score: mean + exploration_c * (ln_final / (pulls[i] as f64)).sqrt(),
            }
        })
        .collect();
    stats.sort_by(|a, b| b.mean_utility.total_cmp(&a.mean_utility));
    let winner_idx = stats[0].candidate_index;
    Some((winner_idx, stats))
}
