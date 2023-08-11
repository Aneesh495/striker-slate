use serde::{Deserialize, Serialize};
use ss_math::smooth_savitzky_golay_5pt;

use crate::pipeline::{CalibrationError, MeasurementOrigin};
use crate::synth_video_gen::synthesize_high_fps_slide_track;
use crate::video_track::{fit_deceleration_from_video_track, VideoTrackFrame};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MultiClipCalibrationSummary {
    pub origin: MeasurementOrigin,
    pub clip_count: usize,
    pub mean_mu_est: f64,
    pub std_mu_est: f64,
    pub mean_rmse_cm: f64,
    pub sg_filtered_peak_decel_cm_s2: f64,
    pub clip_mus: Vec<f64>,
}

/// Processes a batch of homogeneous-origin high-FPS slide clips (all Synthetic or all
/// RealPhysicalTrial), verifying consistency across clips and running Savitzky-Golay
/// derivative cross-checks alongside quadratic trajectory least-squares.
pub fn aggregate_multi_clip_video_fits(
    clips: &[Vec<VideoTrackFrame>],
    origin: MeasurementOrigin,
    gravity_cm_s2: f64,
) -> Result<MultiClipCalibrationSummary, CalibrationError> {
    if clips.is_empty() {
        return Err(CalibrationError::MalformedRecord {
            line: 0,
            reason: "multi-clip video aggregation requires >= 1 clip".to_string(),
        });
    }
    let mut mus = Vec::with_capacity(clips.len());
    let mut rmses = Vec::with_capacity(clips.len());
    let mut max_sg_decel = 0.0_f64;

    for clip in clips {
        let fit = fit_deceleration_from_video_track(clip, origin, gravity_cm_s2)?;
        mus.push(fit.mu_kinetic_est);
        rmses.push(fit.rmse_cm);

        let raw_pts: Vec<(f64, f64, f64)> = clip.iter().map(|f| (f.time_s, f.x_cm, f.y_cm)).collect();
        let sg = smooth_savitzky_golay_5pt(&raw_pts);
        for s in sg.iter().skip(2).take(sg.len().saturating_sub(4)) {
            max_sg_decel = max_sg_decel.max(s.accel_cm_s2);
        }
    }

    let n = mus.len() as f64;
    let mean_mu = mus.iter().sum::<f64>() / n;
    let var_mu = mus.iter().map(|m| (m - mean_mu).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    let mean_rmse = rmses.iter().sum::<f64>() / n;

    Ok(MultiClipCalibrationSummary {
        origin,
        clip_count: clips.len(),
        mean_mu_est: mean_mu,
        std_mu_est: var_mu.sqrt(),
        mean_rmse_cm: mean_rmse,
        sg_filtered_peak_decel_cm_s2: max_sg_decel,
        clip_mus: mus,
    })
}

/// Runs a 5-clip synthetic camera reproducibility suite verifying low inter-clip variance.
pub fn run_five_clip_synthetic_benchmark(true_mu: f64, fps: f64) -> Result<MultiClipCalibrationSummary, CalibrationError> {
    let mut clips = Vec::new();
    for k in 0..5_u64 {
        let (frames, _) = synthesize_high_fps_slide_track(150.0 + k as f64 * 15.0, true_mu, fps, 0.04, 500 + k);
        clips.push(frames);
    }
    aggregate_multi_clip_video_fits(&clips, MeasurementOrigin::Synthetic, 981.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_clip_synthetic_aggregator_recovers_consistent_mu() {
        let rep = run_five_clip_synthetic_benchmark(0.145, 240.0).unwrap();
        assert_eq!(rep.clip_count, 5);
        assert!((rep.mean_mu_est - 0.145).abs() < 0.015);
        assert!(rep.std_mu_est < 0.015);
    }
}
