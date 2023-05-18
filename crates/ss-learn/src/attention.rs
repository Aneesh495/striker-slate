use serde::{Deserialize, Serialize};
use ss_math::ChaCha8Rng;

use crate::network::{softmax, LinearLayer};

/// Single-head scaled dot-product Self-Attention block over variable-length coin sets,
/// with exact forward cache and analytical backward gradients for Q, K, V, and output projections.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SelfAttentionBlock {
    pub dim: usize,
    pub w_q: LinearLayer,
    pub w_k: LinearLayer,
    pub w_v: LinearLayer,
    pub w_o: LinearLayer,
}

#[derive(Debug, Clone)]
pub struct AttnCache {
    pub inputs: Vec<Vec<f32>>,
    pub qs: Vec<Vec<f32>>,
    pub ks: Vec<Vec<f32>>,
    pub vs: Vec<Vec<f32>>,
    pub weights: Vec<Vec<f32>>,
    pub context: Vec<Vec<f32>>,
}

#[derive(Debug, Clone)]
pub struct AttnGrads {
    pub w_q_w: Vec<f32>,
    pub w_q_b: Vec<f32>,
    pub w_k_w: Vec<f32>,
    pub w_k_b: Vec<f32>,
    pub w_v_w: Vec<f32>,
    pub w_v_b: Vec<f32>,
    pub w_o_w: Vec<f32>,
    pub w_o_b: Vec<f32>,
}

impl AttnGrads {
    pub fn zero_like(blk: &SelfAttentionBlock) -> Self {
        Self {
            w_q_w: vec![0.0; blk.w_q.weight.len()],
            w_q_b: vec![0.0; blk.w_q.bias.len()],
            w_k_w: vec![0.0; blk.w_k.weight.len()],
            w_k_b: vec![0.0; blk.w_k.bias.len()],
            w_v_w: vec![0.0; blk.w_v.weight.len()],
            w_v_b: vec![0.0; blk.w_v.bias.len()],
            w_o_w: vec![0.0; blk.w_o.weight.len()],
            w_o_b: vec![0.0; blk.w_o.bias.len()],
        }
    }
}

impl SelfAttentionBlock {
    pub fn random_init(dim: usize, seed: u64) -> Self {
        let mut rng = ChaCha8Rng::from_seed(seed);
        Self {
            dim,
            w_q: LinearLayer::init_he(dim, dim, &mut rng),
            w_k: LinearLayer::init_he(dim, dim, &mut rng),
            w_v: LinearLayer::init_he(dim, dim, &mut rng),
            w_o: LinearLayer::init_he(dim, dim, &mut rng),
        }
    }

    pub fn forward(&self, tokens: &[Vec<f32>]) -> (Vec<Vec<f32>>, AttnCache) {
        let n = tokens.len();
        let inv_sqrt_d = 1.0 / (self.dim.max(1) as f32).sqrt();
        let qs: Vec<Vec<f32>> = tokens.iter().map(|t| self.w_q.forward(t)).collect();
        let ks: Vec<Vec<f32>> = tokens.iter().map(|t| self.w_k.forward(t)).collect();
        let vs: Vec<Vec<f32>> = tokens.iter().map(|t| self.w_v.forward(t)).collect();

        let mut weights = Vec::with_capacity(n);
        let mut context = Vec::with_capacity(n);
        let mut outputs = Vec::with_capacity(n);

        for i in 0..n {
            let mut logits = Vec::with_capacity(n);
            for j in 0..n {
                let mut dot = 0.0_f32;
                for d in 0..self.dim {
                    dot += qs[i][d] * ks[j][d];
                }
                logits.push(dot * inv_sqrt_d);
            }
            let w = softmax(&logits);
            let mut ctx = vec![0.0_f32; self.dim];
            for j in 0..n {
                let w_ij = w[j];
                for d in 0..self.dim {
                    ctx[d] += w_ij * vs[j][d];
                }
            }
            let proj = self.w_o.forward(&ctx);
            let mut res = vec![0.0_f32; self.dim];
            for d in 0..self.dim {
                res[d] = tokens[i][d] + proj[d];
            }
            weights.push(w);
            context.push(ctx);
            outputs.push(res);
        }

        let cache = AttnCache {
            inputs: tokens.to_vec(),
            qs,
            ks,
            vs,
            weights,
            context,
        };
        (outputs, cache)
    }

