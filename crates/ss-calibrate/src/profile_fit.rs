use serde::{Deserialize, Serialize};
use ss_math::Fixed;
use ss_physics::SurfaceProfile;

use crate::pipeline::{CalibrationFit, MeasurementOrigin};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CalibratedProfileSummary {
    pub origin: MeasurementOrigin,
    pub profile: SurfaceProfile,
    pub delta_mu_striker: f64,
    pub delta_mu_coin: f64,
    pub delta_e_rail: f64,
}

/// Constructs a calibrated `SurfaceProfile` from a homogeneous-origin `CalibrationFit`
/// while reporting parameter shifts relative to `baseline`.
pub fn build_calibrated_surface_profile(
    fit: &CalibrationFit,
    baseline: &SurfaceProfile,
) -> CalibratedProfileSummary {
    let mut prof = baseline.clone();
    prof.label = match fit.origin {
        MeasurementOrigin::Synthetic => format!("{} (Synthetic Calibrated)", baseline.label),
        MeasurementOrigin::RealPhysicalTrial => {
            format!("{} (Physical Trial Calibrated)", baseline.label)
        }
    };
    prof.mu_kinetic_striker = Fixed::from_f64(fit.fitted_mu_striker.clamp(0.02, 0.45));
    prof.mu_kinetic_coin = Fixed::from_f64(fit.fitted_mu_coin.clamp(0.02, 0.55));
    prof.restitution_rail = Fixed::from_f64(fit.fitted_restitution_rail.clamp(0.45, 0.99));

    CalibratedProfileSummary {
        origin: fit.origin,
        delta_mu_striker: fit.fitted_mu_striker - baseline.mu_kinetic_striker.to_f64(),
        delta_mu_coin: fit.fitted_mu_coin - baseline.mu_kinetic_coin.to_f64(),
        delta_e_rail: fit.fitted_restitution_rail - baseline.restitution_rail.to_f64(),
        profile: prof,
    }
}
