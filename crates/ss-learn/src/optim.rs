use crate::network::{NetGrads, PolicyValueNet};

/// Stateful AdamW optimizer with decoupled weight decay and global gradient clipping.
#[derive(Debug, Clone)]
pub struct AdamW {
    pub step_count: u64,
    pub lr: f32,
    pub beta1: f32,
    pub beta2: f32,
    pub eps: f32,
    pub weight_decay: f32,
    pub max_grad_norm: f32,
    m: Vec<f32>,
    v: Vec<f32>,
}

impl AdamW {
    pub fn new(net: &PolicyValueNet, lr: f32, weight_decay: f32) -> Self {
        let n = net.total_parameters();
        Self {
            step_count: 0,
            lr,
            beta1: 0.9,
            beta2: 0.999,
            eps: 1e-8,
            weight_decay,
            max_grad_norm: 2.0,
            m: vec![0.0; n],
            v: vec![0.0; n],
        }
    }

    pub fn step(&mut self, net: &mut PolicyValueNet, grads: &NetGrads) -> f32 {
        self.step_count += 1;
        let t = self.step_count as i32;
        let bc1 = 1.0 - self.beta1.powi(t);
        let bc2 = 1.0 - self.beta2.powi(t);

        let grad_slices: [&[f32]; 14] = [
            &grads.coin_fc1_w,
            &grads.coin_fc1_b,
            &grads.coin_fc2_w,
            &grads.coin_fc2_b,
            &grads.state_fc_w,
            &grads.state_fc_b,
            &grads.val_fc1_w,
            &grads.val_fc1_b,
            &grads.val_out_w,
            &grads.val_out_b,
            &grads.pol_fc1_w,
            &grads.pol_fc1_b,
            &grads.pol_out_w,
            &grads.pol_out_b,
        ];

        let mut norm_sq = 0.0_f32;
        for s in grad_slices {
            for &g in s {
                norm_sq += g * g;
            }
        }
        let grad_norm = norm_sq.sqrt();
        let clip_scale = if grad_norm > self.max_grad_norm {
            self.max_grad_norm / grad_norm
        } else {
            1.0
        };

        let mut offset = 0_usize;
        let mut apply_slice = |params: &mut [f32], g_slice: &[f32], decay: bool| {
            for (p, &g_raw) in params.iter_mut().zip(g_slice.iter()) {
                let g = g_raw * clip_scale;
                let idx = offset;
                offset += 1;
                self.m[idx] = self.beta1 * self.m[idx] + (1.0 - self.beta1) * g;
                self.v[idx] = self.beta2 * self.v[idx] + (1.0 - self.beta2) * g * g;
                let m_hat = self.m[idx] / bc1;
                let v_hat = self.v[idx] / bc2;
                if decay {
                    *p -= self.lr * self.weight_decay * (*p);
                }
                *p -= self.lr * m_hat / (v_hat.sqrt() + self.eps);
            }
        };

        apply_slice(&mut net.coin_fc1.weight, &grads.coin_fc1_w, true);
        apply_slice(&mut net.coin_fc1.bias, &grads.coin_fc1_b, false);
        apply_slice(&mut net.coin_fc2.weight, &grads.coin_fc2_w, true);
        apply_slice(&mut net.coin_fc2.bias, &grads.coin_fc2_b, false);
        apply_slice(&mut net.state_fc.weight, &grads.state_fc_w, true);
        apply_slice(&mut net.state_fc.bias, &grads.state_fc_b, false);
        apply_slice(&mut net.val_fc1.weight, &grads.val_fc1_w, true);
        apply_slice(&mut net.val_fc1.bias, &grads.val_fc1_b, false);
        apply_slice(&mut net.val_out.weight, &grads.val_out_w, true);
        apply_slice(&mut net.val_out.bias, &grads.val_out_b, false);
        apply_slice(&mut net.pol_fc1.weight, &grads.pol_fc1_w, true);
        apply_slice(&mut net.pol_fc1.bias, &grads.pol_fc1_b, false);
        apply_slice(&mut net.pol_out.weight, &grads.pol_out_w, true);
        apply_slice(&mut net.pol_out.bias, &grads.pol_out_b, false);

        grad_norm
    }
}
