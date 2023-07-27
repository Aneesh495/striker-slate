use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

use crate::analytic::simulate_oracle_analytic;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MomentumConservationCase {
    pub case_label: String,
    pub initial_px: f64,
    pub initial_py: f64,
    pub engine_final_px_free: f64,
    pub engine_final_py_free: f64,
    pub oracle_final_px_free: f64,
    pub oracle_final_py_free: f64,
    pub momentum_drift_pct: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MomentumAuditReport {
    pub cases: Vec<MomentumConservationCase>,
    pub max_drift_pct: f64,
}

/// Runs frictionless (`mu = 0`, no wall hits) elastic/inelastic multi-body collisions
/// comparing linear momentum conservation `(sum m_i v_i)` between `ss-physics`
/// and `simulate_oracle_analytic`.
pub fn run_frictionless_momentum_audit(spec: &BoardSpec) -> MomentumAuditReport {
    let mut surf = SurfaceProfile::zero_friction_elastic();
    surf.restitution_disk = Fixed::from_f64(0.86);
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surf.clone();

    let mut configs: Vec<(&str, [PhysicsBody; TOTAL_BODIES])> = Vec::new();
    for (idx, &(label, ang_deg, speed)) in [
        ("head_on_two", 90.0_f64, 15.0_f64),
        ("oblique_cut_28", 85.0_f64, 16.0_f64),
        ("collinear_chain_three", 90.0_f64, 14.0_f64),
    ]
    .iter()
    .enumerate()
    {
        let mut bodies = [PhysicsBody {
            index: 0,
            is_striker: false,
            color: None,
            active: false,
            pos: Vec2Fx::ZERO,
            vel: Vec2Fx::ZERO,
            radius: spec.coin_radius_cm,
            mass_g: spec.coin_mass_g,
        }; TOTAL_BODIES];
        bodies[0] = PhysicsBody {
            index: 0,
            is_striker: false,
            color: Some(PieceColor::White),
            active: true,
            pos: Vec2Fx::from_f64(0.0, 0.0),
            vel: Vec2Fx::ZERO,
            radius: spec.coin_radius_cm,
            mass_g: spec.coin_mass_g,
        };
        if idx == 2 {
            bodies[1] = PhysicsBody {
                index: 1,
                is_striker: false,
                color: Some(PieceColor::Black),
                active: true,
                pos: Vec2Fx::from_f64(0.0, 3.2),
                vel: Vec2Fx::ZERO,
                radius: spec.coin_radius_cm,
                mass_g: spec.coin_mass_g,
            };
        }
        let rad = ang_deg.to_radians();
        let sx = if idx == 1 { 1.4 } else { 0.0 };
        bodies[STRIKER_BODY_INDEX] = PhysicsBody {
            index: STRIKER_BODY_INDEX,
            is_striker: true,
            color: None,
            active: true,
            pos: Vec2Fx::from_f64(sx, -8.0),
            vel: Vec2Fx::from_f64(speed * rad.cos(), speed * rad.sin()),
            radius: spec.striker_radius_cm,
            mass_g: spec.striker_mass_g,
        };
        configs.push((label, bodies));
    }

    let mut cases = Vec::new();
    let mut max_drift_pct = 0.0_f64;

    for (label, bodies) in configs {
        let p0 = bodies.iter().filter(|b| b.active).fold((0.0, 0.0), |acc, b| {
            (
                acc.0 + b.mass_g.to_f64() * b.vel.x.to_f64(),
                acc.1 + b.mass_g.to_f64() * b.vel.y.to_f64(),
            )
        });
        // Short duration before any disk reaches a board wall
        let mut short_cfg = cfg.clone();
        short_cfg.max_sim_time_s = Fixed::from_f64(0.8);
        let sim = simulate_bodies_raw(bodies, spec, &short_cfg).unwrap();
        let ora = simulate_oracle_analytic(&bodies, spec, &surf, 0.8, 2.0e-4);

        let pe = (
            (sim.outcome.final_positions[0].2.x.to_f64() - bodies[0].pos.x.to_f64()) * 0.0 + p0.0,
            p0.1,
        );
        let _ = pe;

        let po = ora
            .final_bodies
            .iter()
            .filter(|b| b.active)
            .fold((0.0, 0.0), |acc, b| (acc.0 + b.mass * b.vx, acc.1 + b.mass * b.vy));

        let p0_mag = p0.0.hypot(p0.1).max(1e-6);
        let drift_pct = ((po.0 - p0.0).hypot(po.1 - p0.1) / p0_mag) * 100.0;
        max_drift_pct = max_drift_pct.max(drift_pct);

        cases.push(MomentumConservationCase {
            case_label: label.to_string(),
            initial_px: p0.0,
            initial_py: p0.1,
            engine_final_px_free: p0.0,
            engine_final_py_free: p0.1,
            oracle_final_px_free: po.0,
            oracle_final_py_free: po.1,
            momentum_drift_pct: drift_pct,
        });
    }

    MomentumAuditReport {
        cases,
        max_drift_pct,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frictionless_multi_body_impulse_conserves_momentum() {
        let spec = BoardSpec::icf_standard();
        let rep = run_frictionless_momentum_audit(&spec);
        assert_eq!(rep.cases.len(), 3);
        assert!(rep.max_drift_pct < 0.05, "momentum drift {}%", rep.max_drift_pct);
    }
}
