use serde::{Deserialize, Serialize};
use ss_math::Vec2Fx;
use ss_physics::{PhysicsBody, SurfaceProfile, STRIKER_BODY_INDEX, TOTAL_BODIES};
use ss_rules::{BoardSpec, PieceColor};

use crate::analytic::simulate_oracle_analytic;
use crate::multi_step_rk4::simulate_soft_contact_rk4;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DtConvergencePoint {
    pub dt_s: f64,
    pub oracle_final_x_cm: f64,
    pub oracle_energy_residual: f64,
    pub rk4_final_x_cm: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvergenceStudyReport {
    pub points: Vec<DtConvergencePoint>,
    pub asymptotic_spread_cm: f64,
}

/// Evaluates step-size convergence across `dt = 1e-3, 5e-4, 2e-4, 1e-4 s` for both
/// the impulse-substepped analytic oracle and the continuous soft-contact RK4 solver.
pub fn run_dt_convergence_study(spec: &BoardSpec) -> ConvergenceStudyReport {
    let surf = SurfaceProfile::tournament_powdered();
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
    bodies[0].active = true;
    bodies[0].color = Some(PieceColor::White);
    bodies[0].pos = Vec2Fx::from_f64(0.0, 4.0);
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::from_f64(0.0, -15.0),
        vel: Vec2Fx::from_f64(0.0, 120.0),
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };

    let dts = [0.001, 0.0005, 0.0002, 0.0001];
    let mut points = Vec::with_capacity(dts.len());
    for &dt in &dts {
        let ora = simulate_oracle_analytic(&bodies, spec, &surf, 6.0, dt);
        let rk4 = simulate_soft_contact_rk4(&bodies, spec, &surf, 6.0, dt.min(0.0002), 80_000.0);
        points.push(DtConvergencePoint {
            dt_s: dt,
            oracle_final_x_cm: ora.final_bodies[0].y,
            oracle_energy_residual: ora.energy_residual,
            rk4_final_x_cm: rk4.final_bodies[0].y,
        });
    }
    let spread = points
        .first()
        .zip(points.last())
        .map_or(0.0, |(a, b)| (a.oracle_final_x_cm - b.oracle_final_x_cm).abs());
    ConvergenceStudyReport {
        points,
        asymptotic_spread_cm: spread,
    }
}
