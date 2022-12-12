use thiserror::Error;

/// Errors returned by deterministic fixed-point math, geometry, or hashing helpers.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum MathError {
    #[error("division by zero in fixed-point operation")]
    DivisionByZero,
    #[error("fixed-point overflow during {op}")]
    Overflow { op: &'static str },
    #[error("non-finite floating-point value supplied for {field}")]
    NonFiniteInput { field: &'static str },
    #[error("invalid statistical parameter: {reason}")]
    InvalidParameter { reason: String },
    #[error("degenerate geometric primitive: {reason}")]
    DegenerateGeometry { reason: String },
}
