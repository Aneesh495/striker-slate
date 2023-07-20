use serde::{Deserialize, Serialize};
use ss_math::{NoiseSample, Vec2Fx};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchState, ShotIntent};

use crate::bot::ShotNoiseProfile;
use crate::candidates::generate_candidates;
use crate::utility::evaluate_board_utility;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmmMode {
    pub mean_s_cm: f64,
    pub mean_angle_rad: f64,
    pub mean_speed_cm_s: f64,
    pub expected_utility: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShotComparisonRow {
    pub rank: usize,
    pub family: String,
    pub s_cm: f64,
    pub angle_deg: f64,
    pub speed_cm_s: f64,
    pub det_utility: f64,
    pub noisy_utility: f64,
    pub p_pocket: f64,
    pub p_foul: f64,
}

/// Generates a side-by-side comparison table explaining why the top noise-aware shot
/// outperformed deterministic greedy alternatives under declared aim error.
pub fn inspect_candidate_tradeoffs(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    noise: &ShotNoiseProfile,
    seed: u64,
) -> Vec<ShotComparisonRow> {
    let cands = generate_candidates(state, 16);
    let actor = state.active_team();
    let base_u = evaluate_board_utility(state, actor);
    let mut rows = Vec::new();

    for c in cands.iter().take(10) {
        let det_u = simulate_shot(state, &c.intent, physics_cfg, NoiseSample::zero())
            .ok()
            .and_then(|tr| {
                let mut nxt = state.clone();
                nxt.apply_shot_outcome(&c.intent, &tr.outcome).ok()?;
                Some(evaluate_board_utility(&nxt, actor) - base_u)
            })
            .unwrap_or(-20.0);

        let mut rng = ss_math::ChaCha8Rng::from_seed(seed);
        let mut sum_u = 0.0;
        let mut hits = 0;
        let mut fouls = 0;
        let n_mc = 6_usize;
        for _ in 0..n_mc {
            let ns = NoiseSample::sample(
                &mut rng,
                noise.sigma_x_cm,
                noise.sigma_angle_rad,
                noise.sigma_power_frac,
            );
            if let Ok(tr) = simulate_shot(state, &c.intent, physics_cfg, ns) {
                let mut nxt = state.clone();
                if nxt.apply_shot_outcome(&c.intent, &tr.outcome).is_ok() {
                    sum_u += evaluate_board_utility(&nxt, actor) - base_u;
                    if !tr.outcome.pocketed_pieces.is_empty() {
                        hits += 1;
                    }
                    if tr.outcome.striker_pocketed.is_some() {
                        fouls += 1;
                    }
                }
            }
        }
        rows.push(ShotComparisonRow {
            rank: 0,
            family: c.family.as_str().to_string(),
            s_cm: c.intent.baseline_s_cm.to_f64(),
            angle_deg: c.intent.aim_angle_rad.to_f64().to_degrees(),
            speed_cm_s: c.intent.power_speed_cm_s.to_f64(),
            det_utility: det_u,
            noisy_utility: sum_u / (n_mc as f64),
            p_pocket: (hits as f64) / (n_mc as f64),
            p_foul: (fouls as f64) / (n_mc as f64),
        });
    }
    rows.sort_by(|a, b| b.noisy_utility.total_cmp(&a.noisy_utility));
    for (i, r) in rows.iter_mut().enumerate() {
        r.rank = i + 1;
    }
    let _ = (Vec2Fx::ZERO, ShotIntent::validate);
    rows
}
