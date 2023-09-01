//! Acceptance campaign runner (G01-G06), independent evidence verifier,
//! and semantic negative control suite for Striker Slate.

pub mod adversarial_fuzz;
pub mod adversarial_physics_checks;
pub mod calibration_audit;
pub mod campaign;
pub mod cross_surface_audit;
pub mod determinism_cross_check;
pub mod evidence_index;
pub mod gate_reporters;
pub mod neg_controls;
pub mod portfolio_checks;
pub mod replay_tamper_suite;
pub mod report_comparator;
pub mod schema_validator;
pub mod stress_tests;
pub mod verifier;

pub use adversarial_fuzz::{run_adversarial_fuzz_suite, FuzzSuiteReport};
pub use adversarial_physics_checks::{
    verify_high_speed_anti_tunneling, AntiTunnelingProbeResult,
};
pub use calibration_audit::{audit_calibration_report, CalibrationAuditCheck};
pub use campaign::{
    run_acceptance_campaign, run_ranked_tournament, AcceptanceBundleManifest,
    CampaignConfig, GateStatus, PortfolioDemoReport, TournamentReport, TournamentStanding,
};
pub use cross_surface_audit::{
    verify_cross_surface_invariants, CrossSurfaceAuditReport, SurfaceInvarianceRow,
};
pub use determinism_cross_check::{
    run_bit_identical_determinism_suite, DeterminismCrossCheckReport, DeterminismRunCheck,
};
pub use evidence_index::{
    build_evidence_index, compute_manifest_merkle_root, EvidenceFileEntry, EvidenceIndexReport,
};
pub use gate_reporters::{format_acceptance_markdown_summary, write_markdown_gate_report};
pub use neg_controls::{run_negative_controls, NegControlCase, NegControlKind, NegControlReport};
pub use portfolio_checks::{inspect_portfolio_showcase, PortfolioInvariantSummary};
pub use replay_tamper_suite::{
    run_replay_tamper_checks, verify_replay_physics_and_chain, ReplayTamperCase,
    ReplayTamperReport,
};
pub use report_comparator::{compare_acceptance_baselines, RegressionDiffReport};
pub use schema_validator::{verify_bundle_json_schemas, SchemaContractIssue, SchemaContractReport};
pub use stress_tests::{run_net_stress_checks, StressSuiteReport};
pub use verifier::{verify_acceptance_bundle, VerificationReport, VerifyError};
