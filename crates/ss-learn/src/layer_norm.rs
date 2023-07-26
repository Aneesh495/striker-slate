use serde::{Deserialize, Serialize};

/// Learnable Layer Normalization across feature dimension `D` (`y = gamma * (x - mu)/sigma + beta`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LayerNorm {
    pub dim: usize,
    pub eps: f32,
    pub gamma: Vec<f32>,
    pub beta: Vec<f32>,
}

#[derive(Debug, Clone)]
pub struct LayerNormCache {
    pub x_hat: Vec<f32>,
    pub inv_std: f32,
}

impl LayerNorm {
    pub fn new(dim: usize) -> Self {
        Self {
            dim,
            eps: 1e-5,
            gamma: vec![1.0; dim],
            beta: vec![0.0; dim],
        }
    }

    pub fn forward(&self, x: &[f32]) -> (Vec<f32>, LayerNormCache) {
        debug_assert_eq!(x.len(), self.dim);
        let n = self.dim.max(1) as f32;
        let mean = x.iter().sum::<f32>() / n;
        let var = x.iter().map(|v| (v - mean) * (v - mean)).sum::<f32>() / n;
        let inv_std = 1.0 / (var + self.eps).sqrt();

        let mut x_hat = Vec::with_capacity(self.dim);
        let mut y = Vec::with_capacity(self.dim);
        for i in 0..self.dim {
            let xh = (x[i] - mean) * inv_std;
            x_hat.push(xh);
            y.push(self.gamma[i] * xh + self.beta[i]);
        }
        (y, LayerNormCache { x_hat, inv_std })
    }

    /// Exact analytical backward pass returning `dL/dx` and accumulating `d_gamma`, `d_beta`.
    pub fn backward(
        &self,
        cache: &LayerNormCache,
        d_y: &[f32],
        d_gamma: &mut [f32],
        d_beta: &mut [f32],
    ) -> Vec<f32> {
        let n = self.dim.max(1) as f32;
        let mut sum_dxh = 0.0_f32;
        let mut sum_dxh_xh = 0.0_f32;

        let mut d_xh = vec![0.0_f32; self.dim];
        for i in 0..self.dim {
            d_gamma[i] += d_y[i] * cache.x_hat[i];
            d_beta[i] += d_y[i];
            let v = d_y[i] * self.gamma[i];
            d_xh[i] = v;
            sum_dxh += v;
            sum_dxh_xh += v * cache.x_hat[i];
        }

        let mut d_x = vec![0.0_f32; self.dim];
        for i in 0..self.dim {
            d_x[i] = (cache.inv_std / n) * (n * d_xh[i] - sum_dxh - cache.x_hat[i] * sum_dxh_xh);
        }
        d_x
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layer_norm_backward_matches_finite_differences() {
        let mut ln = LayerNorm::new(5);
        ln.gamma = vec![1.2, 0.8, 1.5, 0.9, 1.1];
        ln.beta = vec![0.1, -0.2, 0.05, 0.0, 0.3];
        let x = vec![0.4, -1.1, 2.3, 0.7, -0.5];
        let target_w = vec![0.3, -0.7, 0.5, 0.2, -0.4];

        let (y, cache) = ln.forward(&x);
        let loss = |v: &[f32]| -> f32 {
            let (out, _) = ln.forward(v);
            out.iter().zip(target_w.iter()).map(|(a, b)| a * b).sum()
        };
        let _ = y;
        let mut dg = vec![0.0; 5];
        let mut db = vec![0.0; 5];
        let dx = ln.backward(&cache, &target_w, &mut dg, &mut db);

        let h = 1e-3_f32;
        for i in 0..5 {
            let mut xp = x.clone();
            let mut xm = x.clone();
            xp[i] += h;
            xm[i] -= h;
            let fd = (loss(&xp) - loss(&xm)) / (2.0 * h);
            assert!(
                (dx[i] - fd).abs() < 1e-3,
                "dim {i}: analytical {} vs fd {fd}",
                dx[i]
            );
        }
    }
}