    pub fn backward(
        &self,
        cache: &AttnCache,
        d_outputs: &[Vec<f32>],
        grads: &mut AttnGrads,
    ) -> Vec<Vec<f32>> {
        let n = cache.inputs.len();
        let inv_sqrt_d = 1.0 / (self.dim.max(1) as f32).sqrt();
        let mut d_inputs = d_outputs.to_vec(); // residual pass-through

        let mut d_qs = vec![vec![0.0_f32; self.dim]; n];
        let mut d_ks = vec![vec![0.0_f32; self.dim]; n];
        let mut d_vs = vec![vec![0.0_f32; self.dim]; n];

        for i in 0..n {
            let d_ctx = self.w_o.backward(
                &cache.context[i],
                &d_outputs[i],
                &mut grads.w_o_w,
                &mut grads.w_o_b,
            );
            let mut d_w = vec![0.0_f32; n];
            for j in 0..n {
                let w_ij = cache.weights[i][j];
                for d in 0..self.dim {
                    d_vs[j][d] += w_ij * d_ctx[d];
                    d_w[j] += d_ctx[d] * cache.vs[j][d];
                }
            }
            // Softmax jacobian: d_logit_j = w_ij * (d_w_j - sum_m w_im * d_w_m)
            let dot_w: f32 = cache.weights[i]
                .iter()
                .zip(d_w.iter())
                .map(|(&w, &dw)| w * dw)
                .sum();
            for j in 0..n {
                let d_logit = cache.weights[i][j] * (d_w[j] - dot_w) * inv_sqrt_d;
                for d in 0..self.dim {
                    d_qs[i][d] += d_logit * cache.ks[j][d];
                    d_ks[j][d] += d_logit * cache.qs[i][d];
                }
            }
        }

        for i in 0..n {
            let d_xq = self.w_q.backward(
                &cache.inputs[i],
                &d_qs[i],
                &mut grads.w_q_w,
                &mut grads.w_q_b,
            );
            let d_xk = self.w_k.backward(
                &cache.inputs[i],
                &d_ks[i],
                &mut grads.w_k_w,
                &mut grads.w_k_b,
            );
            let d_xv = self.w_v.backward(
                &cache.inputs[i],
                &d_vs[i],
                &mut grads.w_v_w,
                &mut grads.w_v_b,
            );
            for d in 0..self.dim {
                d_inputs[i][d] += d_xq[d] + d_xk[d] + d_xv[d];
            }
        }

        d_inputs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn self_attention_backward_matches_finite_differences() {
        let blk = SelfAttentionBlock::random_init(4, 777);
        let tokens = vec![
            vec![0.3, -0.5, 0.2, 0.1],
            vec![-0.1, 0.4, 0.6, -0.2],
            vec![0.5, 0.1, -0.3, 0.4],
        ];
        let (out, cache) = blk.forward(&tokens);
        let d_out = vec![
            vec![1.0, 0.5, -0.2, 0.3],
            vec![-0.4, 0.8, 0.1, -0.5],
            vec![0.2, -0.3, 0.7, 0.2],
        ];
        let mut grads = AttnGrads::zero_like(&blk);
        let d_in = blk.backward(&cache, &d_out, &mut grads);

        let eps = 1e-4_f32;
        let loss_fn = |tok: &[Vec<f32>]| -> f32 {
            let (o, _) = blk.forward(tok);
            let mut s = 0.0;
            for i in 0..o.len() {
                for d in 0..o[i].len() {
                    s += o[i][d] * d_out[i][d];
                }
            }
            s
        };
        let _ = out;
        for i in 0..tokens.len() {
            for d in 0..4 {
                let mut t_p = tokens.clone();
                let mut t_m = tokens.clone();
                t_p[i][d] += eps;
                t_m[i][d] -= eps;
                let fd = (loss_fn(&t_p) - loss_fn(&t_m)) / (2.0 * eps);
                assert!((fd - d_in[i][d]).abs() < 2e-2, "fd={fd} analytic={}", d_in[i][d]);
            }
        }
    }
}
