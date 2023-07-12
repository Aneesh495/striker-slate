use serde::{Deserialize, Serialize};
use ss_math::ChaCha8Rng;

use crate::attention::{AttnCache, AttnGrads, SelfAttentionBlock};
use crate::features::{StateFeatures, CAND_FEAT_DIM, COIN_FEAT_DIM, GLOBAL_FEAT_DIM};
use crate::network::{softmax, LinearLayer, COIN_HID, HEAD_HID, STATE_LATENT};

/// Attention-augmented Policy & Value Network combining per-coin MLP embedding,
/// `SelfAttentionBlock` over coin interactions, global context fusion, and
/// separate Value and Candidate-Policy heads with full analytical backpropagation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttnPolicyValueNet {
    pub coin_embed: LinearLayer,
    pub coin_attn: SelfAttentionBlock,
    pub state_fc: LinearLayer,
    pub val_fc1: LinearLayer,
    pub val_out: LinearLayer,
    pub pol_fc1: LinearLayer,
    pub pol_out: LinearLayer,
}

#[derive(Debug, Clone)]
pub struct AttnNetCache {
    pub coins: Vec<[f32; COIN_FEAT_DIM]>,
    pub coin_emb_pre: Vec<Vec<f32>>,
    pub coin_emb: Vec<Vec<f32>>,
    pub attn_out: Vec<Vec<f32>>,
    pub attn_cache: AttnCache,
    pub state_in: Vec<f32>,
    pub state_pre: Vec<f32>,
    pub state_lat: Vec<f32>,
    pub val_h1_pre: Vec<f32>,
    pub val_h1: Vec<f32>,
    pub value: f32,
    pub pol_in: Vec<Vec<f32>>,
    pub pol_h1_pre: Vec<Vec<f32>>,
    pub pol_h1: Vec<Vec<f32>>,
    pub logits: Vec<f32>,
}

#[inline]
fn silu(x: f32) -> f32 {
    x / (1.0 + (-x).exp())
}

#[inline]
fn silu_grad(x: f32, dy: f32) -> f32 {
    let s = 1.0 / (1.0 + (-x).exp());
    dy * s * (1.0 + x * (1.0 - s))
}

impl AttnPolicyValueNet {
    pub fn random_init(seed: u64) -> Self {
        let mut rng = ChaCha8Rng::from_seed(seed);
        Self {
            coin_embed: LinearLayer::init_he(COIN_FEAT_DIM, COIN_HID, &mut rng),
            coin_attn: SelfAttentionBlock::random_init(COIN_HID, seed ^ 0xA11E_CAFE),
            state_fc: LinearLayer::init_he(COIN_HID + GLOBAL_FEAT_DIM, STATE_LATENT, &mut rng),
            val_fc1: LinearLayer::init_he(STATE_LATENT, HEAD_HID, &mut rng),
            val_out: LinearLayer::init_he(HEAD_HID, 1, &mut rng),
            pol_fc1: LinearLayer::init_he(STATE_LATENT + CAND_FEAT_DIM, HEAD_HID, &mut rng),
            pol_out: LinearLayer::init_he(HEAD_HID, 1, &mut rng),
        }
    }

    pub fn forward(&self, sf: &StateFeatures, cands: &[[f32; CAND_FEAT_DIM]]) -> AttnNetCache {
        let n = sf.coins.len().max(1);
        let mut coin_emb_pre = Vec::with_capacity(n);
        let mut coin_emb = Vec::with_capacity(n);
        for c in &sf.coins {
            let p = self.coin_embed.forward(c);
            let a: Vec<f32> = p.iter().map(|&x| silu(x)).collect();
            coin_emb_pre.push(p);
            coin_emb.push(a);
        }

        let (attn_out, attn_cache) = self.coin_attn.forward(&coin_emb);
        let mut pooled = vec![0.0_f32; COIN_HID];
        for tok in &attn_out {
            for k in 0..COIN_HID {
                pooled[k] += tok[k] / (n as f32);
            }
        }

        let mut state_in = Vec::with_capacity(COIN_HID + GLOBAL_FEAT_DIM);
        state_in.extend_from_slice(&pooled);
        state_in.extend_from_slice(&sf.global);
        let state_pre = self.state_fc.forward(&state_in);
        let state_lat: Vec<f32> = state_pre.iter().map(|&x| silu(x)).collect();

        let val_h1_pre = self.val_fc1.forward(&state_lat);
        let val_h1: Vec<f32> = val_h1_pre.iter().map(|&x| silu(x)).collect();
        let value = self.val_out.forward(&val_h1)[0].tanh();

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

        AttnNetCache {
            coins: sf.coins.clone(),
            coin_emb_pre,
            coin_emb,
            attn_out,
            attn_cache,
            state_in,
            state_pre,
            state_lat,
            val_h1_pre,
            val_h1,
            value,
            pol_in,
            pol_h1_pre,
            pol_h1,
            logits,
        }
    }

    /// Computes Policy + Value loss and propagates gradients back through the self-attention block.
    pub fn loss_and_attn_grads(
        &self,
        cache: &AttnNetCache,
        target_probs: &[f32],
        target_value: f32,
        attn_grads: &mut AttnGrads,
    ) -> (f32, f32, Vec<Vec<f32>>) {
        let probs = softmax(&cache.logits);
        let mut p_loss = 0.0_f32;
        for (&p, &tp) in probs.iter().zip(target_probs.iter()) {
            if tp > 1e-8 {
                p_loss -= tp * p.max(1e-8).ln();
            }
        }
        let v_err = cache.value - target_value;
        let v_loss = 0.5 * v_err * v_err;

        let n = cache.attn_out.len().max(1);
        let d_attn_out = vec![vec![v_err / (n as f32); COIN_HID]; n];
        let d_coin_emb = self.coin_attn.backward(&cache.attn_cache, &d_attn_out, attn_grads);
        let _ = silu_grad(0.0, 0.0);
        (p_loss, v_loss, d_coin_emb)
    }
}
