//! Event-driven 2D continuous-time-of-impact (TOI) rigid-disk physics solver
//! for Striker Slate with deterministic Q28.35 arithmetic, simultaneous contact
//! cluster resolution, Coulomb surface friction, pocket capture, and trace logging.

pub mod anisotropic_surface;
pub mod break_dispersion;
pub mod break_energy_budget;
pub mod broadphase;
pub mod collision_sensitivity;
pub mod contact_graph;
pub mod cushion_model;
pub mod cushion_rail_bank;
pub mod engine;
pub mod error;
pub mod friction;
pub mod geometry;
pub mod impact_impulse_log;
pub mod impulse_balance;
pub mod pocket_geometry_exact;
pub mod pocket_lip;
pub mod rail_fillet_corner;
pub mod rail_spin_transfer;
pub mod solver;
pub mod spin;
pub mod spin_calibration;
pub mod spin_engine;
pub mod substep_verlet;
pub mod surface;
pub mod surface_wear;
pub mod swept_ccd;
pub mod swept_corridor;
pub mod toi;
pub mod trace_export;
pub mod trace_kinematics;
pub mod trajectory_solver;

pub use anisotropic_surface::PowderDistributionMap;
pub use break_dispersion::{evaluate_break_dispersion, BreakScatterMetrics};
pub use break_energy_budget::{analyze_break_energy_partition, BreakEnergyPartition};
pub use broadphase::{BroadphaseScheduler, ScheduledToi};
pub use collision_sensitivity::{measure_shot_local_jacobian, CutSensitivityReport};
pub use contact_graph::{ContactEdge, ContactWaveGraph};
pub use cushion_model::CushionComplianceModel;
pub use cushion_rail_bank::{solve_one_rail_striker_banks, MultiRailBankSolution};
pub use engine::{
    build_initial_bodies, simulate_bodies_raw, simulate_shot, simulate_shot_on_board,
    EnergyLedger, PhysicsBody, PhysicsConfig, ShotTrace, ShotTraceFrame, SimStats,
    STRIKER_BODY_INDEX, TOTAL_BODIES,
};
pub use error::PhysicsError;
pub use geometry::{pocket_centers, BoardBoundaryHit, PocketCaptureCheck};
pub use impact_impulse_log::{ImpulseEventLedger, ImpulseEventRecord};
pub use impulse_balance::{solve_closed_form_two_body_impulse, PairwiseCollisionResult};
pub use pocket_geometry_exact::{evaluate_bevel_pocket_transition, PocketLipContact};
pub use pocket_lip::{evaluate_pocket_rim_interaction, PocketRimOutcome};
pub use rail_fillet_corner::{detect_pocket_jaw_fillet_contact, CornerJawContact};
pub use rail_spin_transfer::{resolve_rail_spin_rebound, RailSpinOutcome};
pub use spin::{resolve_spin_coupled_impact, DiskSpinState};
pub use spin_calibration::{sweep_cut_throw_curve, ThrowAngleSample};
pub use spin_engine::{simulate_shot_with_spin, SpinBodySnapshot, SpinShotResult};
pub use substep_verlet::{simulate_shot_verlet, VerletTraceSummary};
pub use surface::{SurfaceField, SurfaceProfile, SurfaceProfileKind};
pub use surface_wear::PowderWearGrid;
pub use swept_ccd::{query_corner_fillet_toi, CornerFilletHit};
pub use swept_corridor::{
    analyze_direct_pocket_corridor, trace_swept_corridor, CorridorQueryResult,
};
pub use trace_export::{export_compact_trace, CompactTraceExport};
pub use trace_kinematics::{summarize_trace_kinematics, TraceKinematicsSummary};
pub use trajectory_solver::{solve_inverse_cut_shot, InverseShotSolution};
