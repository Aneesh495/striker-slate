use thiserror::Error;

/// Typed errors produced by Carrom rule validation, state transitions, and replay verification.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum RulesError {
    #[error("unsupported schema version {found} (expected {expected})")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },
    #[error("invalid configuration parameter `{field}`: {reason}")]
    InvalidConfig { field: &'static str, reason: String },
    #[error("invalid board state: {reason}")]
    InvalidBoardState { reason: String },
    #[error("illegal striker placement at s={s_cm:.3} cm: {reason}")]
    IllegalPlacement { s_cm: f64, reason: String },
    #[error("shot intent belongs to seat {got:?}, expected active seat {expected:?}")]
    WrongTurnSeat { expected: String, got: String },
    #[error("shot submitted while match phase is already finished")]
    MatchAlreadyComplete,
    #[error("shot intent parameter `{field}` out of bounds: {reason}")]
    InvalidShotIntent { field: &'static str, reason: String },
    #[error("physics outcome inconsistent with board state: {reason}")]
    InconsistentPhysicsOutcome { reason: String },
    #[error("replay verification failed at ply {ply}: {reason}")]
    ReplayVerificationFailed { ply: usize, reason: String },
    #[error("unknown puzzle id `{id}`")]
    UnknownPuzzle { id: String },
}
