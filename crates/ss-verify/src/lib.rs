//! Acceptance campaign runner (G01-G06), independent evidence verifier,
//! and semantic negative control suite for Striker Slate.

pub mod adversarial_fuzz;
pub mod campaign;
pub mod neg_controls;
pub mod stress_tests;
pub mod verifier;

pub use adversarial_fuzz::{run_adversarial_fuzz_suite, FuzzSuiteReport};
pub use campaign::{
    run_acceptance_campaign, run_ranked_tournament, AcceptanceBundleManifest,
    CampaignConfig, GateStatus, PortfolioDemoReport, TournamentReport, TournamentStanding,
};
pub use neg_controls::{run_negative_controls, NegControlCase, NegControlKind, NegControlReport};
pub use stress_tests::{run_net_stress_checks, StressSuiteReport};
pub use verifier::{verify_acceptance_bundle, VerificationReport, VerifyError};
