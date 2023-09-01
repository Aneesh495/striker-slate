use serde::{Deserialize, Serialize};
use ss_math::{Fixed, NoiseSample};
use ss_physics::{simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX, TOTAL_BODIES};
use ss_rules::{BoardSpec, PieceColor};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlidingStepComparison {
    pub initial_speed_cm_s: f64,
    pub duration_s: f64,
    pub engine_displacement_cm: f64,
    pub heun_displacement_cm: f64,
    pub analytic_displacement_cm: f64,
    pub engine_vs_analytic_err_cm: f64,
}

/// Integrates straight damped Coulomb sliding using 2nd-order Heun predictor-corrector
/// (without impacts) and cross-checks exact TOI fixed-point stopping distance & analytic law.
pub fn compare_heun_sliding_accuracy(
    spec: &BoardSpec,
    surface: &SurfaceProfile,
    speeds_cm_s: &[f64],
    dt_s: f64,
) -> Vec<SlidingStepComparison> {
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surface.clone();
    let g = surface.gravity_cm_s2.to_f64();
    let mu_s = surface.mu_kinetic_striker.to_f64();
    let stop_v = surface.stop_speed_threshold_cm_s.to_f64();

    let mut out = Vec::with_capacity(speeds_cm_s.len());

    for &v0 in speeds_cm_s {
        // Closed-form Coulomb distance clipped to board length < half_board + start_y
        let analytic_d = (v0 * v0 - stop_v * stop_v).max(0.0) / (2.0 * mu_s * g).max(1e-6);

        // Heun (RK2) numerical integrator
        let mut x = 0.0_f64;
        let mut v = v0;
        let mut t = 0.0_f64;
        let a_mag = mu_s * g;
        while v > stop_v && t < 6.0 {
            let a0 = -a_mag;
            let v_pred = (v + a0 * dt_s).max(0.0);
            if v_pred <= stop_v {
                let dt_rem = (v - stop_v) / a_mag.max(1e-6);
                x += 0.5 * (v + stop_v) * dt_rem;
                let _ = t + dt_rem;
                break;
            }
            let x_next = x + 0.5 * (v + v_pred) * dt_s;
            x = x_next;
            v = v_pred;
            t += dt_s;
        }

        let mut bodies = [PhysicsBody {
            index: 0,
            is_striker: false,
            color: Some(PieceColor::White),
            active: false,
            pos: ss_math::Vec2Fx::ZERO,
            vel: ss_math::Vec2Fx::ZERO,
            radius: spec.coin_radius_cm,
            mass_g: spec.coin_mass_g,
        }; TOTAL_BODIES];
        bodies[STRIKER_BODY_INDEX] = PhysicsBody {
            index: STRIKER_BODY_INDEX,
            is_striker: true,
            color: None,
            active: true,
            pos: ss_math::Vec2Fx::from_f64(0.0, -32.0),
            vel: ss_math::Vec2Fx::from_f64(0.0, v0),
            radius: spec.striker_radius_cm,
            mass_g: spec.striker_mass_g,
        };

        let _ = (NoiseSample::zero(), Fixed::ZERO);
        let sim = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
        let eng_d = sim.energy.friction_work_ergs
            / (spec.striker_mass_g.to_f64() * g * mu_s.max(1e-6));

        out.push(SlidingStepComparison {
            initial_speed_cm_s: v0,
            duration_s: sim.stats.duration_s,
            engine_displacement_cm: eng_d,
            heun_displacement_cm: x,
            analytic_displacement_cm: analytic_d,
            engine_vs_analytic_err_cm: (eng_d - analytic_d).abs(),
        });
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heun_and_engine_match_analytic_coulomb_displacement() {
        let spec = BoardSpec::icf_standard();
        let surf = SurfaceProfile::tournament_powdered();
        let cmp = compare_heun_sliding_accuracy(&spec, &surf, &[50.0, 80.0, 105.0], 1e-3);
        assert_eq!(cmp.len(), 3);
        for c in &cmp {
            assert!(c.engine_vs_analytic_err_cm < 0.25, "{:?}", c);
            assert!((c.heun_displacement_cm - c.analytic_displacement_cm).abs() < 0.1);
        }
    }
}
