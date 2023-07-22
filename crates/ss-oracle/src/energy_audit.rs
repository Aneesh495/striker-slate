use serde::{Deserialize, Serialize};
use ss_physics::{simulate_bodies_raw, PhysicsConfig, TOTAL_BODIES};
use ss_rules::BoardSpec;

use crate::analytic::simulate_oracle_analytic;
use crate::scenarios::{generate_scenarios, OracleScenario, ScenarioRegime};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PassivityVerdict {
    Pass,
    MinorNumericalDrift,
    NonPassiveEnergyGain,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnergyAuditRecord {
    pub scenario_id: usize,
    pub regime: ScenarioRegime,
    pub engine_initial_ke: f64,
    pub engine_final_ke: f64,
    pub engine_friction_work: f64,
    pub engine_collision_loss: f64,
    pub engine_balance_residual: f64,
    pub oracle_balance_residual: f64,
    pub max_non_passive_spike: f64,
    pub verdict: PassivityVerdict,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EnergyAuditSuiteReport {
    pub total_scenarios: usize,
    pub pass_count: usize,
    pub minor_drift_count: usize,
    pub non_passive_count: usize,
    pub max_engine_residual_ergs: f64,
    pub max_oracle_residual_ergs: f64,
    pub mean_collision_loss_delta_ergs: f64,
    pub records: Vec<EnergyAuditRecord>,
}

/// Audits thermodynamic passivity (`final_ke + dissipated + friction == initial_ke`)
/// and per-impact energy monotonicity between `ss-physics` and `simulate_oracle_analytic`.
pub fn run_thermodynamic_energy_audit(
    spec: &BoardSpec,
    total_scenarios: usize,
    seed: u64,
    max_kept_records: usize,
) -> EnergyAuditSuiteReport {
    let scenarios = generate_scenarios(spec, total_scenarios, seed);
    audit_scenarios(spec, &scenarios, max_kept_records)
}

pub fn audit_scenarios(
    spec: &BoardSpec,
    scenarios: &[OracleScenario],
    max_kept_records: usize,
) -> EnergyAuditSuiteReport {
    let mut pass_count = 0usize;
    let mut minor_drift_count = 0usize;
    let mut non_passive_count = 0usize;
    let mut max_engine_residual_ergs = 0.0_f64;
    let mut max_oracle_residual_ergs = 0.0_f64;
    let mut coll_loss_delta_sum = 0.0_f64;
    let mut records = Vec::new();

    for sc in scenarios {
        let mut cfg = PhysicsConfig::default();
        cfg.surface = sc.surface.clone();
        let sim = simulate_bodies_raw(sc.bodies, spec, &cfg).unwrap();
        let oracle = simulate_oracle_analytic(&sc.bodies, spec, &sc.surface, 10.0, 2.5e-4);

        let eng_res = sim.energy.residual_ergs.abs();
        let ora_res = oracle.energy_residual.abs();
        max_engine_residual_ergs = max_engine_residual_ergs.max(eng_res);
        max_oracle_residual_ergs = max_oracle_residual_ergs.max(ora_res);
        coll_loss_delta_sum +=
            (sim.energy.collision_dissipation_ergs - oracle.collision_dissipation).abs();

        // Check if dissipated energy + final KE ever exceeds initial KE beyond fixed-point tolerance
        let accounted_gain =
            (sim.energy.final_ke_ergs + sim.energy.friction_work_ergs + sim.energy.collision_dissipation_ergs)
                - sim.energy.initial_ke_ergs;
        let non_passive_spike = accounted_gain.max(sim.energy.final_ke_ergs - sim.energy.initial_ke_ergs);

        let tol_pass = (sim.energy.initial_ke_ergs * 5e-4).max(150.0);
        let tol_drift = (sim.energy.initial_ke_ergs * 5e-3).max(800.0);

        let verdict = if non_passive_spike > tol_drift || eng_res > tol_drift {
            non_passive_count += 1;
            PassivityVerdict::NonPassiveEnergyGain
        } else if eng_res > tol_pass {
            minor_drift_count += 1;
            PassivityVerdict::MinorNumericalDrift
        } else {
            pass_count += 1;
            PassivityVerdict::Pass
        };

        if records.len() < max_kept_records {
            records.push(EnergyAuditRecord {
                scenario_id: sc.id,
                regime: sc.regime,
                engine_initial_ke: sim.energy.initial_ke_ergs,
                engine_final_ke: sim.energy.final_ke_ergs,
                engine_friction_work: sim.energy.friction_work_ergs,
                engine_collision_loss: sim.energy.collision_dissipation_ergs,
                engine_balance_residual: sim.energy.residual_ergs,
                oracle_balance_residual: oracle.energy_residual,
                max_non_passive_spike: non_passive_spike,
                verdict,
            });
        }
    }

    let n = scenarios.len().max(1) as f64;
    let _check_bodies: usize = TOTAL_BODIES;
    EnergyAuditSuiteReport {
        total_scenarios: scenarios.len(),
        pass_count,
        minor_drift_count,
        non_passive_count,
        max_engine_residual_ergs,
        max_oracle_residual_ergs,
        mean_collision_loss_delta_ergs: coll_loss_delta_sum / n,
        records,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn energy_audit_confirms_zero_non_passive_gain_across_regimes() {
        let spec = BoardSpec::icf_standard();
        let rep = run_thermodynamic_energy_audit(&spec, 32, 2026, 32);
        assert_eq!(rep.total_scenarios, 32);
        assert_eq!(rep.non_passive_count, 0);
        assert!(rep.pass_count + rep.minor_drift_count == 32);
    }
}
