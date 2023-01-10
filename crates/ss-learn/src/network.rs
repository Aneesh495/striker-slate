use serde::{Deserialize, Serialize};
use ss_math::{sha256_hex, ChaCha8Rng};

use crate::features::{StateFeatures, CAND_FEAT_DIM, COIN_FEAT_DIM, GLOBAL_FEAT_DIM};

pub const COIN_HID: usize = 32;
pub const STATE_LATENT: usize = 48;
pub const HEAD_HID: usize = 32;

/// Dense linear layer `y = x W^T + b` stored row-major (`out_dim x in_dim`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LinearLayer {
    pub in_dim: usize,
    pub out_dim: usize,
    pub weight: Vec<f32>,
    pub bias: Vec<f32>,
}

impl LinearLayer {
    pub fn init_he(in_dim: usize, out_dim: usize, rng: &mut ChaCha8Rng) -> Self {
        let scale = (2.0 / (in_dim.max(1) as f64)).sqrt() as f32;
        let weight = (0..(out_dim * in_dim))
            .map(|_| (rng.next_normal() as f32) * scale)
            .collect();
        let bias = vec![0.0; out_dim];
        Self {
            in_dim,
            out_dim,
            weight,
            bias,
        }
    }

    pub fn forward(&self, x: &[f32]) -> Vec<f32> {
        debug_assert_eq!(x.len(), self.in_dim);
        let mut out = self.bias.clone();
        for o in 0..self.out_dim {
            let row = &self.weight[o * self.in_dim..(o + 1) * self.in_dim];
            let mut sum = out[o];
            for i in 0..self.in_dim {
                sum += row[i] * x[i];
            }
            out[o] = sum;
        }
        out
    }

    pub fn backward(&self, x: &[f32], d_out: &[f32], g_w: &mut [f32], g_b: &mut [f32]) -> Vec<f32> {
        let mut d_x = vec![0.0_f32; self.in_dim];
        for o in 0..self.out_dim {
            let go = d_out[o];
            g_b[o] += go;
            let row_off = o * self.in_dim;
            for i in 0..self.in_dim {
                g_w[row_off + i] += go * x[i];
                d_x[i] += go * self.weight[row_off + i];
            }
        }
        d_x
    }

    pub fn num_params(&self) -> usize {
        self.weight.len() + self.bias.len()
    }
}

#[inline]
fn silu(x: f32) -> f32 {
    let s = 1.0 / (1.0 + (-x).exp());
    x * s
}

#[inline]
fn silu_grad(x: f32, d_y: f32) -> f32 {
    let s = 1.0 / (1.0 + (-x).exp());
    d_y * s * (1.0 + x * (1.0 - s))
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelWeightsV1 {
    pub schema_version: u32,
    pub seed: u64,
    pub optimizer_steps: u64,
    pub weights_sha256: String,
    pub net: PolicyValueNet,
}

/// DeepSets permutation-invariant coin encoder + state fusion + Value & Policy heads.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyValueNet {
    pub coin_fc1: LinearLayer, // COIN_FEAT_DIM -> COIN_HID
    pub coin_fc2: LinearLayer, // COIN_HID -> COIN_HID
    pub state_fc: LinearLayer, // (COIN_HID + GLOBAL_FEAT_DIM) -> STATE_LATENT
    pub val_fc1: LinearLayer,  // STATE_LATENT -> HEAD_HID
    pub val_out: LinearLayer,  // HEAD_HID -> 1
    pub pol_fc1: LinearLayer,  // (STATE_LATENT + CAND_FEAT_DIM) -> HEAD_HID
    pub pol_out: LinearLayer,  // HEAD_HID -> 1
}

#[derive(Debug, Clone)]
pub struct ForwardCache {
    pub coins: Vec<[f32; COIN_FEAT_DIM]>,
    pub coin_h1_pre: Vec<Vec<f32>>,
    pub coin_h1: Vec<Vec<f32>>,
    pub coin_h2_pre: Vec<Vec<f32>>,
    pub coin_h2: Vec<Vec<f32>>,
    pub state_in: Vec<f32>,
    pub state_pre: Vec<f32>,
    pub state_lat: Vec<f32>,
    pub val_h1_pre: Vec<f32>,
    pub val_h1: Vec<f32>,
    pub value: f32,
    pub cand_feats: Vec<[f32; CAND_FEAT_DIM]>,
    pub pol_in: Vec<Vec<f32>>,
    pub pol_h1_pre: Vec<Vec<f32>>,
    pub pol_h1: Vec<Vec<f32>>,
    pub logits: Vec<f32>,
}

