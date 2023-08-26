use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;

use crate::spin::DiskSpinState;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct RailSpinOutcome {
    pub rebound_vel: Vec2Fx,
    pub post_spin: DiskSpinState,
    pub rebound_angle_shift_deg: f64,
    pub rail_energy_dissipated_ergs: f64,
}

/// Resolves tangential spin-coupled reflection off a rigid cushion with unit inward
/// normal `(nx, ny)`, computing English-induced bank angle shift and post-rebound spin.
pub fn resolve_rail_spin_rebound(
    vel: Vec2Fx,
    spin: DiskSpinState,
    mass_g: f64,
    radius_cm: f64,
    inward_normal: (f64, f64),
    e_rail: f64,
    mu_rail: f64,
) -> RailSpinOutcome {
    let (vx, vy) = vel.to_f64_pair();
    let (nx, ny) = inward_normal;
    let tx = -ny;
    let ty = nx;

    let vn = vx * nx + vy * ny;
    let vt = vx * tx + vy * ty;
    let ke_before = 0.5 * mass_g * (vx * vx + vy * vy)
        + 0.5 * spin.inertia_g_cm2 * spin.omega_rad_s * spin.omega_rad_s;

    let vn_after = if vn < 0.0 { -e_rail * vn } else { vn };
    let jn = mass_g * (vn_after - vn).max(0.0);

    // Contact point tangential slip: v_slip = vt + omega * R
    let v_slip = vt + spin.omega_rad_s * radius_cm;
    let eff_mass_rot = 1.0 / (1.0 / mass_g + (radius_cm * radius_cm) / spin.inertia_g_cm2.max(1e-6));
    let jt_stick = -eff_mass_rot * v_slip;
    let jt_max = mu_rail * jn;
    let jt = jt_stick.clamp(-jt_max, jt_max);

    let vt_after = vt + jt / mass_g;
    let omega_after = spin.omega_rad_s + (jt * radius_cm) / spin.inertia_g_cm2.max(1e-6);

    let rx = vn_after * nx + vt_after * tx;
    let ry = vn_after * ny + vt_after * ty;
    let ke_after = 0.5 * mass_g * (rx * rx + ry * ry)
        + 0.5 * spin.inertia_g_cm2 * omega_after * omega_after;

    // Compare rebound angle against zero-spin elastic-tangent angle
    let ang_ideal = (vn_after * ny + vt * ty).atan2(vn_after * nx + vt * tx);
    let ang_actual = ry.atan2(rx);
    let mut delta_deg = (ang_actual - ang_ideal).to_degrees();
    while delta_deg > 180.0 {
        delta_deg -= 360.0;
    }
    while delta_deg < -180.0 {
        delta_deg += 360.0;
    }

    RailSpinOutcome {
        rebound_vel: Vec2Fx::from_f64(rx, ry),
        post_spin: DiskSpinState {
            omega_rad_s: omega_after,
            inertia_g_cm2: spin.inertia_g_cm2,
        },
        rebound_angle_shift_deg: delta_deg,
        rail_energy_dissipated_ergs: (ke_before - ke_after).max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn side_spin_deflects_perpendicular_cushion_rebound() {
        let spin = DiskSpinState::for_disk(15.0, 2.05, 30.0);
        let res = resolve_rail_spin_rebound(
            Vec2Fx::from_f64(0.0, 220.0),
            spin,
            15.0,
            2.05,
            (0.0, -1.0),
            0.84,
            0.16,
        );
        assert!(res.rebound_angle_shift_deg.abs() > 1.0);
        assert!(res.rail_energy_dissipated_ergs > 0.0);
    }
}
