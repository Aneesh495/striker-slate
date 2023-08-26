use serde::{Deserialize, Serialize};

use crate::pipeline::{CalibrationFit, MeasurementOrigin};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationDriftComparison {
    pub baseline_origin: MeasurementOrigin,
    pub candidate_origin: MeasurementOrigin,
    pub same_origin: bool,
    pub delta_mu_striker: f64,
    pub delta_mu_coin: f64,
    pub delta_e_rail: f64,
    pub drift_exceeds_tolerance: bool,
    pub warning: Option<String>,
}

/// Compares two calibration fits to quantify surface wear or camera drift across sessions,
/// clearly flagging whether origins differ (Synthetic vs RealPhysicalTrial).
pub fn compare_calibration_fits(
    baseline: &CalibrationFit,
    candidate: &CalibrationFit,
    mu_tolerance: f64,
) -> CalibrationDriftComparison {
    let d_mu_s = candidate.fitted_mu_striker - baseline.fitted_mu_striker;
    let d_mu_c = candidate.fitted_mu_coin - baseline.fitted_mu_coin;
    let d_e = candidate.fitted_restitution_rail - baseline.fitted_restitution_rail;

    let same_origin = baseline.origin == candidate.origin;
    let exceeds = d_mu_s.abs() > mu_tolerance || d_mu_c.abs() > mu_tolerance || d_e.abs() > 0.08;
    let warning = if !same_origin {
        Some("cross-origin comparison: do not merge synthetic and physical fits".to_string())
    } else if exceeds {
        Some(format!(
            "surface parameter drift exceeds tolerance ({:.4} vs {:.4})",
            d_mu_s.abs().max(d_mu_c.abs()),
            mu_tolerance
        ))
    } else {
        None
    };

    CalibrationDriftComparison {
        baseline_origin: baseline.origin,
        candidate_origin: candidate.origin,
        same_origin,
        delta_mu_striker: d_mu_s,
        delta_mu_coin: d_mu_c,
        delta_e_rail: d_e,
        drift_exceeds_tolerance: exceeds,
        warning,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::calibrate_from_synthetic;
    use ss_physics::SurfaceProfile;
    use ss_rules::BoardSpec;

    #[test]
    fn calibration_diff_detects_powder_to_dry_surface_shift() {
        let spec = BoardSpec::icf_standard();
        let (_, f_pow) = calibrate_from_synthetic(&spec, &SurfaceProfile::tournament_powdered());
        let (_, f_dry) = calibrate_from_synthetic(&spec, &SurfaceProfile::worn_dry());
        let diff = compare_calibration_fits(&f_pow, &f_dry, 0.02);
        assert!(diff.same_origin);
        assert!(diff.drift_exceeds_tolerance);
        assert!(diff.delta_mu_striker > 0.05);
    }
}
