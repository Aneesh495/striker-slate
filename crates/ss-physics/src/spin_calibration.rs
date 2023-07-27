use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;

use crate::spin::{resolve_spin_coupled_impact, DiskSpinState};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThrowAngleSample {
    pub cut_angle_deg: f64,
    pub initial_spin_rad_s: f64,
    pub throw_deflection_deg: f64,
    pub post_spin_rad_s: f64,
    pub tangential_energy_dissipated: f64,
}

/// Evaluates oblique impact throw angle caused by tangential contact friction `mu_contact`
/// and striker English (`omega_rad_s`) across a controlled sweep of cut angles.
pub fn sweep_cut_throw_curve(
    speed_cm_s: f64,
    mu_contact: f64,
    restitution: f64,
    spin_values: &[f64],
    cut_angles_deg: &[f64],
) -> Vec<ThrowAngleSample> {
    let ma = 15.0;
    let mb = 5.5;
    let ra = 2.05;
    let rb = 1.55;
    let reduced_m = (ma * mb) / (ma + mb);
    let mut samples = Vec::new();

    for &spin_w in spin_values {
        for &cut_deg in cut_angles_deg {
            let cut_rad = cut_deg.to_radians();
            // Normal n along pocket line (+Y), striker velocity arrives at angle cut_rad from +Y
            let mut va = Vec2Fx::from_f64(speed_cm_s * cut_rad.sin(), speed_cm_s * cut_rad.cos());
            let mut vb = Vec2Fx::ZERO;
            let vn = speed_cm_s * cut_rad.cos();
            let jn = (1.0 + restitution) * reduced_m * vn.max(0.0);

            // Normal collision impulse first along (0, 1)
            va.y = ss_math::Fixed::from_f64(va.y.to_f64() - jn / ma);
            vb.y = ss_math::Fixed::from_f64(vb.y.to_f64() + jn / mb);

            let mut spin_a = DiskSpinState::for_disk(ma, ra, spin_w);
            let mut spin_b = DiskSpinState::for_disk(mb, rb, 0.0);
            // Tangent t = (-ny, nx) = (-1, 0) or (1, 0) orthogonal to normal (0, 1)
            let loss = resolve_spin_coupled_impact(
                &mut va,
                &mut vb,
                &mut spin_a,
                &mut spin_b,
                ma,
                mb,
                ra,
                rb,
                (-1.0, 0.0),
                jn,
                mu_contact,
            );

            let throw_deg = vb.x.to_f64().atan2(vb.y.to_f64().max(1e-6)).to_degrees();
            samples.push(ThrowAngleSample {
                cut_angle_deg: cut_deg,
                initial_spin_rad_s: spin_w,
                throw_deflection_deg: throw_deg,
                post_spin_rad_s: spin_a.omega_rad_s,
                tangential_energy_dissipated: loss,
            });
        }
    }
    samples
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contact_friction_induces_realistic_cut_throw_and_spin_bias() {
        let curve = sweep_cut_throw_curve(220.0, 0.14, 0.85, &[0.0, 18.0], &[0.0, 25.0]);
        assert_eq!(curve.len(), 4);
        // Head-on (0 deg) with zero spin produces zero throw
        assert!(curve[0].throw_deflection_deg.abs() < 1e-6);
        // 25-degree cut induces measurable positive throw
        assert!(curve[1].throw_deflection_deg.abs() > 0.2);
        // Non-zero English induces throw even on head-on contact
        assert!(curve[2].throw_deflection_deg.abs() > 0.1);
    }
}
