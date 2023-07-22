use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, Fixed, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{nearest_legal_baseline_param, MatchState, ShotIntent, RULES_SCHEMA_VERSION};

use crate::bot::ShotNoiseProfile;
use crate::candidates::{generate_candidates, ShotCandidate};
use crate::optimizer::evaluate_intent_under_noise;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmmClusterMode {
    pub mode_id: usize,
    pub mean_s_cm: f64,
    pub mean_angle_rad: f64,
    pub mean_speed_cm_s: f64,
    pub expected_noisy_utility: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GmmOptimizationReport {
    pub modes_tracked: Vec<GmmClusterMode>,
    pub selected_mode_id: usize,
    pub total_evaluations: usize,
}

/// Multi-modal Gaussian Mixture Cross-Entropy optimizer tracking `K` distinct tactical
/// shot modes simultaneously so thin-cut vs bank vs combo optima never collapse prematurely.
pub fn optimize_multimodal_gmm_cem(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    noise_profile: &ShotNoiseProfile,
    num_modes: usize,
    cem_iters: usize,
    mc_samples: usize,
    seed: u64,
) -> Option<(ShotCandidate, GmmOptimizationReport)> {
    let cands = generate_candidates(state, 24);
    if cands.is_empty() {
        return None;
    }
    let k = num_modes.clamp(1, cands.len());
    let crn_seed = seed ^ 0xA5A5_5A5A_1234_5678;
    let mut rng = ChaCha8Rng::from_seed(seed);

    let mut modes: Vec<(f64, f64, f64, f64, f64, f64, ShotCandidate, f64)> = cands
        .into_iter()
        .take(k)
        .map(|c| {
            (
                c.intent.baseline_s_cm.to_f64(),
                c.intent.aim_angle_rad.to_f64(),
                c.intent.power_speed_cm_s.to_f64(),
                0.55,
                0.02,
                16.0,
                c,
                f64::NEG_INFINITY,
            )
        })
        .collect();

    let mut total_evals = 0_usize;
    for _iter in 0..cem_iters {
        for m in &mut modes {
            let mut pop = Vec::with_capacity(6);
            for _ in 0..6 {
                let s_raw = m.0 + rng.next_normal() * m.3;
                let snapped_s = nearest_legal_baseline_param(
                    &state.board,
                    &state.spec,
                    &state.profile,
                    state.active_seat,
                    Fixed::from_f64(s_raw),
                )
                .unwrap_or(m.6.intent.baseline_s_cm);
                let ang = Fixed::wrap_angle(Fixed::from_f64(m.1 + rng.next_normal() * m.4));
                let spd = Fixed::from_f64((m.2 + rng.next_normal() * m.5).clamp(
                    state.profile.min_striker_speed_cm_s.to_f64(),
                    state.profile.max_striker_speed_cm_s.to_f64(),
                ));
                let intent = ShotIntent {
                    schema_version: RULES_SCHEMA_VERSION,
                    seat: state.active_seat,
                    baseline_s_cm: snapped_s,
                    aim_angle_rad: ang,
                    power_speed_cm_s: spd,
                    claim_queen: m.6.intent.claim_queen,
                };
                if let Some(ev) = evaluate_intent_under_noise(
                    state,
                    &intent,
                    physics_cfg,
                    noise_profile,
                    mc_samples,
                    crn_seed,
                ) {
                    total_evals += 1;
                    pop.push((
                        snapped_s.to_f64(),
                        ang.to_f64(),
                        spd.to_f64(),
                        ev.expected_noisy_utility,
                        intent,
                    ));
                }
            }
            if !pop.is_empty() {
                pop.sort_by(|a, b| b.3.total_cmp(&a.3));
                let top = pop.len().min(3);
                m.0 = pop[..top].iter().map(|x| x.0).sum::<f64>() / (top as f64);
                m.1 = pop[..top].iter().map(|x| x.1).sum::<f64>() / (top as f64);
                m.2 = pop[..top].iter().map(|x| x.2).sum::<f64>() / (top as f64);
                m.3 *= 0.7;
                m.4 *= 0.7;
                m.5 *= 0.7;
                if pop[0].3 > m.7 {
                    m.7 = pop[0].3;
                    m.6.intent = pop[0].4.clone();
                }
            }
        }
    }

    let _ = (simulate_shot, NoiseSample::zero());
    let (best_idx, _) = modes
        .iter()
        .enumerate()
        .max_by(|a, b| a.1 .7.total_cmp(&b.1 .7))?;

    let best_cand = modes[best_idx].6.clone();
    let mode_summaries = modes
        .iter()
        .enumerate()
        .map(|(i, m)| GmmClusterMode {
            mode_id: i,
            mean_s_cm: m.0,
            mean_angle_rad: m.1,
            mean_speed_cm_s: m.2,
            expected_noisy_utility: m.7,
        })
        .collect();

    Some((
        best_cand,
        GmmOptimizationReport {
            modes_tracked: mode_summaries,
            selected_mode_id: best_idx,
            total_evaluations: total_evals,
        },
    ))
}
