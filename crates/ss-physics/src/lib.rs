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
    build_initial_bodies, simulate_shot, EnergyLedger, PhysicsBody, PhysicsConfig, ShotTrace,
    ShotTraceFrame, SimStats,
};
pub use error::PhysicsError;
pub use geometry::{pocket_centers, BoardBoundaryHit, PocketCaptureCheck};
pub use surface::{SurfaceField, SurfaceProfile, SurfaceProfileKind};
