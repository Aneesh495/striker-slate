use serde::{Deserialize, Serialize};
use ss_rules::BoardSpec;

use crate::compare::{run_oracle_comparison, GeometricFailureKind};
use crate::scenarios::ScenarioRegime;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegimeDivergenceBreakdown {
    pub regime: String,
    pub total: usize,
    pub pocket_agreement_rate: f64,
    pub failure_count: usize,
    pub p95_pos_rmse_cm: f64,
    pub max_energy_residual: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DivergenceDiagnosticSummary {
    pub scenarios_audited: usize,
    pub total_failures: usize,
    pub pocket_outcome_mismatch_count: usize,
    pub high_trajectory_drift_count: usize,
    pub energy_balance_exceeded_count: usize,
    pub overlap_or_solver_err_count: usize,
    pub per_regime: Vec<RegimeDivergenceBreakdown>,
}

/// Classifies every engine-vs-oracle divergence across all 8 scenario regimes into
/// actionable geometric categories (`PocketOutcomeMismatch`, `HighTrajectoryDrift`,
/// `EnergyBalanceExceeded`, `OverlapExceeded`).
pub fn analyze_oracle_divergences(
    spec: &BoardSpec,
    total_scenarios: usize,
    dt_s: f64,
    seed: u64,
) -> DivergenceDiagnosticSummary {
    let report = run_oracle_comparison(spec, total_scenarios, seed, dt_s);
    let mut pocket_mismatch = 0usize;
    let mut high_drift = 0usize;
    let mut energy_exc = 0usize;
    let mut overlap_or_err = 0usize;

    for d in &report.sample_deltas {
        match d.failure_kind {
            GeometricFailureKind::PocketOutcomeMismatch => pocket_mismatch += 1,
            GeometricFailureKind::HighTrajectoryDrift => high_drift += 1,
            GeometricFailureKind::EnergyBalanceExceeded => energy_exc += 1,
            GeometricFailureKind::OverlapExceeded | GeometricFailureKind::SolverError => {
                overlap_or_err += 1
            }
            GeometricFailureKind::None => {}
        }
    }

    let mut per_regime = Vec::new();
    for reg in ScenarioRegime::ALL {
        let name = reg.as_str().to_string();
        if let Some(rs) = report.regimes.iter().find(|r| r.regime == name) {
            per_regime.push(RegimeDivergenceBreakdown {
                regime: name,
                total: rs.count,
                pocket_agreement_rate: rs.pocket_agreement_rate,
                failure_count: rs.failure_count,
                p95_pos_rmse_cm: rs.p95_pos_rmse_cm,
                max_energy_residual: rs.max_energy_residual,
            });
        }
    }

    DivergenceDiagnosticSummary {
        scenarios_audited: report.total_scenarios,
        total_failures: pocket_mismatch + high_drift + energy_exc + overlap_or_err,
        pocket_outcome_mismatch_count: pocket_mismatch,
        high_trajectory_drift_count: high_drift,
        energy_balance_exceeded_count: energy_exc,
        overlap_or_solver_err_count: overlap_or_err,
        per_regime,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn divergence_analyzer_summarizes_all_eight_regimes() {
        let spec = BoardSpec::icf_standard();
        let diag = analyze_oracle_divergences(&spec, 32, 3.0e-4, 2026);
        assert_eq!(diag.scenarios_audited, 32);
        assert_eq!(diag.per_regime.len(), 8);
    }
}
