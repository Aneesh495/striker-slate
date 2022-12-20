use thiserror::Error;

/// Typed errors emitted by the physics engine.
#[derive(Debug, Clone, PartialEq, Error)]
pub enum PhysicsError {
    #[error("unsupported physics schema version {found} (expected {expected})")]
    UnsupportedSchemaVersion { expected: u32, found: u32 },
    #[error("invalid physics configuration `{field}`: {reason}")]
    InvalidConfig { field: &'static str, reason: String },
    #[error("simulation exceeded safety cap of {max_events} TOI events")]
    EventBudgetExceeded { max_events: usize },
    #[error("simulation exceeded time horizon {max_time_s} s")]
    TimeBudgetExceeded { max_time_s: String },
    #[error("rules validation failed before physics step: {0}")]
    RulesViolation(#[from] ss_rules::RulesError),
}
