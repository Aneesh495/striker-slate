use serde::{Deserialize, Serialize};
use ss_physics::PhysicsConfig;
use ss_rules::MatchState;
use ss_search::{generate_candidates, ShotNoiseProfile};

use crate::features::{extract_candidate_features, extract_state_features};
use crate::network::{softmax, NetGrads, PolicyValueNet};
use crate::optim::AdamW;
use crate::td_lambda::{compute_gae_advantages, run_self_play_episode, SelfPlayStep};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PpoConfig {
    pub episodes_per_iter: usize,
    pub ppo_epochs: usize,
    pub clip_eps: f32,
    pub gamma: f32,
    pub gae_lambda: f32,
    pub value_coef: f32,
    pub entropy_coef: f32,
    pub kl_stop_thresh: f32,
    pub max_plies_per_episode: usize,
}

impl Default for PpoConfig {
    fn default() -> Self {
        Self {
            episodes_per_iter: 6,
            ppo_epochs: 3,
            clip_eps: 0.2,
            gamma: 0.97,
            gae_lambda: 0.95,
            value_coef: 0.5,
            entropy_coef: 0.02,
            kl_stop_thresh: 0.08,
            max_plies_per_episode: 24,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PpoIterMetrics {
    pub iter: usize,
    pub trajectories_collected: usize,
    pub total_steps: usize,
    pub mean_approx_kl: f32,
    pub mean_entropy: f32,
    pub mean_value_loss: f32,
    pub early_stopped_kl: bool,
}

/// Runs one full Proximal Policy Optimization (PPO-Clip) self-play iteration
/// over `initial_states`, computing GAE-lambda advantages, clipped surrogate
/// policy gradients, and KL-divergence early stopping.
pub fn train_ppo_iteration(
    iter_idx: usize,
    net: &mut PolicyValueNet,
    optim: &mut AdamW,
    initial_states: &[MatchState],
    physics_cfg: &PhysicsConfig,
    noise: &ShotNoiseProfile,
    cfg: &PpoConfig,
    seed: u64,
) -> PpoIterMetrics {
    let mut all_steps: Vec<(SelfPlayStep, f32, f32)> = Vec::new();
    let mut episodes_used = 0_usize;

    for ep in 0..cfg.episodes_per_iter.min(initial_states.len().max(1)) {
        let st = &initial_states[ep % initial_states.len()];
        let (steps, _sum) = run_self_play_episode(
            st,
            net,
            physics_cfg,
            noise,
            1.0,
            cfg.max_plies_per_episode,
            seed ^ (((iter_idx * 1024 + ep + 1) as u64).wrapping_mul(0x9E37_79B9)),
        );
        if steps.is_empty() {
            continue;
        }
        episodes_used += 1;
        let (advs, rets) = compute_gae_advantages(&steps, cfg.gamma, cfg.gae_lambda);
        for ((s, a), r) in steps.into_iter().zip(advs).zip(rets) {
            all_steps.push((s, a, r));
        }
    }

    if all_steps.is_empty() {
        return PpoIterMetrics {
            iter: iter_idx,
            trajectories_collected: 0,
            total_steps: 0,
            mean_approx_kl: 0.0,
            mean_entropy: 0.0,
            mean_value_loss: 0.0,
            early_stopped_kl: false,
        };
    }

    // Normalize advantages across rollout batch
    let n_f = all_steps.len() as f32;
    let mean_a: f32 = all_steps.iter().map(|x| x.1).sum::<f32>() / n_f;
    let var_a: f32 = all_steps
        .iter()
        .map(|x| (x.1 - mean_a) * (x.1 - mean_a))
        .sum::<f32>()
        / n_f;
    let std_a = var_a.sqrt().max(1e-5);
    for item in &mut all_steps {
        item.1 = (item.1 - mean_a) / std_a;
    }

    let mut last_kl = 0.0_f32;
    let mut last_ent = 0.0_f32;
    let mut last_vloss = 0.0_f32;
    let mut stopped_kl = false;

    for _epoch in 0..cfg.ppo_epochs {
        let mut grads = NetGrads::zero_like(net);
        let mut kl_sum = 0.0_f32;
        let mut ent_sum = 0.0_f32;
        let mut vl_sum = 0.0_f32;
        let mut count = 0_usize;

        for (step, adv, ret) in &all_steps {
            let cands = generate_candidates(&step.state, 12);
            if step.chosen_idx >= cands.len() {
                continue;
            }
            let sf = extract_state_features(&step.state, &physics_cfg.surface, noise);
            let cfs: Vec<_> = cands
                .iter()
                .map(|c| extract_candidate_features(&step.state, c))
                .collect();
            let cache = net.forward(&sf, &cfs);
            let probs = softmax(&cache.logits);
            let new_p = probs[step.chosen_idx].max(1e-7);
            let old_p = step.action_prob.max(1e-7);
            let ratio = new_p / old_p;
            let approx_kl = (old_p / new_p).ln();
            kl_sum += approx_kl;

            let ent: f32 = probs
                .iter()
                .map(|&p| if p > 1e-7 { -p * p.ln() } else { 0.0 })
                .sum();
            ent_sum += ent;

            // Clipped surrogate gradient weight
            let unclipped_inside = (ratio >= 1.0 - cfg.clip_eps && ratio <= 1.0 + cfg.clip_eps)
                || (*adv > 0.0 && ratio < 1.0 - cfg.clip_eps)
                || (*adv < 0.0 && ratio > 1.0 + cfg.clip_eps);
            let eff_weight = if unclipped_inside { ratio * (*adv) } else { 0.0 };

            let mut target_probs = vec![0.0_f32; cands.len()];
            target_probs[step.chosen_idx] = 1.0;
            let (_, vl) = net.backward_sample(
                &cache,
                &target_probs,
                *ret,
                eff_weight.clamp(-2.5, 2.5),
                cfg.value_coef,
                &mut grads,
            );
            vl_sum += vl;
            count += 1;
        }

        if count == 0 {
            break;
        }
        grads.scale(1.0 / (count as f32));
        optim.step(net, &grads);

        last_kl = kl_sum / (count as f32);
        last_ent = ent_sum / (count as f32);
        last_vloss = vl_sum / (count as f32);
        if last_kl.abs() > cfg.kl_stop_thresh {
            stopped_kl = true;
            break;
        }
    }

    PpoIterMetrics {
        iter: iter_idx,
        trajectories_collected: episodes_used,
        total_steps: all_steps.len(),
        mean_approx_kl: last_kl,
        mean_entropy: last_ent,
        mean_value_loss: last_vloss,
        early_stopped_kl: stopped_kl,
    }
}
