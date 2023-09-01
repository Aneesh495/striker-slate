use serde::{Deserialize, Serialize};

use crate::pipeline::{CalibrationError, MeasurementOrigin};
use crate::video_track::{fit_deceleration_from_video_track, VideoTrackFrame};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecelerationResidualDiagnostics {
    pub origin: MeasurementOrigin,
    pub sample_count: usize,
    pub residual_rmse_cm: f64,
    pub max_abs_residual_cm: f64,
    pub durbin_watson_stat: f64,
    pub autocorrelation_warning: bool,
}

/// Evaluates displacement regression residuals `e_k = s_obs(t_k) - (v0*t_k - 0.5*a*t_k^2)`
/// and computes the Durbin-Watson statistic to flag systematic camera-timestamp or surface-drag drift.
pub fn diagnose_track_fit_residuals(
    frames: &[VideoTrackFrame],
    origin: MeasurementOrigin,
    gravity_cm_s2: f64,
) -> Result<DecelerationResidualDiagnostics, CalibrationError> {
    let fit = fit_deceleration_from_video_track(frames, origin, gravity_cm_s2)?;
    let t0 = frames[0].time_s;
    let x0 = frames[0].x_cm;
    let y0 = frames[0].y_cm;
    let last = frames.last().unwrap();
    let dx = last.x_cm - x0;
    let dy = last.y_cm - y0;
    let len = dx.hypot(dy).max(1e-9);
    let ux = dx / len;
    let uy = dy / len;

    let mut resids = Vec::with_capacity(frames.len());
    for f in frames {
        let dt = f.time_s - t0;
        let s_obs = (f.x_cm - x0) * ux + (f.y_cm - y0) * uy;
        let s_pred = fit.v0_cm_s * dt - 0.5 * fit.decel_cm_s2 * dt * dt;
        resids.push(s_obs - s_pred);
    }

    let ss_res: f64 = resids.iter().map(|r| r * r).sum::<f64>().max(1e-12);
    let mut diff_sq = 0.0_f64;
    for w in resids.windows(2) {
        let d = w[1] - w[0];
        diff_sq += d * d;
    }
    let dw = diff_sq / ss_res;
    let max_abs = resids.iter().map(|r| r.abs()).fold(0.0_f64, f64::max);

    Ok(DecelerationResidualDiagnostics {
        origin,
        sample_count: resids.len(),
        residual_rmse_cm: (ss_res / resids.len().max(1) as f64).sqrt(),
        max_abs_residual_cm: max_abs,
        durbin_watson_stat: dw,
        autocorrelation_warning: dw < 1.1 || dw > 2.9,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::synth_video_gen::synthesize_high_fps_slide_track;

    #[test]
    fn residual_diagnostics_detects_clean_white_noise_fit() {
        let (frames, _) = synthesize_high_fps_slide_track(160.0, 0.145, 240.0, 0.03, 77);
        let diag =
            diagnose_track_fit_residuals(&frames, MeasurementOrigin::Synthetic, 981.0).unwrap();
        assert!(diag.residual_rmse_cm < 0.2);
        assert!(diag.durbin_watson_stat > 0.8 && diag.durbin_watson_stat < 3.2);
    }
}
