use serde::{Deserialize, Serialize};
use ss_math::{LensDistortion, SplitMix64};
use ss_rules::BoardSpec;

use crate::homography_cal::calibrate_camera_from_markers;
use crate::pipeline::{CalibrationError, MeasurementOrigin};
use crate::synth_video_gen::synthesize_high_fps_slide_track;
use crate::video_track::fit_deceleration_from_video_track;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraBenchmarkSummary {
    pub origin: MeasurementOrigin,
    pub fps: f64,
    pub pixel_noise_sigma: f64,
    pub homography_rmse_cm: f64,
    pub true_mu: f64,
    pub recovered_mu: f64,
    pub mu_abs_error: f64,
    pub round_trip_passed: bool,
}

/// Executes an end-to-end synthetic overhead camera benchmark:
/// projects ground-truth 3D/2D tracks through lens distortion & rotated homography,
/// adds subpixel quantization noise, recovers homography + Coulomb friction, and measures error.
pub fn run_synthetic_camera_recovery_benchmark(
    spec: &BoardSpec,
    true_mu: f64,
    fps: f64,
    pixel_noise_sigma: f64,
    seed: u64,
) -> Result<CameraBenchmarkSummary, CalibrationError> {
    let origin = MeasurementOrigin::Synthetic;
    let scale_px_per_cm = 12.5;
    let (world_track, _) = synthesize_high_fps_slide_track(
        165.0,
        true_mu,
        fps,
        pixel_noise_sigma / scale_px_per_cm,
        seed,
    );

    let distortion = LensDistortion {
        cx: 640.0,
        cy: 512.0,
        fx: 920.0,
        fy: 920.0,
        k1: -0.025,
        k2: 0.002,
        p1: 0.0,
        p2: 0.0,
    };

    let theta = 0.035_f64;
    let world_to_px = |wx: f64, wy: f64| -> (f64, f64) {
        let rx = wx * theta.cos() - wy * theta.sin();
        let ry = wx * theta.sin() + wy * theta.cos();
        (640.0 + rx * scale_px_per_cm, 512.0 - ry * scale_px_per_cm)
    };

    let board_corners_cm = [
        (-32.55, 32.55),
        (32.55, 32.55),
        (32.55, -32.55),
        (-32.55, -32.55),
        (0.0, 25.26),
        (25.26, 0.0),
    ];
    let markers: Vec<((f64, f64), (f64, f64))> = board_corners_cm
        .iter()
        .map(|&(x, y)| (world_to_px(x, y), (x, y)))
        .collect();

    let cal = calibrate_camera_from_markers(spec, &markers, Some(&distortion), origin)?;

    // Perturb track observations with bounded PRNG noise and re-fit deceleration
    let mut rng = SplitMix64::new(seed);
    let mut noisy_frames = world_track.clone();
    for f in &mut noisy_frames {
        let dx_cm = (rng.next_f64() - 0.5) * 2.0 * (pixel_noise_sigma / scale_px_per_cm);
        let dy_cm = (rng.next_f64() - 0.5) * 2.0 * (pixel_noise_sigma / scale_px_per_cm);
        f.x_cm += dx_cm;
        f.y_cm += dy_cm;
    }

    let fit = fit_deceleration_from_video_track(&noisy_frames, origin, 981.0)?;
    let mu_err = (fit.mu_kinetic_est - true_mu).abs();

    Ok(CameraBenchmarkSummary {
        origin,
        fps,
        pixel_noise_sigma,
        homography_rmse_cm: cal.reprojection_rmse_cm,
        true_mu,
        recovered_mu: fit.mu_kinetic_est,
        mu_abs_error: mu_err,
        round_trip_passed: mu_err < 0.025 && cal.reprojection_rmse_cm < 0.25,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn synthetic_camera_benchmark_recovers_mu_within_tolerance() {
        let spec = BoardSpec::icf_standard();
        let res = run_synthetic_camera_recovery_benchmark(&spec, 0.145, 180.0, 0.4, 99).unwrap();
        assert_eq!(res.origin, MeasurementOrigin::Synthetic);
        assert!(res.round_trip_passed, "err={} rmse={}", res.mu_abs_error, res.homography_rmse_cm);
    }
}
