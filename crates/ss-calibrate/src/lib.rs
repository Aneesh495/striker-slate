//! Calibration pipeline separating deterministic synthetic geometry benchmarks
//! from consented high-frame-rate physical Carrom trials.

pub mod calibration_diff;
pub mod clip_quality_gate;
pub mod grid_search_fit;
pub mod homography_cal;
pub mod pipeline;
pub mod pocket_cal;
pub mod pocket_geometry_fit;
pub mod profile_fit;
pub mod residual_diagnostics;
pub mod surface_comparison;
pub mod synth_video_gen;
pub mod synthetic_video_bench;
pub mod thermal_humidity;
pub mod trial_ingest;
pub mod uncertainty_prop;
pub mod video_pipeline_e2e;
pub mod video_track;

pub use calibration_diff::{compare_calibration_fits, CalibrationDriftComparison};
pub use clip_quality_gate::{validate_physical_clip_quality, ClipQualityReport};
pub use grid_search_fit::{joint_optimize_calibration_params, JointSurfaceCalibrationFit};
pub use homography_cal::{calibrate_camera_from_markers, CameraCalibrationResult};

pub use pipeline::{
    calibrate_from_synthetic, load_physical_trials_csv, run_calibration_report,
    CalibrationError, CalibrationFit, CalibrationMeasurement, CalibrationReport,
    MeasurementOrigin,
};
pub use pocket_cal::{sweep_pocket_capture_envelope, PocketEnvelopeReport, PocketEnvelopeSample};
pub use pocket_geometry_fit::{
    fit_effective_pocket_capture_radius, PocketCaptureModelFit, PocketEntryTrial,
};
pub use profile_fit::{build_calibrated_surface_profile, CalibratedProfileSummary};
pub use residual_diagnostics::{
    diagnose_track_fit_residuals, DecelerationResidualDiagnostics,
};
pub use surface_comparison::{compare_standard_surface_profiles, SurfaceBenchmarkRow};
pub use synth_video_gen::synthesize_high_fps_slide_track;
pub use synthetic_video_bench::{
    run_synthetic_camera_recovery_benchmark, CameraBenchmarkSummary,
};
pub use thermal_humidity::{
    adjust_surface_for_ambient, AmbientAdjustedSurface, AmbientBoardCondition,
};
pub use trial_ingest::{
    ingest_physical_pixel_track, load_pixel_observations_csv, IngestedPhysicalTrial,
    PhysicalTrialManifest, PixelTrackObservation,
};
pub use uncertainty_prop::{
    bootstrap_calibration_uncertainty, compare_origin_distributions, CalibrationUncertaintyReport,
    DistributionDivergence, ParameterInterval,
};
pub use video_pipeline_e2e::{
    aggregate_multi_clip_video_fits, run_five_clip_synthetic_benchmark,
    MultiClipCalibrationSummary,
};
pub use video_track::{fit_deceleration_from_video_track, DecelerationCurveFit, VideoTrackFrame};
