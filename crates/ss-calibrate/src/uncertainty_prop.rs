use serde::{Deserialize, Serialize};
use ss_math::SplitMix64;

use crate::pipeline::{CalibrationError, CalibrationFit, CalibrationMeasurement, MeasurementOrigin};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ParameterInterval {
    pub mean: f64,
    pub std_err: f64,
    pub ci95_low: f64,
    pub ci95_high: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibrationUncertaintyReport {
    pub origin: MeasurementOrigin,
    pub bootstrap_resamples: usize,
    pub mu_striker_ci: ParameterInterval,
    pub mu_coin_ci: ParameterInterval,
    pub e_rail_ci: ParameterInterval,
    pub icf_three_half_runs_lower_m: f64,
    pub icf_three_half_runs_upper_m: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistributionDivergence {
    pub synthetic_count: usize,
    pub physical_count: usize,
    pub slide_wasserstein1_cm: f64,
    pub rebound_wasserstein1_cm_s: f64,
    pub origin_audit_passed: bool,
}

/// Estimates bootstrap confidence intervals for calibrated friction & restitution parameters
/// from a homogeneous set of measurements (never mixing `Synthetic` and `RealPhysicalTrial`).
pub fn bootstrap_calibration_uncertainty(
    measurements: &[CalibrationMeasurement],
    base_fit: &CalibrationFit,
    resamples: usize,
    seed: u64,
) -> Result<CalibrationUncertaintyReport, CalibrationError> {
    if measurements.is_empty() || resamples < 16 {
        return Err(CalibrationError::MalformedRecord {
            line: 0,
            reason: "need non-empty measurements and >= 16 bootstrap resamples".to_string(),
        });
    }
    let expected_origin = base_fit.origin;
    if measurements.iter().any(|m| m.origin != expected_origin) {
        return Err(CalibrationError::OriginMixingForbidden);
    }

    let striker_samples: Vec<&CalibrationMeasurement> = measurements
        .iter()
        .filter(|m| m.kind == "striker_slide" && m.slide_distance_cm.is_some())
        .collect();
    let coin_samples: Vec<&CalibrationMeasurement> = measurements
        .iter()
        .filter(|m| m.kind == "coin_slide" && m.slide_distance_cm.is_some())
        .collect();
    let rail_samples: Vec<&CalibrationMeasurement> = measurements
        .iter()
        .filter(|m| m.kind == "rail_rebound" && m.v_rebound_cm_s.is_some())
        .collect();

    let mut rng = SplitMix64::new(seed);
    let mut mu_s_vals = Vec::with_capacity(resamples);
    let mut mu_c_vals = Vec::with_capacity(resamples);
    let mut e_r_vals = Vec::with_capacity(resamples);
    let g = 981.0_f64;

    for _ in 0..resamples {
        if striker_samples.is_empty() {
            mu_s_vals.push(base_fit.fitted_mu_striker);
        } else {
            let mut sum = 0.0;
            for _ in 0..striker_samples.len() {
                let m = striker_samples[(rng.next_u64() as usize) % striker_samples.len()];
                let d = m.slide_distance_cm.unwrap().max(1e-3);
                sum += (m.v_initial_cm_s * m.v_initial_cm_s) / (2.0 * g * d);
            }
            mu_s_vals.push(sum / striker_samples.len() as f64);
        }

        if coin_samples.is_empty() {
            mu_c_vals.push(base_fit.fitted_mu_coin);
        } else {
            let mut sum = 0.0;
            for _ in 0..coin_samples.len() {
                let m = coin_samples[(rng.next_u64() as usize) % coin_samples.len()];
                let d = m.slide_distance_cm.unwrap().max(1e-3);
                sum += (m.v_initial_cm_s * m.v_initial_cm_s) / (2.0 * g * d);
            }
            mu_c_vals.push(sum / coin_samples.len() as f64);
        }

        if rail_samples.is_empty() {
            e_r_vals.push(base_fit.fitted_restitution_rail);
        } else {
            let mut sum = 0.0;
            for _ in 0..rail_samples.len() {
                let m = rail_samples[(rng.next_u64() as usize) % rail_samples.len()];
                let vr = m.v_rebound_cm_s.unwrap();
                let b = m.rail_bounces.unwrap_or(1).max(1) as i32;
                let ratio = (vr / m.v_initial_cm_s.max(1e-3)).clamp(0.05, 0.99);
                sum += ratio.powf(1.0 / b as f64);
            }
            e_r_vals.push(sum / rail_samples.len() as f64);
        }
    }

    let mu_striker_ci = summarize_interval(&mut mu_s_vals);
    let mu_coin_ci = summarize_interval(&mut mu_c_vals);
    let e_rail_ci = summarize_interval(&mut e_r_vals);

    // Propagate friction uncertainty into tournament 3.5-run stroke distance (v0 ~ 320 cm/s).
    let v_ref = 320.0_f64;
    let d_low_m = (v_ref * v_ref) / (2.0 * g * mu_striker_ci.ci95_high.max(1e-4)) / 100.0;
    let d_high_m = (v_ref * v_ref) / (2.0 * g * mu_striker_ci.ci95_low.max(1e-4)) / 100.0;

    Ok(CalibrationUncertaintyReport {
        origin: expected_origin,
        bootstrap_resamples: resamples,
        mu_striker_ci,
        mu_coin_ci,
        e_rail_ci,
        icf_three_half_runs_lower_m: d_low_m,
        icf_three_half_runs_upper_m: d_high_m,
    })
}

fn summarize_interval(vals: &mut [f64]) -> ParameterInterval {
    vals.sort_by(|a, b| a.total_cmp(b));
    let n = vals.len() as f64;
    let mean = vals.iter().sum::<f64>() / n;
    let var = vals.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    let lo_idx = ((0.025 * (vals.len() - 1) as f64).floor() as usize).min(vals.len() - 1);
    let hi_idx = ((0.975 * (vals.len() - 1) as f64).ceil() as usize).min(vals.len() - 1);
    ParameterInterval {
        mean,
        std_err: var.sqrt(),
        ci95_low: vals[lo_idx],
        ci95_high: vals[hi_idx],
    }
}

/// Computes empirical 1-Wasserstein distance between kept-separate Synthetic and RealPhysicalTrial datasets.
pub fn compare_origin_distributions(
    synthetic: &[CalibrationMeasurement],
    physical: &[CalibrationMeasurement],
) -> Result<DistributionDivergence, CalibrationError> {
    if synthetic.iter().any(|m| m.origin != MeasurementOrigin::Synthetic)
        || physical
            .iter()
            .any(|m| m.origin != MeasurementOrigin::RealPhysicalTrial)
    {
        return Err(CalibrationError::OriginMixingForbidden);
    }

    let s_slides: Vec<f64> = synthetic.iter().filter_map(|m| m.slide_distance_cm).collect();
    let p_slides: Vec<f64> = physical.iter().filter_map(|m| m.slide_distance_cm).collect();
    let s_reb: Vec<f64> = synthetic.iter().filter_map(|m| m.v_rebound_cm_s).collect();
    let p_reb: Vec<f64> = physical.iter().filter_map(|m| m.v_rebound_cm_s).collect();

    Ok(DistributionDivergence {
        synthetic_count: synthetic.len(),
        physical_count: physical.len(),
        slide_wasserstein1_cm: wasserstein_1d(&s_slides, &p_slides),
        rebound_wasserstein1_cm_s: wasserstein_1d(&s_reb, &p_reb),
        origin_audit_passed: true,
    })
}

fn wasserstein_1d(a_in: &[f64], b_in: &[f64]) -> f64 {
    if a_in.is_empty() || b_in.is_empty() {
        return 0.0;
    }
    let mut a = a_in.to_vec();
    let mut b = b_in.to_vec();
    a.sort_by(|x, y| x.total_cmp(y));
    b.sort_by(|x, y| x.total_cmp(y));
    let bins = 64;
    let mut acc = 0.0;
    for k in 0..bins {
        let q = (k as f64 + 0.5) / bins as f64;
        let va = quantile_sorted(&a, q);
        let vb = quantile_sorted(&b, q);
        acc += (va - vb).abs();
    }
    acc / bins as f64
}

fn quantile_sorted(sorted: &[f64], q: f64) -> f64 {
    if sorted.len() == 1 {
        return sorted[0];
    }
    let pos = q.clamp(0.0, 1.0) * (sorted.len() - 1) as f64;
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let frac = pos - lo as f64;
    sorted[lo] * (1.0 - frac) + sorted[hi] * frac
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::calibrate_from_synthetic;
    use ss_physics::SurfaceProfile;
    use ss_rules::BoardSpec;

    #[test]
    fn bootstrap_uncertainty_preserves_origin_and_brackets_fit() {
        let spec = BoardSpec::icf_standard();
        let surf = SurfaceProfile::tournament_powdered();
        let (meas, fit) = calibrate_from_synthetic(&spec, &surf);
        let uq = bootstrap_calibration_uncertainty(&meas, &fit, 64, 42).unwrap();
        assert_eq!(uq.origin, MeasurementOrigin::Synthetic);
        assert!(uq.mu_striker_ci.ci95_low <= uq.mu_striker_ci.mean);
        assert!(uq.mu_striker_ci.mean <= uq.mu_striker_ci.ci95_high);
        assert!(uq.icf_three_half_runs_lower_m <= uq.icf_three_half_runs_upper_m);
    }
}
