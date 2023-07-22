use serde::{Deserialize, Serialize};

/// Velocity-dependent viscoelastic cushion compliance model capturing slight
/// restitution drop at high normal impact velocities on hardwood Carrom frames.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CushionComplianceModel {
    pub e_quasi_static: f64,
    pub damping_slope_s_per_cm: f64,
    pub e_floor: f64,
    pub corner_stiffness_ratio: f64,
}

impl Default for CushionComplianceModel {
    fn default() -> Self {
        Self {
            e_quasi_static: 0.865,
            damping_slope_s_per_cm: 0.00022,
            e_floor: 0.72,
            corner_stiffness_ratio: 0.94,
        }
    }
}

impl CushionComplianceModel {
    pub fn effective_restitution(&self, normal_speed_cm_s: f64, is_corner_fillet: bool) -> f64 {
        let v = normal_speed_cm_s.abs();
        let base = (self.e_quasi_static - self.damping_slope_s_per_cm * v)
            .clamp(self.e_floor, self.e_quasi_static);
        if is_corner_fillet {
            (base * self.corner_stiffness_ratio).clamp(self.e_floor * 0.9, 0.98)
        } else {
            base
        }
    }

    /// Computes post-rebound tangential spin/speed coupling along a wooden rail.
    pub fn rail_rebound_velocity(
        &self,
        vn: f64,
        vt: f64,
        mu_rail: f64,
        is_corner_fillet: bool,
    ) -> (f64, f64) {
        if vn >= 0.0 {
            return (vn, vt);
        }
        let e = self.effective_restitution(vn, is_corner_fillet);
        let jn = -(1.0 + e) * vn;
        let next_vn = -e * vn;
        let jt = (-vt).clamp(-mu_rail * jn.abs(), mu_rail * jn.abs());
        let next_vt = vt + jt;
        (next_vn, next_vt)
    }
}
