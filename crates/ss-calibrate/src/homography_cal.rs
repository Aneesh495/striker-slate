use serde::{Deserialize, Serialize};
use ss_math::{estimate_homography_dlt, Homography3x3, LensDistortion};
use ss_physics::pocket_centers;
use ss_rules::BoardSpec;

use crate::pipeline::{CalibrationError, MeasurementOrigin};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CameraCalibrationResult {
    pub origin: MeasurementOrigin,
    pub homography: Homography3x3,
    pub reprojection_rmse_cm: f64,
    pub markers_used: usize,
}

/// Calibrates overhead camera pixel coordinates to `74x74 cm` board space using
/// the four pocket centers plus four baseline end-circle markers via DLT homography.
pub fn calibrate_camera_from_markers(
    spec: &BoardSpec,
    pixel_markers: &[((f64, f64), (f64, f64))],
    distortion: Option<&LensDistortion>,
    origin: MeasurementOrigin,
) -> Result<CameraCalibrationResult, CalibrationError> {
    let corrected: Vec<((f64, f64), (f64, f64))> = pixel_markers
        .iter()
        .map(|&((u, v), world)| {
            let uv = match distortion {
                Some(d) => d.undistort_pixel(u, v),
                None => (u, v),
            };
            (uv, world)
        })
        .collect();

    let (homography, rmse) = estimate_homography_dlt(&corrected).map_err(|e| {
        CalibrationError::MalformedRecord {
            line: 0,
            reason: format!("homography calibration failed: {e}"),
        }
    })?;
    let _ = pocket_centers(spec);
    Ok(CameraCalibrationResult {
        origin,
        homography,
        reprojection_rmse_cm: rmse,
        markers_used: corrected.len(),
    })
}
