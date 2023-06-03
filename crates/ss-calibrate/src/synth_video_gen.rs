use ss_math::ChaCha8Rng;

use crate::pipeline::MeasurementOrigin;
use crate::video_track::{fit_deceleration_from_video_track, DecelerationCurveFit, VideoTrackFrame};

/// Synthesizes deterministic high-FPS (`240 Hz`) centroid tracks with Gaussian
/// optical measurement noise for calibrating and testing the video tracker pipeline.
/// Strictly returns `MeasurementOrigin::Synthetic` so synthetic frames cannot masquerade as real captures.
pub fn synthesize_high_fps_slide_track(
    v0_cm_s: f64,
    mu_true: f64,
    fps: f64,
    sigma_px_cm: f64,
    seed: u64,
) -> (Vec<VideoTrackFrame>, DecelerationCurveFit) {
    let g = 981.0_f64;
    let decel = mu_true * g;
    let t_stop = v0_cm_s / decel.max(1e-6);
    let dt = 1.0 / fps.max(60.0);
    let mut rng = ChaCha8Rng::from_seed(seed);

    let mut frames = Vec::new();
    let mut idx = 0_usize;
    let mut t = 0.0_f64;
    while t < t_stop * 0.95 {
        let s = v0_cm_s * t - 0.5 * decel * t * t;
        let angle = 0.65_f64;
        let x = s * angle.cos() + rng.next_normal() * sigma_px_cm;
        let y = s * angle.sin() + rng.next_normal() * sigma_px_cm;
        frames.push(VideoTrackFrame {
            frame_index: idx,
            time_s: t,
            x_cm: x,
            y_cm: y,
            confidence: 0.98,
        });
        idx += 1;
        t += dt;
    }

    let fit = fit_deceleration_from_video_track(&frames, MeasurementOrigin::Synthetic, g).unwrap();
    (frames, fit)
}
