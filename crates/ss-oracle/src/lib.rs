//! Independent slow analytic f64 oracle for validating `ss-physics` across
//! 30,000+ scenarios including simultaneous contacts and rapid repeated bounces.

pub mod analytic;
pub mod cluster_bench;
pub mod compare;
pub mod convergence_study;
pub mod divergence_analyzer;
pub mod edge_case_suite;
pub mod energy_audit;
pub mod energy_drift_profiler;
pub mod exact_two_body;
pub mod momentum_audit;
pub mod multi_step_rk4;
pub mod phase_space;
pub mod plot_data;
pub mod pocket_boundary_probe;
pub mod rail_accuracy_bench;
pub mod regression_suite;
pub mod rk_comparison;
pub mod scenarios;
pub mod sensitivity;
pub mod step_size_sweep;

pub use analytic::{simulate_oracle_analytic, OracleBody, OracleResult};
pub use cluster_bench::{
    run_cluster_cascade_benchmarks, ClusterBenchmarkResult, ClusterBenchmarkSuite,
    ClusterTopologyKind,
};
pub use compare::{
    run_oracle_comparison, write_oracle_csv, GeometricFailureKind, OracleComparisonReport,
    RegimeSummary, ScenarioDelta,
};
pub use convergence_study::{run_dt_convergence_study, ConvergenceStudyReport, DtConvergencePoint};
pub use divergence_analyzer::{
    analyze_oracle_divergences, DivergenceDiagnosticSummary, RegimeDivergenceBreakdown,
};
pub use edge_case_suite::{run_physics_edge_torture_suite, EdgeTortureOutcome};
pub use energy_audit::{
    audit_scenarios, run_thermodynamic_energy_audit, EnergyAuditRecord, EnergyAuditSuiteReport,
    PassivityVerdict,
};
pub use energy_drift_profiler::{
    audit_break_energy_profile, profile_trace_energy_decay, EnergyDriftProfile, FrameKineticPoint,
};
pub use exact_two_body::{verify_closed_form_two_body, ExactTwoBodyVerification};
pub use momentum_audit::{
    run_frictionless_momentum_audit, MomentumAuditReport, MomentumConservationCase,
};
pub use multi_step_rk4::{simulate_soft_contact_rk4, Rk4OracleResult};
pub use phase_space::{map_shot_phase_stability, PhaseCell, PhaseSpaceStabilityReport};
pub use plot_data::{summarize_oracle_distributions, HistogramBin, OraclePlotSummary};
pub use pocket_boundary_probe::{run_pocket_boundary_transition_probe, PocketLipProbeSample};
pub use rail_accuracy_bench::{run_multi_rail_accuracy_suite, RailBounceBenchmarkRow};
pub use regression_suite::{run_symmetry_invariance_checks, SymmetryCheckResult};
pub use rk_comparison::{compare_heun_sliding_accuracy, SlidingStepComparison};
pub use scenarios::{generate_scenarios, OracleScenario, ScenarioRegime};
pub use sensitivity::{measure_break_sensitivity, SensitivityProbe};
pub use step_size_sweep::{
    estimate_oracle_convergence_order, ConvergenceOrderFit, TimestepSweepRow,
};
