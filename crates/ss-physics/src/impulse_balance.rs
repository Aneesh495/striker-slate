use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PairwiseCollisionResult {
    pub post_vel_a: Vec2Fx,
    pub post_vel_b: Vec2Fx,
    pub normal_impulse: f64,
    pub ke_before: f64,
    pub ke_after: f64,
    pub energy_dissipated: f64,
}

/// Computes closed-form 2-body rigid-disk normal impulse with restitution `e`
/// along unit center-to-center contact vector `n = (nx, ny)`.
pub fn solve_closed_form_two_body_impulse(
    vel_a: Vec2Fx,
    vel_b: Vec2Fx,
    mass_a: f64,
    mass_b: f64,
    normal: (f64, f64),
    restitution: f64,
) -> PairwiseCollisionResult {
    let (vax, vay) = vel_a.to_f64_pair();
    let (vbx, vby) = vel_b.to_f64_pair();
    let ke_before = 0.5 * mass_a * (vax * vax + vay * vay) + 0.5 * mass_b * (vbx * vbx + vby * vby);

    let (nx, ny) = normal;
    let rel_vn = (vbx - vax) * nx + (vby - vay) * ny;
    if rel_vn >= 0.0 {
        return PairwiseCollisionResult {
            post_vel_a: vel_a,
            post_vel_b: vel_b,
            normal_impulse: 0.0,
            ke_before,
            ke_after: ke_before,
            energy_dissipated: 0.0,
        };
    }

    let e = restitution.clamp(0.0, 1.0);
    let inv_mass_sum = (1.0 / mass_a) + (1.0 / mass_b);
    let j = -(1.0 + e) * rel_vn / inv_mass_sum.max(1e-12);

    let n_vax = vax - (j / mass_a) * nx;
    let n_vay = vay - (j / mass_a) * ny;
    let n_vbx = vbx + (j / mass_b) * nx;
    let n_vby = vby + (j / mass_b) * ny;

    let ke_after =
        0.5 * mass_a * (n_vax * n_vax + n_vay * n_vay) + 0.5 * mass_b * (n_vbx * n_vbx + n_vby * n_vby);

    PairwiseCollisionResult {
        post_vel_a: Vec2Fx::from_f64(n_vax, n_vay),
        post_vel_b: Vec2Fx::from_f64(n_vbx, n_vby),
        normal_impulse: j,
        ke_before,
        ke_after,
        energy_dissipated: (ke_before - ke_after).max(0.0),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closed_form_elastic_two_body_conserves_energy_and_momentum() {
        let res = solve_closed_form_two_body_impulse(
            Vec2Fx::from_f64(0.0, 100.0),
            Vec2Fx::ZERO,
            15.0,
            5.5,
            (0.0, 1.0),
            1.0,
        );
        assert!((res.ke_after - res.ke_before).abs() < 1e-3);
        assert!(res.energy_dissipated < 1e-3);
        assert!(res.post_vel_b.y.to_f64() > 140.0);
    }
}
