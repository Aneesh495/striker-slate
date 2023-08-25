use serde::{Deserialize, Serialize};
use ss_math::nelder_mead_minimize;

use crate::pipeline::{CalibrationError, CalibrationMeasurement, MeasurementOrigin};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct JointSurfaceCalibrationFit {
    pub origin: MeasurementOrigin,
    pub mu_striker: f64,
    pub mu_coin: f64,
    pub restitution_rail: f64,
    pub loss_mse: f64,
    pub solver_evals: usize,
}

/// Jointly calibrates `(mu_striker, mu_coin, e_rail)` via Nelder-Mead simplex optimization
/// over a homogeneous-origin measurement dataset, refusing any origin contamination.
pub fn joint_optimize_calibration_params(
    measurements: &[CalibrationMeasurement],
    expected_origin: MeasurementOrigin,
) -> Result<JointSurfaceCalibrationFit, CalibrationError> {
    if measurements.is_empty() {
        return Err(CalibrationError::MalformedRecord {
            line: 0,
            reason: "joint calibration requires >= 1 measurement".to_string(),
        });
    }
    if measurements.iter().any(|m| m.origin != expected_origin) {
        return Err(CalibrationError::OriginMixingForbidden);
    }

    let g = 981.0_f64;
    let eval_fn = |x: &[f64]| -> f64 {
        let mu_s = x[0].clamp(0.03, 0.48);
        let mu_c = x[1].clamp(0.03, 0.58);
        let e_r = x[2].clamp(0.40, 0.99);

        let mut sse = 0.0_f64;
        let mut cnt = 0usize;
        for m in measurements {
            if m.kind == "striker_slide" {
                if let Some(d_obs) = m.slide_distance_cm {
                    let d_pred = (m.v_initial_cm_s * m.v_initial_cm_s) / (2.0 * g * mu_s);
                    let e = d_pred - d_obs;
                    sse += e * e;
                    cnt += 1;
                }
            } else if m.kind == "coin_slide" {
                if let Some(d_obs) = m.slide_distance_cm {
                    let d_pred = (m.v_initial_cm_s * m.v_initial_cm_s) / (2.0 * g * mu_c);
                    let e = d_pred - d_obs;
                    sse += e * e;
                    cnt += 1;
                }
            } else if m.kind == "rail_rebound" {
                if let Some(v_obs) = m.v_rebound_cm_s {
                    let b = m.rail_bounces.unwrap_or(1).max(1) as i32;
                    let v_pred = m.v_initial_cm_s * e_r.powi(b);
                    let e = (v_pred - v_obs) * 0.25;
                    sse += e * e;
                    cnt += 1;
                }
            }
        }
        // Soft regularization inside box
        let pen = if x[0] < 0.03 || x[0] > 0.48 || x[1] < 0.03 || x[1] > 0.58 {
            1e4
        } else {
            0.0
        };
        sse / cnt.max(1) as f64 + pen
    };

    let res = nelder_mead_minimize(eval_fn, &[0.16, 0.20, 0.82], &[0.03, 0.03, 0.05], 1e-8, 350);
    Ok(JointSurfaceCalibrationFit {
        origin: expected_origin,
        mu_striker: res.x[0].clamp(0.03, 0.48),
        mu_coin: res.x[1].clamp(0.03, 0.58),
        restitution_rail: res.x[2].clamp(0.40, 0.99),
        loss_mse: res.f_val,
        solver_evals: res.evals,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::calibrate_from_synthetic;
    use ss_physics::SurfaceProfile;
    use ss_rules::BoardSpec;

    #[test]
    fn joint_simplex_calibrator_recovers_surface_constants() {
        let spec = BoardSpec::icf_standard();
        let surf = SurfaceProfile::tournament_powdered();
        let (meas, _) = calibrate_from_synthetic(&spec, &surf);
        let joint = joint_optimize_calibration_params(&meas, MeasurementOrigin::Synthetic).unwrap();
        assert!((joint.mu_striker - surf.mu_kinetic_striker.to_f64()).abs() < 0.015);
        assert!((joint.mu_coin - surf.mu_kinetic_coin.to_f64()).abs() < 0.015);
    }
}
