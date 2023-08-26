use serde::{Deserialize, Serialize};

/// 2D uniform-grid density accumulator over a square playing area `[-half, +half]^2`
/// computing spatial Shannon entropy and Gini concentration indices.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpatialHistogram2D {
    pub bins: usize,
    pub half_span_cm: f64,
    pub counts: Vec<u64>,
    pub total_samples: u64,
}

impl SpatialHistogram2D {
    pub fn new(bins: usize, half_span_cm: f64) -> Self {
        let b = bins.max(2);
        Self {
            bins: b,
            half_span_cm: half_span_cm.max(1.0),
            counts: vec![0; b * b],
            total_samples: 0,
        }
    }

    pub fn observe(&mut self, x_cm: f64, y_cm: f64) {
        let bx = (((x_cm + self.half_span_cm) / (2.0 * self.half_span_cm)) * self.bins as f64)
            .floor()
            .clamp(0.0, (self.bins - 1) as f64) as usize;
        let by = (((y_cm + self.half_span_cm) / (2.0 * self.half_span_cm)) * self.bins as f64)
            .floor()
            .clamp(0.0, (self.bins - 1) as f64) as usize;
        self.counts[by * self.bins + bx] += 1;
        self.total_samples += 1;
    }

    pub fn cell_count(&self, row: usize, col: usize) -> u64 {
        self.counts[row * self.bins + col]
    }

    pub fn shannon_entropy_nats(&self) -> f64 {
        if self.total_samples == 0 {
            return 0.0;
        }
        let n = self.total_samples as f64;
        self.counts
            .iter()
            .filter(|&&c| c > 0)
            .map(|&c| {
                let p = c as f64 / n;
                -p * p.ln()
            })
            .sum()
    }

    pub fn gini_concentration(&self) -> f64 {
        if self.total_samples == 0 || self.counts.is_empty() {
            return 0.0;
        }
        let mut sorted: Vec<f64> = self.counts.iter().map(|&c| c as f64).collect();
        sorted.sort_by(|a, b| a.total_cmp(b));
        let n = sorted.len() as f64;
        let sum: f64 = sorted.iter().sum::<f64>().max(1e-12);
        let num: f64 = sorted
            .iter()
            .enumerate()
            .map(|(i, &x)| ((2 * (i + 1)) as f64 - n - 1.0) * x)
            .sum();
        (num / (n * sum)).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spatial_histogram_distinguishes_concentrated_vs_uniform_distributions() {
        let mut h_conc = SpatialHistogram2D::new(4, 37.0);
        let mut h_unif = SpatialHistogram2D::new(4, 37.0);
        for _ in 0..16 {
            h_conc.observe(0.0, 0.0);
        }
        for r in 0..4 {
            for c in 0..4 {
                let x = -30.0 + c as f64 * 20.0;
                let y = -30.0 + r as f64 * 20.0;
                h_unif.observe(x, y);
            }
        }
        assert!(h_unif.shannon_entropy_nats() > h_conc.shannon_entropy_nats());
        assert!(h_conc.gini_concentration() > h_unif.gini_concentration());
    }
}
