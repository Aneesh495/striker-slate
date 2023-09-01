use serde::{Deserialize, Serialize};
use ss_oracle::OracleComparisonReport;

use crate::verifier::VerificationReport;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegressionDiffReport {
    pub oracle_agreement_delta_pp: f64,
    pub oracle_p95_rmse_delta_cm: f64,
    pub regression_detected: bool,
    pub warnings: Vec<String>,
}

/// Compares a candidate `OracleComparisonReport` + `VerificationReport` against a prior
/// baseline, surfacing regressions in pocket agreement rate, p95 trajectory error, or gate pass state.
pub fn compare_acceptance_baselines(
    baseline_ora: &OracleComparisonReport,
    candidate_ora: &OracleComparisonReport,
    candidate_ver: &VerificationReport,
) -> RegressionDiffReport {
    let agree_delta =
        (candidate_ora.pocket_agreement_rate - baseline_ora.pocket_agreement_rate) * 100.0;
    let p95_delta = candidate_ora.p95_pos_rmse_cm - baseline_ora.p95_pos_rmse_cm;

    let mut warnings = Vec::new();
    if !candidate_ver.passed {
        warnings.push("candidate failed independent acceptance verification".to_string());
    }
    if agree_delta < -0.5 {
        warnings.push(format!(
            "oracle pocket agreement dropped by {:.2} percentage points",
            -agree_delta
        ));
    }
    if p95_delta > 0.25 {
        warnings.push(format!(
            "oracle p95 position RMSE worsened by {:.3} cm",
            p95_delta
        ));
    }

    RegressionDiffReport {
        oracle_agreement_delta_pp: agree_delta,
        oracle_p95_rmse_delta_cm: p95_delta,
        regression_detected: !warnings.is_empty(),
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_oracle::run_oracle_comparison;
    use ss_rules::BoardSpec;

    #[test]
    fn regression_comparator_detects_p95_degradation() {
        let spec = BoardSpec::icf_standard();
        let base = run_oracle_comparison(&spec, 24, 10, 3.0e-4);
        let mut cand = base.clone();
        cand.p95_pos_rmse_cm += 0.6;
        let ver = VerificationReport {
            schema_version: 1,
            source_revision: "test".to_string(),
            verified_files: 6,
            g01_replays_verified: 4,
            g02_scenarios_checked: 24,
            g03_portfolio_verified: true,
            g04_seeds_verified: 3,
            g05_decisions_recomputed: 12,
            g06_tournament_games: 10,
            passed: true,
        };
        let diff = compare_acceptance_baselines(&base, &cand, &ver);
        assert!(diff.regression_detected);
        assert!(!diff.warnings.is_empty());
    }
}
