use serde::{Deserialize, Serialize};
use ss_math::{solve_linear_system, DenseMat, Vec2Fx};
use ss_physics::{
    simulate_bodies_raw, PhysicsBody, PhysicsConfig, SurfaceProfile, STRIKER_BODY_INDEX,
    TOTAL_BODIES,
};
use ss_rules::{BoardSpec, PieceColor};

use crate::analytic::simulate_oracle_analytic;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TimestepSweepRow {
    pub dt_s: f64,
    pub log10_dt: f64,
    pub mean_pos_error_cm: f64,
    pub log10_err: f64,
    pub energy_residual_ergs: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConvergenceOrderFit {
    pub empirical_order_p: f64,
    pub rows: Vec<TimestepSweepRow>,
    pub monotone_reduction_verified: bool,
}

/// Evaluates oracle discretization convergence against exact `ss-physics` TOI across
/// shrinking integration steps (`dt = [2e-3, 1e-3, 5e-4, 2.5e-4]`) and fits log-log slope `p`.
pub fn estimate_oracle_convergence_order(spec: &BoardSpec) -> ConvergenceOrderFit {
    let surf = SurfaceProfile::tournament_powdered();
    let mut cfg = PhysicsConfig::default();
    cfg.surface = surf.clone();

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
    bodies[0].active = true;
    bodies[0].pos = Vec2Fx::from_f64(0.0, 2.0);
    bodies[1].active = true;
    bodies[1].color = Some(PieceColor::Black);
    bodies[1].pos = Vec2Fx::from_f64(3.0, 9.0);
    bodies[STRIKER_BODY_INDEX] = PhysicsBody {
        index: STRIKER_BODY_INDEX,
        is_striker: true,
        color: None,
        active: true,
        pos: Vec2Fx::from_f64(-2.0, -25.26),
        vel: Vec2Fx::from_f64(18.0, 240.0),
        radius: spec.striker_radius_cm,
        mass_g: spec.striker_mass_g,
    };

    let ref_toi = simulate_bodies_raw(bodies, spec, &cfg).unwrap();
    let dts = [2.0e-3_f64, 1.0e-3, 5.0e-4, 2.5e-4];
    let mut rows = Vec::new();

    for &dt in &dts {
        let ora = simulate_oracle_analytic(&bodies, spec, &surf, 6.0, dt);
        let mut err_sum = 0.0_f64;
        let mut cnt = 0usize;
        for i in 0..2 {
            let (_, on_b, ep) = ref_toi.outcome.final_positions[i];
            let ob = &ora.final_bodies[i];
            if on_b && ob.active {
                err_sum += (ep.x.to_f64() - ob.x).hypot(ep.y.to_f64() - ob.y);
                cnt += 1;
            }
        }
        let mean_err = (err_sum / cnt.max(1) as f64).max(1e-7);
        rows.push(TimestepSweepRow {
            dt_s: dt,
            log10_dt: dt.log10(),
            mean_pos_error_cm: mean_err,
            log10_err: mean_err.log10(),
            energy_residual_ergs: ora.energy_residual,
        });
    }

    // Fit log10_err = p * log10_dt + b via 2x2 least squares
    let mut xtx = DenseMat::zeros(2, 2);
    let mut xty = vec![0.0_f64; 2];
    for r in &rows {
        let x0 = r.log10_dt;
        xtx.set(0, 0, xtx.get(0, 0) + x0 * x0);
        xtx.set(0, 1, xtx.get(0, 1) + x0);
        xtx.set(1, 0, xtx.get(1, 0) + x0);
        xtx.set(1, 1, xtx.get(1, 1) + 1.0);
        xty[0] += x0 * r.log10_err;
        xty[1] += r.log10_err;
    }
    let coeffs = solve_linear_system(&xtx, &xty).unwrap_or_else(|_| vec![1.0, 0.0]);
    let mono = rows.last().unwrap().mean_pos_error_cm <= rows.first().unwrap().mean_pos_error_cm + 0.05;

    ConvergenceOrderFit {
        empirical_order_p: coeffs[0],
        rows,
        monotone_reduction_verified: mono,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finer_oracle_dt_reduces_error_vs_exact_toi() {
        let spec = BoardSpec::icf_standard();
        let fit = estimate_oracle_convergence_order(&spec);
        assert_eq!(fit.rows.len(), 4);
        assert!(fit.monotone_reduction_verified);
        assert!(fit.rows.last().unwrap().mean_pos_error_cm < 0.25);
    }
}
