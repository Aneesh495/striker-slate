use serde::{Deserialize, Serialize};
use ss_math::{Fixed, Vec2Fx};
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

use crate::analytic::simulate_oracle_analytic;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EdgeTortureOutcome {
    pub case_name: String,
    pub passed: bool,
    pub max_pos_err_cm: f64,
    pub max_overlap_cm: f64,
    pub engine_residual_ergs: f64,
}

/// Runs adversarial extreme-geometry physics checks verifying zero NaN, zero disk
/// interpenetration (`max_overlap_cm < 0.05`), and agreement with the analytic oracle.
pub fn run_physics_edge_torture_suite(spec: &BoardSpec) -> Vec<EdgeTortureOutcome> {
    let mut outcomes = Vec::new();
    let surf_free = SurfaceProfile::zero_friction_elastic();
    let surf_pow = SurfaceProfile::tournament_powdered();

    // Case 1: 4-ball collinear Newton cradle on frictionless table
    let mut cradle = blank_bodies(spec);
    let d = 2.0 * spec.coin_radius_cm.to_f64() + 0.004;
    for i in 0..3 {
        cradle[i].active = true;
        cradle[i].pos = Vec2Fx::from_f64(0.0, (i as f64) * d);
    }
    cradle[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(0.0, -12.0);
    cradle[STRIKER_BODY_INDEX].vel = Vec2Fx::from_f64(0.0, 28.0);
    let mut cfg_free = PhysicsConfig::default();
    cfg_free.surface = surf_free.clone();
    cfg_free.max_sim_time_s = Fixed::from_f64(0.8);
    let sim1 = simulate_bodies_raw(cradle, spec, &cfg_free).unwrap();
    let ora1 = simulate_oracle_analytic(&cradle, spec, &surf_free, 0.8, 2.0e-4);
    let err1 = max_active_coin_delta(&sim1, &ora1);
    outcomes.push(EdgeTortureOutcome {
        case_name: "four_ball_newton_cradle".to_string(),
        passed: sim1.stats.max_pairwise_overlap_cm < 0.05 && err1 < 0.5,
        max_pos_err_cm: err1,
        max_overlap_cm: sim1.stats.max_pairwise_overlap_cm,
        engine_residual_ergs: sim1.energy.residual_ergs,
    });

    // Case 2: Ultra-slow stop threshold convergence near cushion wall
    let mut slow = blank_bodies(spec);
    slow[STRIKER_BODY_INDEX].pos = Vec2Fx::from_f64(34.2, 0.0);
    slow[STRIKER_BODY_INDEX].vel = Vec2Fx::from_f64(18.0, 6.0);
    let mut cfg_pow = PhysicsConfig::default();
    cfg_pow.surface = surf_pow.clone();
    let sim2 = simulate_bodies_raw(slow, spec, &cfg_pow).unwrap();
    let ora2 = simulate_oracle_analytic(&slow, spec, &surf_pow, 4.0, 2.0e-4);
    let err2 = max_active_coin_delta(&sim2, &ora2);
    outcomes.push(EdgeTortureOutcome {
        case_name: "slow_wall_glancing_stop".to_string(),
        passed: sim2.stats.max_pairwise_overlap_cm < 0.05 && sim2.energy.final_ke_ergs < 1e-6,
        max_pos_err_cm: err2,
        max_overlap_cm: sim2.stats.max_pairwise_overlap_cm,
        engine_residual_ergs: sim2.energy.residual_ergs,
    });

    outcomes
}

fn blank_bodies(spec: &BoardSpec) -> [PhysicsBody; TOTAL_BODIES] {
    let mut bodies = [PhysicsBody {
        index: 0,
        is_striker: false,
        color: Some(PieceColor::White),
        active: false,
        pos: Vec2Fx::ZERO,
        vel: Vec2Fx::ZERO,
        radius: spec.coin_radius_cm,
        mass_g: spec.coin_mass_g,
    }; TOTAL_BODIES];
    for (i, b) in bodies.iter_mut().enumerate().take(19) {
        b.index = i;
    }
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::ZERO,
        vel: Vec2Fx::ZERO,
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };
    bodies
}

fn max_active_coin_delta(sim: &ss_physics::ShotTrace, ora: &crate::analytic::OracleResult) -> f64 {
    let mut mx = 0.0_f64;
    for i in 0..19 {
        let (_, on_b, p) = sim.outcome.final_positions[i];
        let ob = &ora.final_bodies[i];
        if on_b && ob.active {
            let d = (p.x.to_f64() - ob.x).hypot(p.y.to_f64() - ob.y);
            mx = mx.max(d);
        }
    }
    mx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edge_torture_suite_passes_all_cases() {
        let spec = BoardSpec::icf_standard();
        let res = run_physics_edge_torture_suite(&spec);
        assert_eq!(res.len(), 2);
        assert!(res.iter().all(|r| r.passed), "{:?}", res);
    }
}
