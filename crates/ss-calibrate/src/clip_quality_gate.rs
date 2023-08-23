use serde::{Deserialize, Serialize};

use crate::trial_ingest::{PhysicalTrialManifest, PixelTrackObservation};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipQualityReport {
    pub accepted: bool,
    pub total_frames: usize,
    pub valid_confidence_fraction: f64,
    pub max_frame_gap_ratio: f64,
    pub min_displacement_px: f64,
    pub rejection_reasons: Vec<String>,
}

/// Validates consented overhead physical video tracking captures before fitting,
/// rejecting low-confidence, dropped-frame, static, or short clips.
pub fn validate_physical_clip_quality(
    manifest: &PhysicalTrialManifest,
    obs: &[PixelTrackObservation],
) -> ClipQualityReport {
    let mut reasons = Vec::new();
    if !manifest.consented_capture {
        reasons.push("missing consented_capture flag".to_string());
    }
    if manifest.camera_fps < 60.0 {
        reasons.push(format!("camera FPS ({:.1}) below 60 Hz minimum", manifest.camera_fps));
    }
    if manifest.board_markers.len() < 4 {
        reasons.push("fewer than 4 calibration board corner markers".to_string());
    }

    let valid: Vec<&PixelTrackObservation> = obs.iter().filter(|o| o.confidence >= 0.70).collect();
    let conf_frac = valid.len() as f64 / obs.len().max(1) as f64;
    if conf_frac < 0.85 {
        reasons.push(format!("valid detection confidence rate {:.2} < 0.85", conf_frac));
    }
    if valid.len() < 12 {
        reasons.push(format!("only {} valid track frames (< 12 minimum)", valid.len()));
    }

    let nominal_dt = 1.0 / manifest.camera_fps.max(1.0);
    let mut max_gap_ratio = 1.0_f64;
    for w in valid.windows(2) {
        let dt = w[1].timestamp_s - w[0].timestamp_s;
        if dt <= 0.0 {
            reasons.push("non-monotonic frame timestamps".to_string());
            break;
        }
        max_gap_ratio = max_gap_ratio.max(dt / nominal_dt);
    }
    if max_gap_ratio > 2.5 {
        reasons.push(format!("dropped frame gap ratio {:.2}x > 2.5x", max_gap_ratio));
    }

    let disp_px = if valid.len() >= 2 {
        let a = valid.first().unwrap();
        let b = valid.last().unwrap();
        (b.u_px - a.u_px).hypot(b.v_px - a.v_px)
    } else {
        0.0
    };
    if disp_px < 40.0 {
        reasons.push(format!("total pixel travel {:.1} px < 40 px minimum", disp_px));
    }

    ClipQualityReport {
        accepted: reasons.is_empty(),
        total_frames: obs.len(),
        valid_confidence_fraction: conf_frac,
        max_frame_gap_ratio: max_gap_ratio,
        min_displacement_px: disp_px,
        rejection_reasons: reasons,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pipeline::MeasurementOrigin;

    #[test]
    fn clip_quality_gate_rejects_unconsented_and_accepts_clean_capture() {
        let mut man = PhysicalTrialManifest {
            recording_id: "qc-1".to_string(),
            camera_fps: 120.0,
            consented_capture: false,
            origin: MeasurementOrigin::RealPhysicalTrial,
            board_spec_label: "icf".to_string(),
            lens_distortion: None,
            board_markers: vec![((0.0, 0.0), (0.0, 0.0)); 4],
        };
        let obs: Vec<PixelTrackObservation> = (0..20)
            .map(|k| PixelTrackObservation {
                frame_index: k as u64,
                timestamp_s: k as f64 / 120.0,
                u_px: 100.0 + k as f64 * 12.0,
                v_px: 200.0,
                confidence: 0.96,
            })
            .collect();

        assert!(!validate_physical_clip_quality(&man, &obs).accepted);
        man.consented_capture = true;
        assert!(validate_physical_clip_quality(&man, &obs).accepted);
    }
}