/// Accumulates analytical gradients across all 7 dense layers.
#[derive(Debug, Clone)]
pub struct NetGrads {
    pub coin_fc1_w: Vec<f32>,
    pub coin_fc1_b: Vec<f32>,
    pub coin_fc2_w: Vec<f32>,
    pub coin_fc2_b: Vec<f32>,
    pub state_fc_w: Vec<f32>,
    pub state_fc_b: Vec<f32>,
    pub val_fc1_w: Vec<f32>,
    pub val_fc1_b: Vec<f32>,
    pub val_out_w: Vec<f32>,
    pub val_out_b: Vec<f32>,
    pub pol_fc1_w: Vec<f32>,
    pub pol_fc1_b: Vec<f32>,
    pub pol_out_w: Vec<f32>,
    pub pol_out_b: Vec<f32>,
}

impl NetGrads {
    pub fn zero_like(net: &PolicyValueNet) -> Self {
        Self {
            coin_fc1_w: vec![0.0; net.coin_fc1.weight.len()],
            coin_fc1_b: vec![0.0; net.coin_fc1.bias.len()],
            coin_fc2_w: vec![0.0; net.coin_fc2.weight.len()],
            coin_fc2_b: vec![0.0; net.coin_fc2.bias.len()],
            state_fc_w: vec![0.0; net.state_fc.weight.len()],
            state_fc_b: vec![0.0; net.state_fc.bias.len()],
            val_fc1_w: vec![0.0; net.val_fc1.weight.len()],
            val_fc1_b: vec![0.0; net.val_fc1.bias.len()],
            val_out_w: vec![0.0; net.val_out.weight.len()],
            val_out_b: vec![0.0; net.val_out.bias.len()],
            pol_fc1_w: vec![0.0; net.pol_fc1.weight.len()],
            pol_fc1_b: vec![0.0; net.pol_fc1.bias.len()],
            pol_out_w: vec![0.0; net.pol_out.weight.len()],
            pol_out_b: vec![0.0; net.pol_out.bias.len()],
        }
    }

    pub fn add_assign(&mut self, other: &Self) {
        let pairs: [(&mut [f32], &[f32]); 14] = [
            (&mut self.coin_fc1_w, &other.coin_fc1_w),
            (&mut self.coin_fc1_b, &other.coin_fc1_b),
            (&mut self.coin_fc2_w, &other.coin_fc2_w),
            (&mut self.coin_fc2_b, &other.coin_fc2_b),
            (&mut self.state_fc_w, &other.state_fc_w),
            (&mut self.state_fc_b, &other.state_fc_b),
            (&mut self.val_fc1_w, &other.val_fc1_w),
            (&mut self.val_fc1_b, &other.val_fc1_b),
            (&mut self.val_out_w, &other.val_out_w),
            (&mut self.val_out_b, &other.val_out_b),
            (&mut self.pol_fc1_w, &other.pol_fc1_w),
            (&mut self.pol_fc1_b, &other.pol_fc1_b),
            (&mut self.pol_out_w, &other.pol_out_w),
            (&mut self.pol_out_b, &other.pol_out_b),
        ];
        for (dst, src) in pairs {
            for (d, s) in dst.iter_mut().zip(src.iter()) {
                *d += *s;
            }
        }
    }

    pub fn scale(&mut self, k: f32) {
        let all: [&mut [f32]; 14] = [
            &mut self.coin_fc1_w,
            &mut self.coin_fc1_b,
            &mut self.coin_fc2_w,
            &mut self.coin_fc2_b,
            &mut self.state_fc_w,
            &mut self.state_fc_b,
            &mut self.val_fc1_w,
            &mut self.val_fc1_b,
            &mut self.val_out_w,
            &mut self.val_out_b,
            &mut self.pol_fc1_w,
            &mut self.pol_fc1_b,
            &mut self.pol_out_w,
            &mut self.pol_out_b,
        ];
        for slice in all {
            for v in slice {
                *v *= k;
            }
        }
    }
}

