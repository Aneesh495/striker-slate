use serde::{Deserialize, Serialize};

use crate::prng::SplitMix64;

/// Deterministic value-noise field over a `grid_n x grid_n` lattice supporting smoothstep
/// bilinear sampling for physical surface boric-powder heterogeneity modeling.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CoherentNoiseField2D {
    pub grid_n: usize,
    pub half_span_cm: f64,
    pub lattice: Vec<f64>,
}

impl CoherentNoiseField2D {
    pub fn generate(grid_n: usize, half_span_cm: f64, seed: u64) -> Self {
        let n = grid_n.max(2);
        let mut rng = SplitMix64::new(seed);
        let lattice: Vec<f64> = (0..(n * n)).map(|_| rng.next_f64() * 2.0 - 1.0).collect();
        Self {
            grid_n: n,
            half_span_cm: half_span_cm.max(1.0),
            lattice,
        }
    }

    #[inline]
    fn smooth(t: f64) -> f64 {
        t * t * (3.0 - 2.0 * t)
    }

    pub fn sample(&self, x_cm: f64, y_cm: f64) -> f64 {
        let u = ((x_cm + self.half_span_cm) / (2.0 * self.half_span_cm)).clamp(0.0, 0.999999);
        let v = ((y_cm + self.half_span_cm) / (2.0 * self.half_span_cm)).clamp(0.0, 0.999999);
        let max_i = (self.grid_n - 1) as f64;
        let gx = u * max_i;
        let gy = v * max_i;
        let ix = gx.floor() as usize;
        let iy = gy.floor() as usize;
        let ix1 = (ix + 1).min(self.grid_n - 1);
        let iy1 = (iy + 1).min(self.grid_n - 1);
        let fx = Self::smooth(gx - ix as f64);
        let fy = Self::smooth(gy - iy as f64);

        let v00 = self.lattice[iy * self.grid_n + ix];
        let v10 = self.lattice[iy * self.grid_n + ix1];
        let v01 = self.lattice[iy1 * self.grid_n + ix];
        let v11 = self.lattice[iy1 * self.grid_n + ix1];

        let top = v00 * (1.0 - fx) + v10 * fx;
        let bot = v01 * (1.0 - fx) + v11 * fx;
        top * (1.0 - fy) + bot * fy
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn coherent_field_is_bounded_and_continuous() {
        let f = CoherentNoiseField2D::generate(12, 37.0, 42);
        let a = f.sample(5.0, -4.0);
        let b = f.sample(5.05, -4.0);
        assert!(a.abs() <= 1.0 + 1e-9);
        assert!((a - b).abs() < 0.05);
    }
}
