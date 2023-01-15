//! Calibration pipeline separating deterministic synthetic geometry benchmarks
//! from consented high-frame-rate physical Carrom trials.

pub mod pipeline;

pub use pipeline::{
    calibrate_from_synthetic, load_physical_trials_csv, run_calibration_report,
    CalibrationError, CalibrationFit, CalibrationMeasurement, CalibrationReport,
    MeasurementOrigin,
};
