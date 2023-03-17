//! Independent slow analytic f64 oracle for validating `ss-physics` across
//! 30,000+ scenarios including simultaneous contacts and rapid repeated bounces.

pub mod analytic;
pub mod compare;
pub mod exact_two_body;
pub mod regression_suite;
pub mod scenarios;
pub mod sensitivity;

pub use analytic::{simulate_oracle_analytic, OracleBody, OracleResult};
pub use compare::{
    run_oracle_comparison, write_oracle_csv, GeometricFailureKind, OracleComparisonReport,
    RegimeSummary, ScenarioDelta,
};
pub use exact_two_body::{verify_closed_form_two_body, ExactTwoBodyVerification};
pub use regression_suite::{run_symmetry_invariance_checks, SymmetryCheckResult};
pub use scenarios::{generate_scenarios, OracleScenario, ScenarioRegime};
pub use sensitivity::{measure_break_sensitivity, SensitivityProbe};
