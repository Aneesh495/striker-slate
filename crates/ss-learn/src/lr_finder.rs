use serde::{Deserialize, Serialize};
use ss_math::ChaCha8Rng;
use ss_physics::SurfaceProfile;
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::distill_loss::kl_policy_loss_and_grad;
use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{NetGrads, PolicyValueNet};
use crate::optim::AdamW;
use crate::splits::FrozenLayout;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LrRangePoint {
    pub step: usize,
    pub lr: f32,
    pub total_loss: f32,
    pub weight_l2_norm: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LrFinderReport {
    pub suggested_lr: f32,
    pub points: Vec<LrRangePoint>,
}

/// Performs an exponential learning-rate sweep (`lr_start -> lr_end`) over a small
/// curriculum layout slice, selecting the steepest-descent stable learning rate.
pub fn run_exponential_lr_range_test(
    layouts: &[FrozenLayout],
    lr_start: f32,
    lr_end: f32,
    steps: usize,
    seed: u64,
) -> LrFinderReport {
    let mut net = PolicyValueNet::random_init(seed);
    let mut opt = AdamW::new(&net, lr_start, 1e-4);
    let surf = SurfaceProfile::tournament_powdered();
    let noise = ShotNoiseProfile::zero();
    let mut rng = ChaCha8Rng::from_seed(seed ^ 0x55AA);
    let n_steps = steps.max(4);
    let mult = (lr_end / lr_start.max(1e-6)).powf(1.0 / ((n_steps - 1).max(1) as f32));

    let mut lr = lr_start;
    let mut points = Vec::with_capacity(n_steps);
    let mut best_lr = lr_start;
    let mut best_smoothed = f32::INFINITY;
    let mut ema_loss = 0.0_f32;

    for step in 0..n_steps {
        opt.lr = lr;
        let idx = (rng.next_u64() as usize) % layouts.len().max(1);
        let st = &layouts[idx].state;
        let cands = generate_candidates(st, 6);
        let mut loss_val = 0.0_f32;

        if !cands.is_empty() {
            let sf = extract_state_features(st, &surf, &noise);
            let cf: Vec<_> = cands.iter().map(|c| extract_candidate_features(st, c)).collect();
            let cache = net.forward(&sf, &cf);

            let max_p = cands
                .iter()
                .map(|c| c.heuristic_prior as f32)
                .fold(f32::NEG_INFINITY, f32::max);
            let exps: Vec<f32> = cands
                .iter()
                .map(|c| ((c.heuristic_prior as f32 - max_p).clamp(-10.0, 10.0)).exp())
                .collect();
            let z: f32 = exps.iter().sum::<f32>().max(1e-6);
            let target_p: Vec<f32> = exps.into_iter().map(|v| v / z).collect();
            let (kl, _) = kl_policy_loss_and_grad(&cache.logits, &target_p, 1.0);

            let mut grads = NetGrads::zero_like(&net);
            let (_, vmse) = net.backward_sample(&cache, &target_p, 0.0, 1.0, 0.5, &mut grads);
            let _ = opt.step(&mut net, &grads);
            loss_val = kl + vmse;
        }

        ema_loss = if step == 0 {
            loss_val
        } else {
            0.7 * ema_loss + 0.3 * loss_val
        };
        if ema_loss < best_smoothed {
            best_smoothed = ema_loss;
            best_lr = (lr * 0.4).max(lr_start);
        }

        let w_norm = net
            .state_fc
            .weight
            .iter()
            .map(|w| w * w)
            .sum::<f32>()
            .sqrt();
        points.push(LrRangePoint {
            step,
            lr,
            total_loss: loss_val,
            weight_l2_norm: w_norm,
        });
        lr *= mult;
    }

    LrFinderReport {
        suggested_lr: best_lr,
        points,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::splits::build_frozen_splits;
    use ss_rules::BoardSpec;

    #[test]
    fn lr_range_test_sweeps_exponential_schedule_and_suggests_lr() {
        let spec = BoardSpec::icf_standard();
        let splits = build_frozen_splits(&spec, 42, 6, 2, 2);
        let rep = run_exponential_lr_range_test(&splits.train, 1e-4, 1e-2, 8, 123);
        assert_eq!(rep.points.len(), 8);
        assert!(rep.suggested_lr >= 1e-4 && rep.suggested_lr <= 1e-2);
    }
}
