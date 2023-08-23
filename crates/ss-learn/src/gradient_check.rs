use serde::{Deserialize, Serialize};
use ss_physics::SurfaceProfile;
use ss_rules::{BoardSpec, GameMode, MatchState, RulesProfile};
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, NetGrads, PolicyValueNet};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GradientCheckResult {
    pub param_count_checked: usize,
    pub max_abs_error: f32,
    pub max_rel_error: f32,
    pub passed: bool,
}

/// Verifies analytical backpropagation gradients across Value & Policy heads against
/// symmetric central finite differences `(L(theta + eps) - L(theta - eps)) / (2 * eps)`.
pub fn verify_net_gradients_finite_diff(seed: u64) -> GradientCheckResult {
    let spec = BoardSpec::icf_standard();
    let st = MatchState::new(
        GameMode::BotVsBot,
        spec,
        RulesProfile::icf_official(false),
    )
    .unwrap();
    let surf = SurfaceProfile::tournament_powdered();
    let noise = ShotNoiseProfile::zero();
    let sf = extract_state_features(&st, &surf, &noise);
    let cands = generate_candidates(&st, 4);
    let cf: Vec<_> = cands.iter().map(|c| extract_candidate_features(&st, c)).collect();

    let mut net = PolicyValueNet::random_init(seed);
    let mut target_probs = vec![0.1; cf.len()];
    if !target_probs.is_empty() {
        target_probs[0] = 0.7;
        let sum: f32 = target_probs.iter().sum();
        for p in &mut target_probs {
            *p /= sum;
        }
    }
    let target_v = 0.35_f32;

    let cache = net.forward(&sf, &cf);
    let mut grads = NetGrads::zero_like(&net);
    let _ = net.backward_sample(&cache, &target_probs, target_v, 1.0, 1.0, &mut grads);

    let eval_loss = |n: &PolicyValueNet| -> f32 {
        let c = n.forward(&sf, &cf);
        let v_err = c.value - target_v;
        let v_loss = 0.5 * v_err * v_err;
        let probs = softmax(&c.logits);
        let p_loss: f32 = target_probs
            .iter()
            .zip(probs.iter())
            .map(|(&q, &p)| -q * p.max(1e-8).ln())
            .sum();
        v_loss + p_loss
    };

    let eps = 1e-3_f32;
    let mut checked = 0usize;
    let mut max_abs = 0.0_f32;
    let mut max_rel = 0.0_f32;

    let mut check_slice = |weights_getter: &dyn Fn(&mut PolicyValueNet) -> &mut [f32], grad_slice: &[f32]| {
        let len = grad_slice.len().min(6);
        for i in 0..len {
            let orig = weights_getter(&mut net)[i];
            weights_getter(&mut net)[i] = orig + eps;
            let lp = eval_loss(&net);
            weights_getter(&mut net)[i] = orig - eps;
            let lm = eval_loss(&net);
            weights_getter(&mut net)[i] = orig;
            let fd = (lp - lm) / (2.0 * eps);
            let g = grad_slice[i];
            let abs_e = (g - fd).abs();
            let rel_e = abs_e / g.abs().max(fd.abs()).max(1e-4);
            max_abs = max_abs.max(abs_e);
            max_rel = max_rel.max(rel_e);
            checked += 1;
        }
    };

    check_slice(&|n| &mut n.val_out.weight, &grads.val_out_w);
    check_slice(&|n| &mut n.pol_out.weight, &grads.pol_out_w);
    check_slice(&|n| &mut n.state_fc.weight, &grads.state_fc_w);
    check_slice(&|n| &mut n.coin_fc1.weight, &grads.coin_fc1_w);

    GradientCheckResult {
        param_count_checked: checked,
        max_abs_error: max_abs,
        max_rel_error: max_rel,
        passed: max_abs < 2e-2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analytical_net_grads_match_numerical_finite_diff() {
        let res = verify_net_gradients_finite_diff(17);
        assert!(res.param_count_checked >= 16);
        assert!(res.passed, "{:?}", res);
    }
}
