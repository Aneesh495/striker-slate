use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use ss_math::{Homography3x3, LensDistortion};
use ss_rules::BoardSpec;

use crate::homography_cal::calibrate_camera_from_markers;
use crate::pipeline::{CalibrationError, CalibrationMeasurement, MeasurementOrigin};
use crate::video_track::{fit_deceleration_from_video_track, VideoTrackFrame};

/// Provenance metadata required for importing external high-FPS physical trial recordings.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PhysicalTrialManifest {
    pub recording_id: String,
    pub camera_fps: f64,
    pub consented_capture: bool,
    pub origin: MeasurementOrigin,
    pub board_spec_label: String,
    pub lens_distortion: Option<LensDistortion>,
    /// At least 4 marker correspondences: `((pixel_u, pixel_v), (board_x_cm, board_y_cm))`.
    pub board_markers: Vec<((f64, f64), (f64, f64))>,
}

/// Raw frame-by-frame disk center detection in pixel space.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PixelTrackObservation {
    pub frame_index: u64,
    pub timestamp_s: f64,
    pub u_px: f64,
    pub v_px: f64,
    pub confidence: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IngestedPhysicalTrial {
    pub trial_id: String,
    pub origin: MeasurementOrigin,
    pub mean_fps: f64,
    pub max_frame_jitter_ms: f64,
    pub homography_rmse_cm: f64,
    pub world_track: Vec<VideoTrackFrame>,
    pub measurement: CalibrationMeasurement,
}

/// Parses and validates a consented overhead camera pixel track CSV alongside its
/// manifest, projects pixels through Brown-Conrady undistortion + DLT homography into
/// physical `74x74 cm` coordinates, checks temporal jitter, and extracts deceleration fit.
pub fn ingest_physical_pixel_track(
    manifest: &PhysicalTrialManifest,
    observations: &[PixelTrackObservation],
    spec: &BoardSpec,
    min_confidence: f64,
) -> Result<IngestedPhysicalTrial, CalibrationError> {
    if manifest.origin != MeasurementOrigin::RealPhysicalTrial {
        return Err(CalibrationError::OriginMixingForbidden);
    }
    if !manifest.consented_capture {
        return Err(CalibrationError::MalformedRecord {
            line: 0,
            reason: "physical capture requires consented_capture = true".to_string(),
        });
    }
    if manifest.camera_fps < 60.0 || !manifest.camera_fps.is_finite() {
        return Err(CalibrationError::MalformedRecord {
            line: 0,
            reason: "camera_fps must be finite and >= 60.0 Hz for slide deceleration fitting"
                .to_string(),
        });
    }

    let cal = calibrate_camera_from_markers(
        spec,
        &manifest.board_markers,
        manifest.lens_distortion.as_ref(),
        MeasurementOrigin::RealPhysicalTrial,
    )?;

    let filtered: Vec<&PixelTrackObservation> = observations
        .iter()
        .filter(|o| {
            o.confidence >= min_confidence
                && o.timestamp_s.is_finite()
                && o.u_px.is_finite()
                && o.v_px.is_finite()
        })
        .collect();

    if filtered.len() < 8 {
        return Err(CalibrationError::MalformedRecord {
            line: 0,
            reason: format!(
                "insufficient valid observations ({}) after confidence filter",
                filtered.len()
            ),
        });
    }

    let mut world_track = Vec::with_capacity(filtered.len());
    let mut prev_t: Option<f64> = None;
    let nominal_dt = 1.0 / manifest.camera_fps;
    let mut max_jitter_ms = 0.0_f64;

    for (idx, obs) in filtered.iter().enumerate() {
        if let Some(pt) = prev_t {
            let dt = obs.timestamp_s - pt;
            if dt <= 0.0 {
                return Err(CalibrationError::MalformedRecord {
                    line: idx + 1,
                    reason: "non-monotonic timestamp in physical track".to_string(),
                });
            }
            let jitter = (dt - nominal_dt).abs() * 1000.0;
            max_jitter_ms = max_jitter_ms.max(jitter);
        }
        prev_t = Some(obs.timestamp_s);

        let (u_undist, v_undist) = match manifest.lens_distortion {
            Some(ref d) => d.undistort_pixel(obs.u_px, obs.v_px),
            None => (obs.u_px, obs.v_px),
        };
        let (x_cm, y_cm) = apply_homography(&cal.homography, u_undist, v_undist, idx + 1)?;
        world_track.push(VideoTrackFrame {
            frame_index: idx,
            time_s: obs.timestamp_s,
            x_cm,
            y_cm,
            confidence: obs.confidence,
        });
    }

    let fit = fit_deceleration_from_video_track(
        &world_track,
        MeasurementOrigin::RealPhysicalTrial,
        981.0,
    )?;
    let total_t = world_track.last().unwrap().time_s - world_track.first().unwrap().time_s;
    let mean_fps = (world_track.len() - 1) as f64 / total_t.max(1e-6);

    let (x0, y0) = (world_track.first().unwrap().x_cm, world_track.first().unwrap().y_cm);
    let (x1, y1) = (world_track.last().unwrap().x_cm, world_track.last().unwrap().y_cm);
    let net_disp = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt();

    let measurement = CalibrationMeasurement {
        trial_id: manifest.recording_id.clone(),
        origin: MeasurementOrigin::RealPhysicalTrial,
        kind: "striker_slide".to_string(),
        v_initial_cm_s: fit.v0_cm_s,
        slide_distance_cm: Some(net_disp),
        v_rebound_cm_s: None,
        rail_bounces: Some(0),
        pocketed: Some(false),
    };

    Ok(IngestedPhysicalTrial {
        trial_id: manifest.recording_id.clone(),
        origin: MeasurementOrigin::RealPhysicalTrial,
        mean_fps,
        max_frame_jitter_ms: max_jitter_ms,
        homography_rmse_cm: cal.reprojection_rmse_cm,
        world_track,
        measurement,
    })
}

