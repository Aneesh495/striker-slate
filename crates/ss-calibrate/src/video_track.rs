use serde::{Deserialize, Serialize};
use ss_math::{solve_weighted_least_squares, DenseMat};

use crate::pipeline::{CalibrationError, MeasurementOrigin};

/// High-frame-rate physical Carrom trial centroid observation (`t_s, x_cm, y_cm`).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct VideoTrackFrame {
    pub frame_index: usize,
    pub time_s: f64,
    pub x_cm: f64,
    pub y_cm: f64,
    pub confidence: f64,
}

/// Fitted deceleration curve `s(t) = s0 + v0*t - 0.5*a*t^2` from high-FPS centroids.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DecelerationCurveFit {
    pub origin: MeasurementOrigin,
    pub frames_used: usize,
    pub v0_cm_s: f64,
    pub decel_cm_s2: f64,
    pub mu_kinetic_est: f64,
    pub rmse_cm: f64,
}

/// Fits a constant Coulomb deceleration trajectory to timestamped high-FPS centroids
/// via weighted ridge least squares (`ss-math::DenseMat`), keeping physical origin intact.
pub fn fit_deceleration_from_video_track(
    frames: &[VideoTrackFrame],
    origin: MeasurementOrigin,
    gravity_cm_s2: f64,
) -> Result<DecelerationCurveFit, CalibrationError> {
    if frames.len() < 4 {
        return Err(CalibrationError::MalformedRecord {
            line: 0,
            reason: "need at least 4 video frames to fit deceleration".to_string(),
        });
    }
    let t0 = frames[0].time_s;
    let x0 = frames[0].x_cm;
    let y0 = frames[0].y_cm;
    let last = &frames[frames.len() - 1];
    let dir_x = last.x_cm - x0;
    let dir_y = last.y_cm - y0;
    let norm = dir_x.hypot(dir_y).max(1e-6);
    let ux = dir_x / norm;
    let uy = dir_y / norm;

    let m = frames.len();
    let mut a = DenseMat::zeros(m, 3);
    let mut b = vec![0.0_f64; m];
    let mut w = vec![1.0_f64; m];

    for (i, f) in frames.iter().enumerate() {
        let dt = (f.time_s - t0).max(0.0);
        let s = (f.x_cm - x0) * ux + (f.y_cm - y0) * uy;
        a.set(i, 0, 1.0);
        a.set(i, 1, dt);
        a.set(i, 2, -0.5 * dt * dt);
        b[i] = s;
        w[i] = f.confidence.clamp(0.05, 1.0);
    }

    let params = solve_weighted_least_squares(&a, &b, &w, 1e-8).map_err(|e| {
        CalibrationError::MalformedRecord {
            line: 0,
            reason: format!("least squares fit failed: {e}"),
        }
    })?;

    let mut sq_err = 0.0;
    for i in 0..m {
        let pred = a.get(i, 0) * params[0] + a.get(i, 1) * params[1] + a.get(i, 2) * params[2];
        let err = pred - b[i];
        sq_err += err * err;
    }

    let decel = params[2].max(0.0);
    Ok(DecelerationCurveFit {
        origin,
        frames_used: m,
        v0_cm_s: params[1],
        decel_cm_s2: decel,
        mu_kinetic_est: decel / gravity_cm_s2.max(1e-6),
        rmse_cm: (sq_err / (m as f64)).sqrt(),
    })
}
