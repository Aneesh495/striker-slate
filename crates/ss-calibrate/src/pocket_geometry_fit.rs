use serde::{Deserialize, Serialize};
use ss_rules::BoardSpec;

use crate::pipeline::MeasurementOrigin;

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct PocketEntryTrial {
    pub origin: MeasurementOrigin,
    pub radial_offset_cm: f64,
    pub entry_speed_cm_s: f64,
    pub fell_in: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PocketCaptureModelFit {
    pub origin: MeasurementOrigin,
    pub sample_count: usize,
    pub fitted_effective_capture_radius_cm: f64,
    pub boundary_accuracy: f64,
}

/// Fits effective radial pocket capture boundary from labeled boundary entry probes
/// using grid threshold search + logistic separation scoring, preserving origin tags.
pub fn fit_effective_pocket_capture_radius(
    spec: &BoardSpec,
    trials: &[PocketEntryTrial],
    expected_origin: MeasurementOrigin,
) -> Option<PocketCaptureModelFit> {
    if trials.is_empty() || trials.iter().any(|t| t.origin != expected_origin) {
        return None;
    }

    let nominal = spec.pocket_radius_cm.to_f64();
    let mut best_r = nominal;
    let mut best_acc = -1.0_f64;

    for step in -20..=20 {
        let cand_r = nominal + (step as f64) * 0.025;
        let correct = trials
            .iter()
            .filter(|t| (t.radial_offset_cm <= cand_r) == t.fell_in)
            .count();
        let acc = correct as f64 / trials.len() as f64;
        if acc > best_acc {
            best_acc = acc;
            best_r = cand_r;
        }
    }

    Some(PocketCaptureModelFit {
        origin: expected_origin,
        sample_count: trials.len(),
        fitted_effective_capture_radius_cm: best_r,
        boundary_accuracy: best_acc,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pocket_radius_fitter_identifies_capture_cutoff_cleanly() {
        let spec = BoardSpec::icf_standard();
        let true_r = 2.08;
        let trials: Vec<PocketEntryTrial> = (0..16)
            .map(|i| {
                let d = 1.75 + (i as f64) * 0.04;
                PocketEntryTrial {
                    origin: MeasurementOrigin::Synthetic,
                    radial_offset_cm: d,
                    entry_speed_cm_s: 140.0,
                    fell_in: d <= true_r,
                }
            })
            .collect();

        let fit = fit_effective_pocket_capture_radius(&spec, &trials, MeasurementOrigin::Synthetic)
            .unwrap();
        assert!((fit.fitted_effective_capture_radius_cm - true_r).abs() < 0.08);
        assert!(fit.boundary_accuracy >= 0.93);
        assert!(fit_effective_pocket_capture_radius(&spec, &trials, MeasurementOrigin::RealPhysicalTrial).is_none());
    }
}
