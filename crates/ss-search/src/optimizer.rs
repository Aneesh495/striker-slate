use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, Fixed, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{
    nearest_legal_baseline_param, MatchState, PieceColor, ShotIntent, RULES_SCHEMA_VERSION,
};

use crate::bot::ShotNoiseProfile;
use crate::candidates::{CandidateFamily, ShotCandidate};
use crate::utility::{evaluate_board_utility, exact_endgame_value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CandidateEvaluation {
    pub family: CandidateFamily,
    pub intent: ShotIntent,
    pub deterministic_utility: f64,
    pub expected_noisy_utility: f64,
    pub pocketing_probability: f64,
    pub foul_probability: f64,
    pub robustness_margin: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationReport {
    pub evaluated_candidates: usize,
    pub monte_carlo_samples_per_shot: usize,
    pub cem_refinement_steps: usize,
    pub best_deterministic_utility: f64,
    pub chosen_expected_utility: f64,
    pub switched_for_noise_robustness: bool,
    pub top_candidates: Vec<CandidateEvaluation>,
}

/// Evaluates a single shot intent under deterministic and Monte Carlo motor noise,
/// optionally invoking exact depth-2 endgame resolution when <= 5 pieces remain.
pub fn evaluate_intent_under_noise(
    state: &MatchState,
    intent: &ShotIntent,
    physics_cfg: &PhysicsConfig,
    noise_profile: &ShotNoiseProfile,
    mc_samples: usize,
    eval_seed: u64,
) -> Option<CandidateEvaluation> {
    let actor_team = state.active_team();
    let base_utility = evaluate_board_utility(state, actor_team);
    let total_left = state.board.pieces.iter().filter(|p| p.on_board).count();

    let det_trace = simulate_shot(state, intent, physics_cfg, NoiseSample::zero()).ok()?;
    let mut det_next = state.clone();
    det_next
        .apply_shot_outcome(intent, &det_trace.outcome)
        .ok()?;
    let det_val = if total_left <= 5 && mc_samples > 0 {
        exact_endgame_value(&det_next, physics_cfg, actor_team, 1)
    } else {
        evaluate_board_utility(&det_next, actor_team)
    };

    if mc_samples == 0
        || (noise_profile.sigma_x_cm == 0.0
            && noise_profile.sigma_angle_rad == 0.0
            && noise_profile.sigma_power_frac == 0.0)
    {
        let pocketed_own = det_trace
            .outcome
            .pocketed_pieces
            .iter()
            .any(|e| e.color == actor_team.piece_color() || e.color == PieceColor::Queen);
        let foul = det_trace.outcome.striker_pocketed.is_some();
        return Some(CandidateEvaluation {
            family: CandidateFamily::Direct,
            intent: intent.clone(),
            deterministic_utility: det_val - base_utility,
            expected_noisy_utility: det_val - base_utility,
            pocketing_probability: if pocketed_own { 1.0 } else { 0.0 },
            foul_probability: if foul { 1.0 } else { 0.0 },
            robustness_margin: 0.0,
        });
    }

    let mut rng = ChaCha8Rng::from_seed(eval_seed);
    let mut sum_u = 0.0_f64;
    let mut pocket_hits = 0_usize;
    let mut fouls = 0_usize;
    let mut valid_n = 0_usize;

    // Always include the deterministic nominal shot with weight 1 alongside CRN noise draws
    for s_i in 0..=mc_samples {
        let sample = if s_i == 0 {
            NoiseSample::zero()
        } else {
            NoiseSample::sample(
                &mut rng,
                noise_profile.sigma_x_cm,
                noise_profile.sigma_angle_rad,
                noise_profile.sigma_power_frac,
            )
        };
        if let Ok(tr) = simulate_shot(state, intent, physics_cfg, sample) {
            let mut nxt = state.clone();
            if nxt.apply_shot_outcome(intent, &tr.outcome).is_ok() {
                let u = evaluate_board_utility(&nxt, actor_team);
                sum_u += u;
                valid_n += 1;
                if tr
                    .outcome
                    .pocketed_pieces
                    .iter()
                    .any(|e| e.color == actor_team.piece_color() || e.color == PieceColor::Queen)
                {
                    pocket_hits += 1;
                }
                if tr.outcome.striker_pocketed.is_some() {
                    fouls += 1;
                }
            }
        }
    }

    if valid_n == 0 {
        return None;
    }
    let exp_u = (sum_u / (valid_n as f64)) - base_utility;
    let det_gain = det_val - base_utility;
    Some(CandidateEvaluation {
        family: CandidateFamily::Direct,
        intent: intent.clone(),
        deterministic_utility: det_gain,
        expected_noisy_utility: exp_u,
        pocketing_probability: (pocket_hits as f64) / (valid_n as f64),
        foul_probability: (fouls as f64) / (valid_n as f64),
        robustness_margin: exp_u - det_gain,
    })
}

/// Runs two-stage shot selection:
/// 1. Parallel screening of top geometric candidates under deterministic & noisy rollouts.
/// 2. Cross-Entropy Method (CEM) continuous refinement over `(baseline_s, angle, power)`
///    around the top candidates to maximize expected noisy game advantage.
pub fn optimize_shot_continuous(
    state: &MatchState,
    candidates: &[ShotCandidate],
    physics_cfg: &PhysicsConfig,
    noise_profile: &ShotNoiseProfile,
    mc_samples: usize,
    cem_steps: usize,
    seed: u64,
) -> Option<(ShotCandidate, OptimizationReport)> {
    if candidates.is_empty() {
        return None;
    }

    let screen_count = candidates.len().min(20);
    // Common Random Numbers (CRN) seed shared across all candidates so variance cancels cleanly
    let crn_seed = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut evals: Vec<(usize, CandidateEvaluation)> = (0..screen_count)
        .into_par_iter()
        .filter_map(|idx| {
            let cand = &candidates[idx];
            let mut ev = evaluate_intent_under_noise(
                state,
                &cand.intent,
                physics_cfg,
                noise_profile,
                mc_samples.max(4),
                crn_seed,
            )?;
            ev.family = cand.family;
            Some((idx, ev))
        })
        .collect();

    if evals.is_empty() {
        return None;
    }

    let best_det_u = evals
        .iter()
        .map(|(_, e)| e.deterministic_utility)
        .fold(f64::NEG_INFINITY, f64::max);
    let best_det_idx = evals
        .iter()
        .max_by(|a, b| a.1.deterministic_utility.total_cmp(&b.1.deterministic_utility))
        .map(|(i, _)| *i)
        .unwrap_or(0);

    evals.sort_by(|a, b| {
        b.1.expected_noisy_utility
            .total_cmp(&a.1.expected_noisy_utility)
    });

    let mut best_cand = candidates[evals[0].0].clone();
    let mut best_eval = evals[0].1.clone();
    let switched = evals[0].0 != best_det_idx;

    // Continuous Cross-Entropy Method refinement around the top noisy candidate
    if cem_steps > 0 {
        let mut rng = ChaCha8Rng::from_seed(seed ^ 0x517C_C1B7_2722_0A95);
        let mut mu_s = best_cand.intent.baseline_s_cm.to_f64();
        let mut mu_ang = best_cand.intent.aim_angle_rad.to_f64();
        let mut mu_spd = best_cand.intent.power_speed_cm_s.to_f64();
        let mut sig_s = 0.65_f64;
        let mut sig_ang = 0.025_f64;
        let mut sig_spd = 20.0_f64;

        let pop_size = 12_usize;
        let elite_k = 4_usize;

        for step in 0..cem_steps {
            let mut pop: Vec<(f64, f64, f64, CandidateEvaluation)> = Vec::with_capacity(pop_size);
            for _k in 0..pop_size {
                let cand_s = mu_s + rng.next_normal() * sig_s;
                let snapped_s = nearest_legal_baseline_param(
                    &state.board,
                    &state.spec,
                    &state.profile,
                    state.active_seat,
                    Fixed::from_f64(cand_s),
                )
                .unwrap_or(best_cand.intent.baseline_s_cm);
                let cand_ang = Fixed::wrap_angle(Fixed::from_f64(
                    mu_ang + rng.next_normal() * sig_ang,
                ));
                let cand_spd = Fixed::from_f64(
                    (mu_spd + rng.next_normal() * sig_spd).clamp(
                        state.profile.min_striker_speed_cm_s.to_f64(),
                        state.profile.max_striker_speed_cm_s.to_f64(),
                    ),
                );
                let trial_intent = ShotIntent {
                    schema_version: RULES_SCHEMA_VERSION,
                    seat: state.active_seat,
                    baseline_s_cm: snapped_s,
                    aim_angle_rad: cand_ang,
                    power_speed_cm_s: cand_spd,
                    claim_queen: best_cand.intent.claim_queen,
                };
                if let Some(mut ev) = evaluate_intent_under_noise(
                    state,
                    &trial_intent,
                    physics_cfg,
                    noise_profile,
                    mc_samples.max(4),
                    crn_seed ^ ((step as u64 + 1) * 0x517C_C1B7),
                ) {
                    ev.family = best_cand.family;
                    pop.push((
                        snapped_s.to_f64(),
                        cand_ang.to_f64(),
                        cand_spd.to_f64(),
                        ev,
                    ));
                }
            }
            if pop.is_empty() {
                break;
            }
            pop.sort_by(|a, b| {
                b.3.expected_noisy_utility
                    .total_cmp(&a.3.expected_noisy_utility)
            });
            if pop[0].3.expected_noisy_utility > best_eval.expected_noisy_utility {
                best_eval = pop[0].3.clone();
                best_cand.intent = pop[0].3.intent.clone();
            }
            let take = elite_k.min(pop.len());
            mu_s = pop[..take].iter().map(|x| x.0).sum::<f64>() / (take as f64);
            mu_ang = pop[..take].iter().map(|x| x.1).sum::<f64>() / (take as f64);
            mu_spd = pop[..take].iter().map(|x| x.2).sum::<f64>() / (take as f64);
            sig_s *= 0.65;
            sig_ang *= 0.65;
            sig_spd *= 0.65;
        }
    }

    let top_candidates = evals.into_iter().take(5).map(|(_, e)| e).collect();
    let report = OptimizationReport {
        evaluated_candidates: screen_count,
        monte_carlo_samples_per_shot: mc_samples,
        cem_refinement_steps: cem_steps,
        best_deterministic_utility: best_det_u,
        chosen_expected_utility: best_eval.expected_noisy_utility,
        switched_for_noise_robustness: switched,
        top_candidates,
    };
    Some((best_cand, report))
}
