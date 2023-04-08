//! Calibration pipeline separating deterministic synthetic geometry benchmarks
//! from consented high-frame-rate physical Carrom trials.

pub mod pipeline;
pub mod profile_fit;
pub mod video_track;

pub use pipeline::{
    calibrate_from_synthetic, load_physical_trials_csv, run_calibration_report,
    CalibrationError, CalibrationFit, CalibrationMeasurement, CalibrationReport,
    MeasurementOrigin,
};
pub use profile_fit::{build_calibrated_surface_profile, CalibratedProfileSummary};
pub use video_track::{fit_deceleration_from_video_track, DecelerationCurveFit, VideoTrackFrame};
