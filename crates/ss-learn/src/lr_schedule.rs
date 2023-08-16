use serde::{Deserialize, Serialize};

use crate::network::PolicyValueNet;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct CosineWarmupSchedule {
    pub base_lr: f32,
    pub min_lr: f32,
    pub warmup_steps: usize,
    pub total_steps: usize,
}

impl CosineWarmupSchedule {
    pub fn new(base_lr: f32, min_lr: f32, warmup_steps: usize, total_steps: usize) -> Self {
        Self {
            base_lr,
            min_lr: min_lr.min(base_lr),
            warmup_steps,
            total_steps: total_steps.max(warmup_steps + 1),
        }
    }

    pub fn lr_at(&self, step: usize) -> f32 {
        if step < self.warmup_steps && self.warmup_steps > 0 {
            return self.base_lr * ((step + 1) as f32 / self.warmup_steps as f32);
        }
        let decay_steps = (self.total_steps - self.warmup_steps).max(1) as f32;
        let progress = ((step.saturating_sub(self.warmup_steps)) as f32 / decay_steps).clamp(0.0, 1.0);
        let cosine = 0.5 * (1.0 + (core::f32::consts::PI * progress).cos());
        self.min_lr + (self.base_lr - self.min_lr) * cosine
    }
}

/// Exponential Moving Average (Polyak averaging) shadow weights for smoother held-out evaluation.
#[derive(Debug, Clone)]
pub struct EmaWeightShadow {
    pub decay: f32,
    pub shadow_net: PolicyValueNet,
    pub updates: usize,
}

impl EmaWeightShadow {
    pub fn from_initial(net: &PolicyValueNet, decay: f32) -> Self {
        Self {
            decay: decay.clamp(0.5, 0.9999),
            shadow_net: net.clone(),
            updates: 0,
        }
    }

    pub fn update(&mut self, live: &PolicyValueNet) {
        self.updates += 1;
        let d = self.decay;
        let blend_layer = |dst_w: &mut [f32], src_w: &[f32], dst_b: &mut [f32], src_b: &[f32]| {
            for (dw, &sw) in dst_w.iter_mut().zip(src_w.iter()) {
                *dw = d * (*dw) + (1.0 - d) * sw;
            }
            for (db, &sb) in dst_b.iter_mut().zip(src_b.iter()) {
                *db = d * (*db) + (1.0 - d) * sb;
            }
        };

        blend_layer(
            &mut self.shadow_net.coin_fc1.weight,
            &live.coin_fc1.weight,
            &mut self.shadow_net.coin_fc1.bias,
            &live.coin_fc1.bias,
        );
        blend_layer(
            &mut self.shadow_net.coin_fc2.weight,
            &live.coin_fc2.weight,
            &mut self.shadow_net.coin_fc2.bias,
            &live.coin_fc2.bias,
        );
        blend_layer(
            &mut self.shadow_net.state_fc.weight,
            &live.state_fc.weight,
            &mut self.shadow_net.state_fc.bias,
            &live.state_fc.bias,
        );
        blend_layer(
            &mut self.shadow_net.val_fc1.weight,
            &live.val_fc1.weight,
            &mut self.shadow_net.val_fc1.bias,
            &live.val_fc1.bias,
        );
        blend_layer(
            &mut self.shadow_net.val_out.weight,
            &live.val_out.weight,
            &mut self.shadow_net.val_out.bias,
            &live.val_out.bias,
        );
        blend_layer(
            &mut self.shadow_net.pol_fc1.weight,
            &live.pol_fc1.weight,
            &mut self.shadow_net.pol_fc1.bias,
            &live.pol_fc1.bias,
        );
        blend_layer(
            &mut self.shadow_net.pol_out.weight,
            &live.pol_out.weight,
            &mut self.shadow_net.pol_out.bias,
            &live.pol_out.bias,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cosine_schedule_ramps_up_and_decays_smoothly() {
        let sched = CosineWarmupSchedule::new(1e-3, 1e-5, 10, 100);
        let lr0 = sched.lr_at(0);
        let lr9 = sched.lr_at(9);
        let lr50 = sched.lr_at(50);
        let lr100 = sched.lr_at(100);
        assert!(lr0 < lr9);
        assert!((lr9 - 1e-3).abs() < 1e-6);
        assert!(lr50 < lr9 && lr50 > lr100);
        assert!((lr100 - 1e-5).abs() < 1e-6);
    }
}
