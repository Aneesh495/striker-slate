//! Deterministic fixed-point math, 2D vector geometry, quadratic TOI solvers,
//! reproducible PRNGs, canonical SHA-256 digests, and statistical bounds.

pub mod error;
pub mod fixed;
pub mod hash;
pub mod poly;
pub mod prng;
pub mod stats;
pub mod vec2;

pub use error::MathError;
pub use fixed::Fixed;
pub use hash::{sha256_bytes, sha256_hex, DigestBuilder};
pub use poly::{solve_quadratic_smallest_nonneg, solve_toi_disks, solve_toi_disks_accelerated, ToiRoot};
pub use prng::{ChaCha8Rng, NoiseSample, SplitMix64};
pub use stats::{mean_std, quantile, wilson_interval, RunningStats, WilsonBounds};
pub use vec2::{Aabb2, Segment2, Vec2Fx};
