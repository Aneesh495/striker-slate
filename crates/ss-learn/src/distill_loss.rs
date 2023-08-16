use serde::{Deserialize, Serialize};
use ss_math::ChaCha8Rng;

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, NetGrads, PolicyValueNet};
use crate::optim::AdamW;
use crate::replay_buffer::PrioritizedReplayBuffer;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistillationStepMetrics {
    pub steps_applied: usize,
    pub mean_kl_loss: f32,
    pub mean_value_mse: f32,
    pub mean_grad_norm: f32,
}

/// Computes `KL(target_probs || softmax(student_logits / temp))` and its exact gradient
/// w.r.t. student logits for temperature-scaled policy distillation.
pub fn kl_policy_loss_and_grad(
    student_logits: &[f32],
    target_probs: &[f32],
    temperature: f32,
) -> (f32, Vec<f32>) {
    let tau = temperature.max(0.1);
    let scaled: Vec<f32> = student_logits.iter().map(|&z| z / tau).collect();
    let p_stu = softmax(&scaled);

    let mut kl = 0.0_f32;
    let mut d_logits = Vec::with_capacity(student_logits.len());
    for (&qt, &ps) in target_probs.iter().zip(p_stu.iter()) {
        let q = qt.max(1e-8);
        let p = ps.max(1e-8);
        kl += qt * (q / p).ln();
        d_logits.push((ps - qt) / tau);
    }
    (kl.max(0.0), d_logits)
}

/// Runs a mini-batch prioritized experience replay update combining temperature-scaled
/// KL policy distillation with Huber-clamped value regression.
pub fn train_distillation_minibatch(
    net: &mut PolicyValueNet,
    opt: &mut AdamW,
    buffer: &PrioritizedReplayBuffer,
    surface: &ss_physics::SurfaceProfile,
    noise: &ss_search::ShotNoiseProfile,
    batch_size: usize,
    temperature: f32,
    seed: u64,
) -> DistillationStepMetrics {
    let mut rng = ChaCha8Rng::from_seed(seed);
    let samples = buffer.sample_batch(batch_size.max(1), &mut rng);
    if samples.is_empty() {
        return DistillationStepMetrics {
            steps_applied: 0,
            mean_kl_loss: 0.0,
            mean_value_mse: 0.0,
            mean_grad_norm: 0.0,
        };
    }

    let mut grads = NetGrads::zero_like(net);
    let mut kl_sum = 0.0_f32;
    let mut val_sum = 0.0_f32;
    let tau = temperature.max(0.1);

    for (_idx, is_w, exp) in &samples {
        let sf = extract_state_features(&exp.state, surface, noise);
        let cf: Vec<_> = exp
            .candidates
            .iter()
            .map(|c| extract_candidate_features(&exp.state, c))
            .collect();
        if cf.is_empty() || cf.len() != exp.target_probs.len() {
            continue;
        }
        let cache = net.forward(&sf, &cf);
        let (kl, _) = kl_policy_loss_and_grad(&cache.logits, &exp.target_probs, tau);
        kl_sum += kl;

        let (_, v_mse) =
            net.backward_sample(&cache, &exp.target_probs, exp.td_target_value, *is_w / tau, *is_w, &mut grads);
        val_sum += v_mse;
    }

    let n = samples.len().max(1) as f32;
    grads.scale(1.0 / n);
    let g_norm = opt.step(net, &grads);

    DistillationStepMetrics {
        steps_applied: samples.len(),
        mean_kl_loss: kl_sum / n,
        mean_value_mse: val_sum / n,
        mean_grad_norm: g_norm,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kl_policy_gradient_vanishes_at_exact_target_distribution() {
        let logits = vec![1.0_f32, 2.0, 0.5];
        let probs = softmax(&logits);
        let (kl, grads) = kl_policy_loss_and_grad(&logits, &probs, 1.0);
        assert!(kl < 1e-5);
        assert!(grads.iter().all(|g| g.abs() < 1e-5));
    }
}
