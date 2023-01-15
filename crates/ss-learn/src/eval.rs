use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use ss_math::{wilson_interval, ChaCha8Rng, NoiseSample, WilsonBounds};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchPhase, MatchState, ShotIntent, Team};
use ss_search::{
    choose_bot_shot, generate_candidates, BotConfig, BotDifficulty, BotStrategy, CandidateFamily,
    ShotNoiseProfile,
};

use crate::curriculum::{train_single_seed, CurriculumConfig, SeedTrainingResult};
use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, PolicyValueNet};
use crate::splits::SplitRegistryV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MatchupStats {
    pub seed: u64,
    pub opponent_label: String,
    pub physics_mode: String,
    pub games_played: usize,
    pub learned_wins: usize,
    pub opponent_wins: usize,
    pub draws: usize,
    pub win_rate_bounds: WilsonBounds,
    pub equal_candidate_budget: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdverseMatchupRecord {
    pub seed: u64,
    pub layout_id: String,
    pub opponent_label: String,
    pub physics_mode: String,
    pub final_scores: [u32; 2],
    pub plies: usize,
    pub reason: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiSeedReport {
    pub seeds: Vec<u64>,
    pub split_seed: u64,
    pub held_out_test_hash: String,
    pub held_out_layouts_evaluated: usize,
    pub equal_candidate_budget: usize,
    pub optimizer_steps_per_seed: Vec<(u64, u64)>,
    pub weights_hashes: Vec<(u64, String)>,
    pub matchups: Vec<MatchupStats>,
    pub adverse_matchups: Vec<AdverseMatchupRecord>,
    pub calibrated_limitations: Vec<String>,
}

/// Chooses a shot using the trained `PolicyValueNet` under equal candidate budget
/// and strictly public pre-shot observations (no future RNG access).
pub fn choose_learned_shot(
    state: &MatchState,
    net: &PolicyValueNet,
    physics_cfg: &PhysicsConfig,
    noise_profile: &ShotNoiseProfile,
    candidate_budget: usize,
) -> Option<(ShotIntent, CandidateFamily, f32)> {
    let cands = generate_candidates(state, candidate_budget);
    if cands.is_empty() {
        return None;
    }
    let sf = extract_state_features(state, &physics_cfg.surface, noise_profile);
    let cfs: Vec<_> = cands
        .iter()
        .map(|c| extract_candidate_features(state, c))
        .collect();
    let cache = net.forward(&sf, &cfs);
    let probs = softmax(&cache.logits);

    // Combine learned policy prior + 1-step value head verification on top-3 policy picks
    let mut order: Vec<(usize, f32)> = probs.iter().copied().enumerate().collect();
    order.sort_by(|a, b| b.1.total_cmp(&a.1));

    let mut best_idx = order[0].0;
    let mut best_score = f32::NEG_INFINITY;
    let actor = state.active_team();

    for &(idx, prob) in order.iter().take(3) {
        let mut score = prob.ln().max(-8.0);
        if let Ok(tr) = simulate_shot(state, &cands[idx].intent, physics_cfg, NoiseSample::zero()) {
            let mut nxt = state.clone();
            if nxt.apply_shot_outcome(&cands[idx].intent, &tr.outcome).is_ok() {
                if matches!(nxt.phase, MatchPhase::BoardComplete { winner, .. } if winner == actor) {
                    score += 10.0;
                } else {
                    let n_sf = extract_state_features(&nxt, &physics_cfg.surface, noise_profile);
                    let n_cands = generate_candidates(&nxt, 4);
                    let n_cfs: Vec<_> = n_cands
                        .iter()
                        .map(|c| extract_candidate_features(&nxt, c))
                        .collect();
                    let n_cache = net.forward(&n_sf, &n_cfs);
                    let sign = if nxt.active_team() == actor { 1.0 } else { -1.0 };
                    score += 1.2 * sign * n_cache.value;
                }
            }
        }
        if score > best_score {
            best_score = score;
            best_idx = idx;
        }
    }

    Some((cands[best_idx].intent.clone(), cands[best_idx].family, cache.value))
}

fn play_single_board(
    initial: &MatchState,
    net: &PolicyValueNet,
    learned_team: Team,
    opp_strategy: BotStrategy,
    physics_cfg: &PhysicsConfig,
    noise_profile: &ShotNoiseProfile,
    candidate_budget: usize,
    game_seed: u64,
) -> (Option<Team>, [u32; 2], usize) {
    let mut state = initial.clone();
    let mut rng = ChaCha8Rng::from_seed(game_seed);
    let opp_cfg = BotConfig {
        difficulty: BotDifficulty::Club,
        strategy: opp_strategy,
        noise_profile: *noise_profile,
        max_candidates: candidate_budget,
        mc_samples: if matches!(opp_strategy, BotStrategy::NoiseAwareSearch) { 3 } else { 0 },
        cem_steps: 0,
    };

    let mut plies = 0_usize;
    let max_plies = 48_usize;
    while plies < max_plies {
        match state.phase {
            MatchPhase::BoardComplete { winner, .. }
            | MatchPhase::MatchComplete { winner, .. } => {
                return (Some(winner), state.scores, plies);
            }
            _ => {}
        }

        let intent = if state.active_team() == learned_team {
            match choose_learned_shot(&state, net, physics_cfg, noise_profile, candidate_budget) {
                Some((i, _, _)) => i,
                None => break,
            }
        } else {
            match choose_bot_shot(
                &state,
                physics_cfg,
                &opp_cfg,
                game_seed ^ ((plies as u64 + 1) * 7919),
            ) {
                Some(d) => d.intent,
                None => break,
            }
        };

        let sample = if noise_profile.sigma_angle_rad > 0.0 || noise_profile.sigma_power_frac > 0.0 {
            NoiseSample::sample(
                &mut rng,
                noise_profile.sigma_x_cm,
                noise_profile.sigma_angle_rad,
                noise_profile.sigma_power_frac,
            )
        } else {
            NoiseSample::zero()
        };

        if let Ok(tr) = simulate_shot(&state, &intent, physics_cfg, sample) {
            if state.apply_shot_outcome(&intent, &tr.outcome).is_err() {
                break;
            }
        } else {
            break;
        }
        plies += 1;
    }

    let w_left = state.board.count_on_board(ss_rules::PieceColor::White);
    let b_left = state.board.count_on_board(ss_rules::PieceColor::Black);
    let fallback_winner = if w_left < b_left {
        Some(Team::White)
    } else if b_left < w_left {
        Some(Team::Black)
    } else {
        None
    };
    (fallback_winner, state.scores, plies)
}

/// Trains >= 3 independent seeds and evaluates them on held-out layouts under
/// both deterministic and noisy physics against equal-budget baselines.
pub fn evaluate_multi_seed_campaign(
    seeds: &[u64],
    splits: &SplitRegistryV1,
    physics_cfg: &PhysicsConfig,
    train_cfg: &CurriculumConfig,
    eval_layout_count: usize,
) -> (Vec<SeedTrainingResult>, MultiSeedReport) {
    let trained: Vec<SeedTrainingResult> = seeds
        .par_iter()
        .map(|&s| train_single_seed(s, splits, physics_cfg, train_cfg))
        .collect();

    let eval_layouts = &splits.held_out_test[..eval_layout_count.min(splits.held_out_test.len())];
    let candidate_budget = 14_usize;
    let noisy_prof = ShotNoiseProfile::for_difficulty(BotDifficulty::Club);
    let det_prof = ShotNoiseProfile::zero();

    let opponents = [
        ("GeometricBaseline", BotStrategy::GeometricBaseline),
        ("EqualBudgetGreedy", BotStrategy::GreedyDeterministic),
    ];
    let physics_modes = [("deterministic", &det_prof), ("noisy-club", &noisy_prof)];

    let mut matchups = Vec::new();
    let mut adverse_matchups = Vec::new();

    for res in &trained {
        for &(opp_name, opp_strat) in &opponents {
            for &(pm_name, noise_prof) in &physics_modes {
                let results: Vec<(String, Option<Team>, [u32; 2], usize)> = eval_layouts
                    .par_iter()
                    .enumerate()
                    .map(|(idx, lay)| {
                        let (w, sc, plies) = play_single_board(
                            &lay.state,
                            &res.weights.net,
                            Team::White,
                            opp_strat,
                            physics_cfg,
                            noise_prof,
                            candidate_budget,
                            res.seed ^ ((idx as u64 + 1) * 0x517C_C1B7),
                        );
                        (lay.id.clone(), w, sc, plies)
                    })
                    .collect();

                let mut wins = 0_usize;
                let mut losses = 0_usize;
                let mut draws = 0_usize;

                for (lay_id, winner, sc, plies) in results {
                    match winner {
                        Some(Team::White) => wins += 1,
                        Some(Team::Black) => {
                            losses += 1;
                            if adverse_matchups.len() < 36 {
                                adverse_matchups.push(AdverseMatchupRecord {
                                    seed: res.seed,
                                    layout_id: lay_id,
                                    opponent_label: opp_name.to_string(),
                                    physics_mode: pm_name.to_string(),
                                    final_scores: sc,
                                    plies,
                                    reason: "opponent cleared or held material edge on held-out layout".to_string(),
                                });
                            }
                        }
                        None => draws += 1,
                    }
                }

                let total_decided = (wins + losses).max(1) as u64;
                matchups.push(MatchupStats {
                    seed: res.seed,
                    opponent_label: opp_name.to_string(),
                    physics_mode: pm_name.to_string(),
                    games_played: eval_layouts.len(),
                    learned_wins: wins,
                    opponent_wins: losses,
                    draws,
                    win_rate_bounds: wilson_interval(wins as u64, total_decided),
                    equal_candidate_budget: candidate_budget,
                });
            }
        }
    }

    let report = MultiSeedReport {
        seeds: seeds.to_vec(),
        split_seed: splits.split_seed,
        held_out_test_hash: splits.held_out_test_hash.clone(),
        held_out_layouts_evaluated: eval_layouts.len(),
        equal_candidate_budget: candidate_budget,
        optimizer_steps_per_seed: trained
            .iter()
            .map(|t| (t.seed, t.total_optimizer_steps))
            .collect(),
        weights_hashes: trained
            .iter()
            .map(|t| (t.seed, t.weights.weights_sha256.clone()))
            .collect(),
        matchups,
        adverse_matchups,
        calibrated_limitations: vec![
            "Policy evaluation operates over discrete candidate sets refined at shallow lookahead depth rather than full continuous-action policy gradients.".to_string(),
            "Under high execution noise on tight multi-coin clusters, learned 1-ply value estimates can underperform multi-sample Monte Carlo search.".to_string(),
        ],
    };

    (trained, report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::splits::build_frozen_splits;
    use ss_rules::BoardSpec;

    #[test]
    fn three_seed_training_and_held_out_evaluation_smoke() {
        let spec = BoardSpec::icf_standard();
        let splits = build_frozen_splits(&spec, 2026, 24, 8, 20);
        assert!(splits.verify_disjoint());
        let phys = PhysicsConfig::default();
        let mut cfg = CurriculumConfig::default();
        cfg.epochs = 3;
        cfg.samples_per_epoch = 12;
        cfg.batch_size = 6;
        let (trained, report) =
            evaluate_multi_seed_campaign(&[101, 202, 303], &splits, &phys, &cfg, 16);
        assert_eq!(trained.len(), 3);
        assert!(trained.iter().all(|t| t.total_optimizer_steps >= 6));
        assert!(!report.matchups.is_empty());
    }
}
