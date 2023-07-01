use serde::{Deserialize, Serialize};
use ss_math::{ChaCha8Rng, Vec2Fx};
use ss_rules::BoardSpec;

/// 16x16 spatial powder-density & wood-grain friction multiplier grid covering `[-37, +37]` cm.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PowderDistributionMap {
    pub grid_dim: usize,
    pub half_board_cm: f64,
    pub grain_bias_x: f64,
    pub grain_bias_y: f64,
    pub multipliers: Vec<f64>,
}

impl PowderDistributionMap {
    /// Generates a tournament-powdered board with low friction in the center strike zones
    /// and slightly higher track wear near corner pockets.
    pub fn tournament_center_powdered(spec: &BoardSpec, seed: u64) -> Self {
        let dim = 16_usize;
        let half = spec.half_board_cm.to_f64();
        let mut rng = ChaCha8Rng::from_seed(seed);
        let mut multipliers = Vec::with_capacity(dim * dim);

        for gy in 0..dim {
            let y = -half + ((gy as f64 + 0.5) / (dim as f64)) * (2.0 * half);
            for gx in 0..dim {
                let x = -half + ((gx as f64 + 0.5) / (dim as f64)) * (2.0 * half);
                let r_norm = (x.hypot(y) / (half * 1.414)).clamp(0.0, 1.0);
                // Center is freshly powdered (0.94x), outer rail corridors slightly tackier (1.08x)
                let base = 0.94 + 0.14 * r_norm * r_norm;
                let patch = 0.025 * (rng.next_f64() - 0.5);
                multipliers.push((base + patch).clamp(0.80, 1.35));
            }
        }
        Self {
            grid_dim: dim,
            half_board_cm: half,
            grain_bias_x: 0.015,
            grain_bias_y: -0.008,
            multipliers,
        }
    }

    /// Bilinearly interpolates local friction multiplier at `(pos.x, pos.y)` in cm.
    pub fn sample_multiplier(&self, pos: Vec2Fx) -> f64 {
        let (x, y) = pos.to_f64_pair();
        let span = 2.0 * self.half_board_cm;
        let fx = (((x + self.half_board_cm) / span) * (self.grid_dim as f64 - 1.0))
            .clamp(0.0, (self.grid_dim - 1) as f64);
        let fy = (((y + self.half_board_cm) / span) * (self.grid_dim as f64 - 1.0))
            .clamp(0.0, (self.grid_dim - 1) as f64);
        let x0 = fx.floor() as usize;
        let y0 = fy.floor() as usize;
        let x1 = (x0 + 1).min(self.grid_dim - 1);
        let y1 = (y0 + 1).min(self.grid_dim - 1);
        let tx = fx - (x0 as f64);
        let ty = fy - (y0 as f64);

        let c00 = self.multipliers[y0 * self.grid_dim + x0];
        let c10 = self.multipliers[y0 * self.grid_dim + x1];
        let c01 = self.multipliers[y1 * self.grid_dim + x0];
        let c11 = self.multipliers[y1 * self.grid_dim + x1];
        let top = c00 * (1.0 - tx) + c10 * tx;
        let bot = c01 * (1.0 - tx) + c11 * tx;
        top * (1.0 - ty) + bot * ty
    }

    /// Computes lateral wood-grain drift acceleration perpendicular to motion.
    pub fn grain_drift_accel(&self, vel: Vec2Fx) -> (f64, f64) {
        let (vx, vy) = vel.to_f64_pair();
        let spd = vx.hypot(vy);
        if spd < 1.0 {
            return (0.0, 0.0);
        }
        // Small deterministic cross-grain perturbation bounded to keep surface variation controlled
        let cross = (vx * self.grain_bias_y - vy * self.grain_bias_x) / spd;
        (-vy / spd * cross * 2.5, vx / spd * cross * 2.5)
    }
}
