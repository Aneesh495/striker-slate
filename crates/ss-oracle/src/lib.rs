//! Independent slow analytic f64 oracle for validating `ss-physics` across
//! 30,000+ scenarios including simultaneous contacts and rapid repeated bounces.

pub mod analytic;
pub mod compare;
pub mod scenarios;

pub use analytic::{simulate_oracle_analytic, OracleBody, OracleResult};
pub use compare::{
    run_oracle_comparison, write_oracle_csv, GeometricFailureKind, OracleComparisonReport,
    RegimeSummary, ScenarioDelta,
};
pub use scenarios::{generate_scenarios, OracleScenario, ScenarioRegime};
