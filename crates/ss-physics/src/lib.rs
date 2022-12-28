//! Event-driven 2D continuous-time-of-impact (TOI) rigid-disk physics solver
//! for Striker Slate with deterministic Q28.35 arithmetic, simultaneous contact
//! cluster resolution, Coulomb surface friction, pocket capture, and trace logging.

pub mod engine;
pub mod error;
pub mod friction;
pub mod geometry;
pub mod solver;
pub mod surface;
pub mod toi;

pub use engine::{
    build_initial_bodies, simulate_bodies_raw, simulate_shot, simulate_shot_on_board,
    EnergyLedger, PhysicsBody, PhysicsConfig, ShotTrace, ShotTraceFrame, SimStats,
    STRIKER_BODY_INDEX, TOTAL_BODIES,
};
pub use error::PhysicsError;
pub use geometry::{pocket_centers, BoardBoundaryHit, PocketCaptureCheck};
pub use surface::{SurfaceField, SurfaceProfile, SurfaceProfileKind};
