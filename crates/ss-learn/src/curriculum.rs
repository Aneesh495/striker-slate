use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, NoiseSample};
use ss_physics::{simulate_shot, PhysicsConfig};
use ss_rules::{MatchPhase, MatchState};
use ss_search::{
    evaluate_board_utility, generate_candidates, optimize_shot_continuous, ShotNoiseProfile,
};

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, ModelWeightsV1, NetGrads, PolicyValueNet};
use crate::optim::AdamW;
use crate::splits::SplitRegistryV1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CurriculumConfig {
    pub epochs: usize,
    pub samples_per_epoch: usize,
    pub batch_size: usize,
    pub learning_rate: f32,
    pub weight_decay: f32,
    pub policy_loss_weight: f32,
    pub value_loss_weight: f32,
    pub noise_profile: ShotNoiseProfile,
}

impl Default for CurriculumConfig {
    fn default() -> Self {
        Self {
            epochs: 6,
            samples_per_epoch: 72,
            batch_size: 12,
            learning_rate: 0.004,
            weight_decay: 1e-4,
            policy_loss_weight: 1.0,
            value_loss_weight: 0.6,
            noise_profile: ShotNoiseProfile::for_difficulty(ss_search::BotDifficulty::Club),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpochMetric {
    pub epoch: usize,
    pub stage_label: String,
    pub optimizer_steps_cumulative: u64,
    pub mean_policy_loss: f32,
    pub mean_value_loss: f32,
    pub mean_grad_norm: f32,
    pub val_policy_top1_acc: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeedTrainingResult {
    pub seed: u64,
    pub total_optimizer_steps: u64,
    pub epoch_metrics: Vec<EpochMetric>,
    pub weights: ModelWeightsV1,
}

#[derive(Debug, Clone)]
struct TrainingExample {
    state: MatchState,
    cands: Vec<ss_search::ShotCandidate>,
    target_probs: Vec<f32>,
    target_value: f32,
}

fn build_teacher_example(
    state: &MatchState,
    physics_cfg: &PhysicsConfig,
    noise: &ShotNoiseProfile,
    rng_seed: u64,
) -> Option<TrainingExample> {
    let cands = generate_candidates(state, 12);
    if cands.is_empty() {
        return None;
    }
    let actor = state.active_team();
    let base_u = evaluate_board_utility(state, actor);
    let mut scores = Vec::with_capacity(cands.len());
    let mut rng = ChaCha8Rng::from_seed(rng_seed);

    for cand in &cands {
        let mut sum_u = 0.0_f64;
        let trials = 3_usize;
        let mut ok = 0_usize;
        for _ in 0..trials {
            let ns = NoiseSample::sample(
                &mut rng,
                noise.sigma_x_cm,
                noise.sigma_angle_rad,
                noise.sigma_power_frac,
            );
            if let Ok(tr) = simulate_shot(state, &cand.intent, physics_cfg, ns) {
                let mut nxt = state.clone();
                if nxt.apply_shot_outcome(&cand.intent, &tr.outcome).is_ok() {
                    sum_u += evaluate_board_utility(&nxt, actor);
                    ok += 1;
                }
            }
        }
        let val = if ok > 0 {
            (sum_u / (ok as f64)) - base_u
        } else {
            -10.0
        };
        scores.push(val);
    }

    let max_s = scores.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let temp = 2.0_f64;
    let exps: Vec<f64> = scores.iter().map(|&s| ((s - max_s) / temp).exp()).collect();
    let sum_e = exps.iter().sum::<f64>().max(1e-12);
    let target_probs: Vec<f32> = exps.into_iter().map(|e| (e / sum_e) as f32).collect();

    // Value target normalized to [-1, 1] combining immediate lookahead and board standing
    let best_abs = base_u + max_s;
    let target_value = (best_abs / 25.0).tanh() as f32;

    Some(TrainingExample {
        state: state.clone(),
        cands,
        target_probs,
        target_value,
    })
}

/// Trains one independent PolicyValueNet from random initialization using the
/// 3-stage curriculum + self-play trajectories, respecting frozen splits.
pub fn train_single_seed(
    seed: u64,
    splits: &SplitRegistryV1,
    physics_cfg: &PhysicsConfig,
    cfg: &CurriculumConfig,
) -> SeedTrainingResult {
    assert!(splits.verify_disjoint(), "splits must be strictly disjoint before training");
    let mut net = PolicyValueNet::random_init(seed);
    let mut optim = AdamW::new(&net, cfg.learning_rate, cfg.weight_decay);
    let mut rng = ChaCha8Rng::from_seed(seed ^ 0xBADC_0FFE_E0DD_F00D);
    let mut metrics = Vec::with_capacity(cfg.epochs);

    // Precompute compact validation targets from splits.val (never touches held_out_test!)
    let val_examples: Vec<TrainingExample> = splits
        .val
        .iter()
        .take(24)
        .enumerate()
        .filter_map(|(i, lay)| {
            build_teacher_example(
                &lay.state,
                physics_cfg,
                &cfg.noise_profile,
                splits.split_seed ^ ((i as u64 + 1) * 997),
            )
        })
        .collect();

    for epoch in 0..cfg.epochs {
        let (target_stage, stage_label) = if epoch < cfg.epochs / 3 {
            (1_u8, "stage1-direct-bank".to_string())
        } else if epoch < (2 * cfg.epochs) / 3 {
            (2_u8, "stage2-queen-tactics".to_string())
        } else {
            (3_u8, "stage3-selfplay-curriculum".to_string())
        };

        // Cosine learning rate decay
        let prog = (epoch as f32) / (cfg.epochs.max(1) as f32);
        optim.lr = cfg.learning_rate * (0.2 + 0.8 * 0.5 * (1.0 + (core::f32::consts::PI * prog).cos()));

        // Collect training examples from frozen train split (+ self-play rollouts in stage 3)
        let mut stage_layouts: Vec<&MatchState> = splits
            .train
            .iter()
            .filter(|l| l.stage <= target_stage)
            .map(|l| &l.state)
            .collect();
        if stage_layouts.is_empty() {
            stage_layouts = splits.train.iter().map(|l| &l.state).collect();
        }

        let mut examples = Vec::with_capacity(cfg.samples_per_epoch);
        for s_idx in 0..cfg.samples_per_epoch {
            let pick = (rng.next_u64() as usize) % stage_layouts.len();
            let mut cur = stage_layouts[pick].clone();

            // In Stage 3, play 1-3 self-play moves before collecting sample
            if target_stage == 3 && s_idx % 2 == 1 {
                for ply in 0..2 {
                    if matches!(
                        cur.phase,
                        MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
                    ) {
                        break;
                    }
                    let cands = generate_candidates(&cur, 10);
                    if cands.is_empty() {
                        break;
                    }
                    let sf = extract_state_features(&cur, &physics_cfg.surface, &cfg.noise_profile);
                    let cfs: Vec<_> = cands.iter().map(|c| extract_candidate_features(&cur, c)).collect();
                    let cache = net.forward(&sf, &cfs);
                    let probs = softmax(&cache.logits);
                    let mut chosen_idx = 0;
                    let mut best_p = -1.0_f32;
                    for (ci, &p) in probs.iter().enumerate() {
                        if p > best_p {
                            best_p = p;
                            chosen_idx = ci;
                        }
                    }
                    let ns = NoiseSample::sample(
                        &mut rng,
                        cfg.noise_profile.sigma_x_cm,
                        cfg.noise_profile.sigma_angle_rad,
                        cfg.noise_profile.sigma_power_frac,
                    );
                    if let Ok(tr) = simulate_shot(&cur, &cands[chosen_idx].intent, physics_cfg, ns) {
                        let _ = cur.apply_shot_outcome(&cands[chosen_idx].intent, &tr.outcome);
                    } else {
                        break;
                    }
                    let _ = ply;
                }
            }

            if !matches!(
                cur.phase,
                MatchPhase::BoardComplete { .. } | MatchPhase::MatchComplete { .. }
            ) {
                if let Some(ex) = build_teacher_example(
                    &cur,
                    physics_cfg,
                    &cfg.noise_profile,
                    seed ^ (((epoch * 1024 + s_idx) as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
                ) {
                    examples.push(ex);
                }
            }
        }

        let mut p_loss_sum = 0.0_f32;
        let mut v_loss_sum = 0.0_f32;
        let mut g_norm_sum = 0.0_f32;
        let mut n_batches = 0_usize;

        for chunk in examples.chunks(cfg.batch_size.max(1)) {
            let mut batch_grads = NetGrads::zero_like(&net);
            for ex in chunk {
                let sf = extract_state_features(&ex.state, &physics_cfg.surface, &cfg.noise_profile);
                let cfs: Vec<_> = ex
                    .cands
                    .iter()
                    .map(|c| extract_candidate_features(&ex.state, c))
                    .collect();
                let cache = net.forward(&sf, &cfs);
                let (pl, vl) = net.backward_sample(
                    &cache,
                    &ex.target_probs,
                    ex.target_value,
                    cfg.policy_loss_weight,
                    cfg.value_loss_weight,
                    &mut batch_grads,
                );
                p_loss_sum += pl;
                v_loss_sum += vl;
            }
            batch_grads.scale(1.0 / (chunk.len() as f32));
            let gn = optim.step(&mut net, &batch_grads);
            g_norm_sum += gn;
            n_batches += 1;
        }

        // Validation accuracy on frozen validation split
        let mut top1_ok = 0_usize;
        for vex in &val_examples {
            let sf = extract_state_features(&vex.state, &physics_cfg.surface, &cfg.noise_profile);
            let cfs: Vec<_> = vex
                .cands
                .iter()
                .map(|c| extract_candidate_features(&vex.state, c))
                .collect();
            let cache = net.forward(&sf, &cfs);
            let pred_idx = cache
                .logits
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(i, _)| i)
                .unwrap_or(0);
            let tgt_idx = vex
                .target_probs
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .map(|(i, _)| i)
                .unwrap_or(0);
            if pred_idx == tgt_idx {
                top1_ok += 1;
            }
        }

        let n_ex = examples.len().max(1) as f32;
        metrics.push(EpochMetric {
            epoch: epoch + 1,
            stage_label,
            optimizer_steps_cumulative: optim.step_count,
            mean_policy_loss: p_loss_sum / n_ex,
            mean_value_loss: v_loss_sum / n_ex,
            mean_grad_norm: g_norm_sum / (n_batches.max(1) as f32),
            val_policy_top1_acc: if val_examples.is_empty() {
                0.0
            } else {
                (top1_ok as f32) / (val_examples.len() as f32)
            },
        });
    }

    let _ = optimize_shot_continuous; // referenced for parity in eval module
    let digest = net.weights_sha256();
    SeedTrainingResult {
        seed,
        total_optimizer_steps: optim.step_count,
        epoch_metrics: metrics,
        weights: ModelWeightsV1 {
            schema_version: 1,
            seed,
            optimizer_steps: optim.step_count,
            weights_sha256: digest,
            net,
        },
    }
}