impl PolicyValueNet {
    pub fn random_init(seed: u64) -> Self {
        let mut rng = ChaCha8Rng::from_seed(seed);
        Self {
            coin_fc1: LinearLayer::init_he(COIN_FEAT_DIM, COIN_HID, &mut rng),
            coin_fc2: LinearLayer::init_he(COIN_HID, COIN_HID, &mut rng),
            state_fc: LinearLayer::init_he(COIN_HID + GLOBAL_FEAT_DIM, STATE_LATENT, &mut rng),
            val_fc1: LinearLayer::init_he(STATE_LATENT, HEAD_HID, &mut rng),
            val_out: LinearLayer::init_he(HEAD_HID, 1, &mut rng),
            pol_fc1: LinearLayer::init_he(STATE_LATENT + CAND_FEAT_DIM, HEAD_HID, &mut rng),
            pol_out: LinearLayer::init_he(HEAD_HID, 1, &mut rng),
        }
    }

    pub fn total_parameters(&self) -> usize {
        self.coin_fc1.num_params()
            + self.coin_fc2.num_params()
            + self.state_fc.num_params()
            + self.val_fc1.num_params()
            + self.val_out.num_params()
            + self.pol_fc1.num_params()
            + self.pol_out.num_params()
    }

    pub fn weights_sha256(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        sha256_hex(&bytes)
    }

    pub fn forward(&self, sf: &StateFeatures, cands: &[[f32; CAND_FEAT_DIM]]) -> ForwardCache {
        let n_coins = sf.coins.len().max(1);
        let mut coin_h1_pre = Vec::with_capacity(n_coins);
        let mut coin_h1 = Vec::with_capacity(n_coins);
        let mut coin_h2_pre = Vec::with_capacity(n_coins);
        let mut coin_h2 = Vec::with_capacity(n_coins);
        let mut pooled = vec![0.0_f32; COIN_HID];

        for c in &sf.coins {
            let p1 = self.coin_fc1.forward(c);
            let a1: Vec<f32> = p1.iter().map(|&x| silu(x)).collect();
            let p2 = self.coin_fc2.forward(&a1);
            let a2: Vec<f32> = p2.iter().map(|&x| silu(x)).collect();
            for k in 0..COIN_HID {
                pooled[k] += a2[k] / (n_coins as f32);
            }
            coin_h1_pre.push(p1);
            coin_h1.push(a1);
            coin_h2_pre.push(p2);
            coin_h2.push(a2);
        }

        let mut state_in = Vec::with_capacity(COIN_HID + GLOBAL_FEAT_DIM);
        state_in.extend_from_slice(&pooled);
        state_in.extend_from_slice(&sf.global);
        let state_pre = self.state_fc.forward(&state_in);
        let state_lat: Vec<f32> = state_pre.iter().map(|&x| silu(x)).collect();

        let val_h1_pre = self.val_fc1.forward(&state_lat);
        let val_h1: Vec<f32> = val_h1_pre.iter().map(|&x| silu(x)).collect();
        let val_raw = self.val_out.forward(&val_h1)[0];
        let value = val_raw.tanh();

        let mut pol_in = Vec::with_capacity(cands.len());
        let mut pol_h1_pre = Vec::with_capacity(cands.len());
        let mut pol_h1 = Vec::with_capacity(cands.len());
        let mut logits = Vec::with_capacity(cands.len());

        for cf in cands {
            let mut pin = Vec::with_capacity(STATE_LATENT + CAND_FEAT_DIM);
            pin.extend_from_slice(&state_lat);
            pin.extend_from_slice(cf);
            let p1 = self.pol_fc1.forward(&pin);
            let a1: Vec<f32> = p1.iter().map(|&x| silu(x)).collect();
            let logit = self.pol_out.forward(&a1)[0];
            pol_in.push(pin);
            pol_h1_pre.push(p1);
            pol_h1.push(a1);
            logits.push(logit);
        }

        ForwardCache {
            coins: sf.coins.clone(),
            coin_h1_pre,
            coin_h1,
            coin_h2_pre,
            coin_h2,
            state_in,
            state_pre,
            state_lat,
            val_h1_pre,
            val_h1,
            value,
            cand_feats: cands.to_vec(),
            pol_in,
            pol_h1_pre,
            pol_h1,
            logits,
        }
    }

