use serde::{Deserialize, Serialize};
use ss_math::point_to_segment_distance;

/// Coarse spatial powder wear grid over the `74x74 cm` playing surface (`N x N` cells).
/// Tracks boric-acid powder depletion caused by high-traffic striker and coin lanes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PowderWearGrid {
    pub grid_n: usize,
    pub half_board_cm: f64,
    pub base_mu: f64,
    pub worn_mu_delta_max: f64,
    /// Per-cell depletion fraction in `[0.0, 1.0]`, where `1.0` means bare polished plywood.
    pub wear_cells: Vec<f64>,
    pub shots_accumulated: u32,
}

impl PowderWearGrid {
    pub fn fresh(grid_n: usize, half_board_cm: f64, base_mu: f64, worn_mu_delta_max: f64) -> Self {
        let n = grid_n.max(4);
        Self {
            grid_n: n,
            half_board_cm,
            base_mu,
            worn_mu_delta_max,
            wear_cells: vec![0.0; n * n],
            shots_accumulated: 0,
        }
    }

    pub fn cell_coords(&self, r: usize, c: usize) -> (f64, f64) {
        let cell_w = (2.0 * self.half_board_cm) / self.grid_n as f64;
        let x = -self.half_board_cm + (c as f64 + 0.5) * cell_w;
        let y = -self.half_board_cm + (r as f64 + 0.5) * cell_w;
        (x, y)
    }

    /// Deposits powder wear along a disk's swept segment `[p0, p1]` proportional to speed.
    pub fn deposit_swept_track(
        &mut self,
        p0: (f64, f64),
        p1: (f64, f64),
        disk_radius_cm: f64,
        speed_weight: f64,
    ) {
        let reach = disk_radius_cm + 0.5;
        let w = speed_weight.clamp(0.0, 0.25);
        for r in 0..self.grid_n {
            for c in 0..self.grid_n {
                let center = self.cell_coords(r, c);
                let (dist, _, _) = point_to_segment_distance(center, p0, p1);
                if dist <= reach {
                    let falloff = 1.0 - (dist / reach);
                    let idx = r * self.grid_n + c;
                    self.wear_cells[idx] = (self.wear_cells[idx] + w * falloff).clamp(0.0, 1.0);
                }
            }
        }
        self.shots_accumulated += 1;
    }

    /// Evaluates bilinearly-nearest effective kinetic friction `mu(x, y)` at a board point.
    pub fn local_mu(&self, x_cm: f64, y_cm: f64) -> f64 {
        let col = (((x_cm + self.half_board_cm) / (2.0 * self.half_board_cm)) * self.grid_n as f64)
            .floor()
            .clamp(0.0, (self.grid_n - 1) as f64) as usize;
        let row = (((y_cm + self.half_board_cm) / (2.0 * self.half_board_cm)) * self.grid_n as f64)
            .floor()
            .clamp(0.0, (self.grid_n - 1) as f64) as usize;
        let wear = self.wear_cells[row * self.grid_n + col];
        self.base_mu + wear * self.worn_mu_delta_max
    }

    pub fn mean_wear_fraction(&self) -> f64 {
        self.wear_cells.iter().sum::<f64>() / self.wear_cells.len().max(1) as f64
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn swept_shots_wear_central_lane_while_preserving_corners() {
        let mut grid = PowderWearGrid::fresh(16, 37.0, 0.145, 0.045);
        for _ in 0..8 {
            grid.deposit_swept_track((0.0, -25.0), (0.0, 20.0), 2.05, 0.08);
        }
        assert!(grid.local_mu(0.0, 0.0) > grid.local_mu(-30.0, -30.0));
        assert!(grid.mean_wear_fraction() > 0.0);
    }
}
