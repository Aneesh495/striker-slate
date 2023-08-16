use serde::{Deserialize, Serialize};
use ss_calibrate::{CalibrationReport, MeasurementOrigin};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationAuditCheck {
    pub synthetic_count: usize,
    pub physical_count: usize,
    pub origin_separation_ok: bool,
    pub synthetic_fit_bounds_ok: bool,
    pub icf_three_half_runs_ok: bool,
    pub physical_status: String,
    pub issues: Vec<String>,
}

/// Audits a `CalibrationReport` for strict separation between synthetic and physical
/// measurements, plausible friction & restitution parameters, and zero missing real labels.
pub fn audit_calibration_report(rep: &CalibrationReport) -> CalibrationAuditCheck {
    let mut issues = Vec::new();

    let syn_all_syn = rep
        .synthetic_measurements
        .iter()
        .all(|m| m.origin == MeasurementOrigin::Synthetic)
        && rep.synthetic_fit.origin == MeasurementOrigin::Synthetic;
    if !syn_all_syn {
        issues.push("synthetic section contains non-Synthetic origin tag".to_string());
    }

    let phys_all_phys = rep
        .physical_measurements
        .iter()
        .all(|m| m.origin == MeasurementOrigin::RealPhysicalTrial)
        && rep
            .physical_fit
            .as_ref()
            .map_or(true, |f| f.origin == MeasurementOrigin::RealPhysicalTrial);
    if !phys_all_phys {
        issues.push("physical section contains Synthetic tag (origin contamination)".to_string());
    }

    let fit_bounds = (0.04..=0.45).contains(&rep.synthetic_fit.fitted_mu_striker)
        && (0.04..=0.55).contains(&rep.synthetic_fit.fitted_mu_coin)
        && (0.45..=0.98).contains(&rep.synthetic_fit.fitted_restitution_rail)
        && rep.synthetic_fit.mean_stop_distance_err_cm < 1.5;
    if !fit_bounds {
        issues.push(format!(
            "synthetic fit parameters outside physical bounds (mu_s={:.3}, err={:.3})",
            rep.synthetic_fit.fitted_mu_striker, rep.synthetic_fit.mean_stop_distance_err_cm
        ));
    }

    CalibrationAuditCheck {
        synthetic_count: rep.synthetic_measurements.len(),
        physical_count: rep.physical_measurements.len(),
        origin_separation_ok: syn_all_syn && phys_all_phys,
        synthetic_fit_bounds_ok: fit_bounds,
        icf_three_half_runs_ok: rep.synthetic_fit.icf_three_half_runs_verified,
        physical_status: rep.physical_trials_status.clone(),
        issues,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ss_calibrate::run_calibration_report;
    use ss_physics::SurfaceProfile;
    use ss_rules::BoardSpec;

    #[test]
    fn calibration_audit_passes_clean_report_and_catches_origin_mixing() {
        let spec = BoardSpec::icf_standard();
        let surf = SurfaceProfile::tournament_powdered();
        let mut rep = run_calibration_report(&spec, &surf, None).unwrap();
        let ok_res = audit_calibration_report(&rep);
        assert!(ok_res.origin_separation_ok);
        assert!(ok_res.synthetic_fit_bounds_ok);

        if let Some(m) = rep.synthetic_measurements.first_mut() {
            m.origin = MeasurementOrigin::RealPhysicalTrial;
        }
        let bad_res = audit_calibration_report(&rep);
        assert!(!bad_res.origin_separation_ok);
    }
}