    /// Computes Policy Cross-Entropy + Value MSE loss and accumulates exact backprop gradients.
    pub fn backward_sample(
        &self,
        cache: &ForwardCache,
        target_probs: &[f32],
        target_value: f32,
        policy_weight: f32,
        value_weight: f32,
        grads: &mut NetGrads,
    ) -> (f32, f32) {
        let mut d_state_lat = vec![0.0_f32; STATE_LATENT];

        // 1. Value MSE loss: 0.5 * (value - target_value)^2
        let v_err = cache.value - target_value;
        let v_loss = 0.5 * v_err * v_err;
        let d_val_raw = value_weight * v_err * (1.0 - cache.value * cache.value);
        let d_val_h1 = self.val_out.backward(
            &cache.val_h1,
            &[d_val_raw],
            &mut grads.val_out_w,
            &mut grads.val_out_b,
        );
        let d_val_h1_pre: Vec<f32> = cache
            .val_h1_pre
            .iter()
            .zip(d_val_h1.iter())
            .map(|(&x, &dy)| silu_grad(x, dy))
            .collect();
        let d_state_from_v = self.val_fc1.backward(
            &cache.state_lat,
            &d_val_h1_pre,
            &mut grads.val_fc1_w,
            &mut grads.val_fc1_b,
        );
        for k in 0..STATE_LATENT {
            d_state_lat[k] += d_state_from_v[k];
        }

        // 2. Policy soft cross-entropy loss: -sum target_p * log(softmax(logits))
        let mut p_loss = 0.0_f32;
        if !cache.logits.is_empty() && cache.logits.len() == target_probs.len() {
            let max_l = cache
                .logits
                .iter()
                .copied()
                .fold(f32::NEG_INFINITY, f32::max);
            let exps: Vec<f32> = cache.logits.iter().map(|&l| (l - max_l).exp()).collect();
            let sum_e: f32 = exps.iter().sum::<f32>().max(1e-12);
            for (c_idx, &e_val) in exps.iter().enumerate() {
                let p = e_val / sum_e;
                let tp = target_probs[c_idx];
                if tp > 1e-8 {
                    p_loss -= tp * (p.max(1e-8)).ln();
                }
                let d_logit = policy_weight * (p - tp);
                let d_ph1 = self.pol_out.backward(
                    &cache.pol_h1[c_idx],
                    &[d_logit],
                    &mut grads.pol_out_w,
                    &mut grads.pol_out_b,
                );
                let d_ph1_pre: Vec<f32> = cache.pol_h1_pre[c_idx]
                    .iter()
                    .zip(d_ph1.iter())
                    .map(|(&x, &dy)| silu_grad(x, dy))
                    .collect();
                let d_pin = self.pol_fc1.backward(
                    &cache.pol_in[c_idx],
                    &d_ph1_pre,
                    &mut grads.pol_fc1_w,
                    &mut grads.pol_fc1_b,
                );
                for k in 0..STATE_LATENT {
                    d_state_lat[k] += d_pin[k];
                }
            }
        }

        // 3. Backprop through state fusion and DeepSets coin pooling
        let d_state_pre: Vec<f32> = cache
            .state_pre
            .iter()
            .zip(d_state_lat.iter())
            .map(|(&x, &dy)| silu_grad(x, dy))
            .collect();
        let d_state_in = self.state_fc.backward(
            &cache.state_in,
            &d_state_pre,
            &mut grads.state_fc_w,
            &mut grads.state_fc_b,
        );

        let n_coins = cache.coins.len().max(1);
        let inv_n = 1.0 / (n_coins as f32);
        let d_coin_h2: Vec<f32> = d_state_in[..COIN_HID].iter().map(|&g| g * inv_n).collect();

        for i in 0..n_coins {
            let d_c2_pre: Vec<f32> = cache.coin_h2_pre[i]
                .iter()
                .zip(d_coin_h2.iter())
                .map(|(&x, &dy)| silu_grad(x, dy))
                .collect();
            let d_c1 = self.coin_fc2.backward(
                &cache.coin_h1[i],
                &d_c2_pre,
                &mut grads.coin_fc2_w,
                &mut grads.coin_fc2_b,
            );
            let d_c1_pre: Vec<f32> = cache.coin_h1_pre[i]
                .iter()
                .zip(d_c1.iter())
                .map(|(&x, &dy)| silu_grad(x, dy))
                .collect();
            let _ = self.coin_fc1.backward(
                &cache.coins[i],
                &d_c1_pre,
                &mut grads.coin_fc1_w,
                &mut grads.coin_fc1_b,
            );
        }

        (p_loss, v_loss)
    }
}

pub fn softmax(logits: &[f32]) -> Vec<f32> {
    if logits.is_empty() {
        return Vec::new();
    }
    let m = logits.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    let exps: Vec<f32> = logits.iter().map(|&l| (l - m).exp()).collect();
    let s = exps.iter().sum::<f32>().max(1e-12);
    exps.into_iter().map(|v| v / s).collect()
}