fn apply_homography(
    h: &Homography3x3,
    u: f64,
    v: f64,
    line: usize,
) -> Result<(f64, f64), CalibrationError> {
    h.apply(u, v).map_err(|e| CalibrationError::MalformedRecord {
        line,
        reason: format!("pixel projection failed: {e}"),
    })
}

/// Loads pixel observations from CSV (`frame_index,timestamp_s,u_px,v_px,confidence`).
pub fn load_pixel_observations_csv(path: &Path) -> Result<Vec<PixelTrackObservation>, CalibrationError> {
    let raw = fs::read_to_string(path).map_err(|e| CalibrationError::Io(e.to_string()))?;
    let mut out = Vec::new();
    for (idx, line) in raw.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') || idx == 0 && trimmed.starts_with("frame") {
            continue;
        }
        let cols: Vec<&str> = trimmed.split(',').collect();
        if cols.len() < 5 {
            return Err(CalibrationError::MalformedRecord {
                line: idx + 1,
                reason: "expected 5 CSV columns: frame_index,timestamp_s,u_px,v_px,confidence"
                    .to_string(),
            });
        }
        let parse_f64 = |col: usize| -> Result<f64, CalibrationError> {
            cols[col]
                .trim()
                .parse::<f64>()
                .map_err(|e| CalibrationError::MalformedRecord {
                    line: idx + 1,
                    reason: format!("invalid float in column {}: {e}", col + 1),
                })
        };
        let frame_index =
            cols[0]
                .trim()
                .parse::<u64>()
                .map_err(|e| CalibrationError::MalformedRecord {
                    line: idx + 1,
                    reason: format!("invalid frame_index: {e}"),
                })?;
        out.push(PixelTrackObservation {
            frame_index,
            timestamp_s: parse_f64(1)?,
            u_px: parse_f64(2)?,
            v_px: parse_f64(3)?,
            confidence: parse_f64(4)?,
        });
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn physical_pixel_track_ingest_rejects_synthetic_and_projects_slide() {
        let spec = BoardSpec::icf_standard();
        let mut manifest = PhysicalTrialManifest {
            recording_id: "cam-run-01".to_string(),
            camera_fps: 120.0,
            consented_capture: true,
            origin: MeasurementOrigin::Synthetic,
            board_spec_label: "icf-standard".to_string(),
            lens_distortion: None,
            board_markers: vec![
                ((100.0, 100.0), (-32.55, 32.55)),
                ((900.0, 100.0), (32.55, 32.55)),
                ((900.0, 900.0), (32.55, -32.55)),
                ((100.0, 900.0), (-32.55, -32.55)),
            ],
        };

        let mut obs = Vec::new();
        for k in 0..30 {
            let t = k as f64 / 120.0;
            let y_cm = -20.0 + 180.0 * t - 0.5 * 220.0 * t * t;
            let v_px = 500.0 - y_cm * (800.0 / 65.1);
            obs.push(PixelTrackObservation {
                frame_index: k as u64,
                timestamp_s: t,
                u_px: 500.0,
                v_px,
                confidence: 0.98,
            });
        }

        let err = ingest_physical_pixel_track(&manifest, &obs, &spec, 0.75).unwrap_err();
        assert_eq!(err, CalibrationError::OriginMixingForbidden);

        manifest.origin = MeasurementOrigin::RealPhysicalTrial;
        let ingested = ingest_physical_pixel_track(&manifest, &obs, &spec, 0.75).unwrap();
        assert_eq!(ingested.origin, MeasurementOrigin::RealPhysicalTrial);
        assert!(ingested.homography_rmse_cm < 1e-3);
        assert!(ingested.max_frame_jitter_ms < 1e-3);
        assert!((ingested.measurement.v_initial_cm_s - 180.0).abs() < 5.0);
    }
}
